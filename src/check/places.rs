//! Places: what can be changed, what a value leaves behind, and what is not used.

use super::*;

/// Whether an expression names a place, which reading twice computes nothing.
pub(super) fn is_place_expr(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Local(_) | TExprKind::Global(_) => true,
        TExprKind::Field(b, _) => is_place_expr(b),
        TExprKind::Index { base, idx, .. } => is_place_expr(base) && pure_index(idx),
        _ => false,
    }
}

/// An index that has no effect when read again.
pub(super) fn pure_index(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Local(_) | TExprKind::Int(_) | TExprKind::Global(_) => true,
        TExprKind::Widen(x) => pure_index(x),
        TExprKind::Within(i, n, _) => pure_index(i) && is_place_expr(n),
        TExprKind::Field(..) => is_place_expr(e),
        _ => false,
    }
}

/// The parameters a contract reads, in the parts `eval_known` understands.
pub(super) fn locals_in(e: &TExpr, out: &mut Vec<LocalId>) {
    match &e.kind {
        TExprKind::Local(id) => out.push(*id),
        TExprKind::Widen(x) | TExprKind::Unary(_, x, _) => locals_in(x, out),
        TExprKind::Binary(_, a, b, _) => {
            locals_in(a, out);
            locals_in(b, out);
        }
        _ => {}
    }
}

/// Whether a place is inside an element of a slice (`xs[0].items` of a
/// list), so that the memory it is in belongs to what the slice points to.
pub(super) fn in_slice_element(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Field(b, _) => in_slice_element(b),
        TExprKind::Index { base, len, .. } => len.is_none() || in_slice_element(base),
        _ => false,
    }
}

impl Checker<'_> {
    /// The address a reference to one value is bound to or returned as
    /// (Chapter 6, rule 3): `&place` for a `ref`, `place` for a
    /// `const ref`, a call that returns one, or `none` for `ref?`. `want`
    /// is `Ty::Ref`, or `Ty::Opt` of one.
    pub(super) fn ref_value(&mut self, e: &Expr, want: &Ty) -> TExpr {
        let (inner, write, optional) = match want {
            Ty::Ref(t, w) => ((**t).clone(), *w, false),
            Ty::Opt(r) => match &**r {
                Ty::Ref(t, w) => ((**t).clone(), *w, true),
                _ => unreachable!("an optional reference"),
            },
            _ => unreachable!("a reference"),
        };
        let reft = Ty::Ref(Box::new(inner.clone()), write);
        let wrap = |b: TExpr| -> TExpr {
            if optional {
                let span = b.span;
                texpr(TExprKind::WrapSome(Box::new(b)), want.clone(), span)
            } else {
                b
            }
        };
        if optional && matches!(e.kind, ExprKind::None) {
            return texpr(TExprKind::NoneValue, want.clone(), e.span);
        }
        if let ExprKind::Borrow(x) = &e.kind {
            let t = self.expr_raw(x, Some(&inner));
            if t.ty.is_error() {
                return t;
            }
            if !write {
                let shown = self.sigs_source_name(x);
                self.diags.push(
                    Diagnostic::new(
                        "E0502",
                        e.span,
                        "a `const ref` only reads, so it takes no `&`",
                    )
                    .label(format!("write `{shown}`")),
                );
                return error_expr(e.span);
            }
            if !self.has_address(&t) {
                return error_expr(e.span);
            }
            if !self.is_place(&t) {
                self.diags.error(
                    "E0504",
                    x.span,
                    "`&` lends a variable, or a field or element of one",
                );
                return error_expr(e.span);
            }
            if !self.same_ref_target(&t, &inner) || !self.writable(&t, false) {
                return error_expr(e.span);
            }
            return wrap(texpr(TExprKind::Borrow(Box::new(t)), reft, e.span));
        }
        let t = self.expr_raw(e, Some(&inner));
        if t.ty.is_error() {
            return t;
        }
        // A call that returns a reference: its address, as it is. What a
        // field refers to is a place, lent as any other.
        let field = |r: &TExpr| matches!(r.kind, TExprKind::Field(..));
        if matches!(&t.kind, TExprKind::Deref(r) if !field(r)) {
            let TExprKind::Deref(r) = t.kind else {
                unreachable!("a reference");
            };
            let r = *r;
            if write && matches!(r.ty, Ty::Ref(_, false)) {
                self.diags.push(
                    Diagnostic::new(
                        "E0505",
                        e.span,
                        "this call gives a `const ref`, and a `ref` is needed",
                    )
                    .label("it can only be read"),
                );
                return error_expr(e.span);
            }
            let r = self.coerce(r, &reft, e.span);
            return wrap(r);
        }
        if matches!(&t.ty, Ty::Opt(x) if matches!(**x, Ty::Ref(..))) {
            return self.coerce(t, want, e.span);
        }
        if !self.has_address(&t) {
            return error_expr(e.span);
        }
        if self.is_place(&t) {
            if write {
                let shown = self.sigs_source_name(e);
                self.diags.push(
                    Diagnostic::new(
                        "E0502",
                        e.span,
                        "a `ref` changes the value, so it is given with `&`",
                    )
                    .label(format!("write `&{shown}`")),
                );
                return error_expr(e.span);
            }
            if !self.same_ref_target(&t, &inner) {
                return error_expr(e.span);
            }
            return wrap(texpr(TExprKind::Borrow(Box::new(t)), reft, e.span));
        }
        self.diags.push(
            Diagnostic::new(
                "E0504",
                e.span,
                "a reference to a value that lives only in this expression",
            )
            .label("this value ends with the statement")
            .help("store the value in a variable, and refer to the variable"),
        );
        error_expr(e.span)
    }

    /// Whether the place `t` holds a `want`, which a reference to it names.
    /// Reports the error when it does not.
    pub(super) fn same_ref_target(&mut self, t: &TExpr, want: &Ty) -> bool {
        if t.ty == *want {
            return true;
        }
        let c = self.coerce(t.clone(), want, t.span);
        if !c.ty.is_error() {
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    t.span,
                    format!(
                        "a reference to a `{}` names a `{}`, not a `{}`",
                        self.tyname(want),
                        self.tyname(want),
                        self.tyname(&t.ty)
                    ),
                )
                .label("a different type"),
            );
        }
        false
    }

    /// The error of an assignment to a constant, or to a variable of the module.
    fn not_assignable(&mut self, c: usize, span: Span) {
        let info = &self.sigs.consts[c];
        let n = info.name.clone();
        let (why, label) = match info.global {
            true => (
                format!("cannot assign to `{n}`, which every task can reach"),
                "changes only through its own functions".to_string(),
            ),
            false => (
                format!("cannot assign to `{n}`, which is a constant"),
                format!("`{n}` is declared with `const`"),
            ),
        };
        self.diags
            .push(Diagnostic::new("E0208", span, why).label(label));
    }

    /// An expression that can be assigned to.
    pub(super) fn place(&mut self, e: &Expr) -> TExpr {
        if let ExprKind::Name(n) = &e.kind {
            if self.find_local(n).is_none() {
                if let Some(ItemRef::Const(c)) = self.sigs.lookup(self.module, n) {
                    self.not_assignable(c, e.span);
                    return error_expr(e.span);
                }
            }
        }
        let t = self.expr_raw(e, None);
        if t.ty.is_error() {
            return t;
        }
        if !self.writable(&t, true) {
            return error_expr(e.span);
        }
        t
    }

    /// Whether `t` is a place that can be changed: a variable, or a field or
    /// element of one, that is not a constant, a `const ref` or a read-only
    /// slice. Reports the error when it is not. `assign` chooses the words
    /// of the error for a whole variable.
    pub(super) fn writable(&mut self, t: &TExpr, assign: bool) -> bool {
        match &t.kind {
            TExprKind::Local(id) => {
                let l = &self.locals[*id];
                let n = l.name.clone();
                if l.read_only {
                    let mut d = Diagnostic::new(
                        "E0505",
                        t.span,
                        format!("cannot change `{n}`, which is a `const ref`"),
                    )
                    .label(format!("`{n}` can only be read"))
                    .help("declare the parameter as `ref` to change it");
                    if let Some((_, s)) = self.const_refs.iter().find(|(l, _)| l == id) {
                        d = d.edit(*s, "ref");
                    }
                    self.diags.push(d);
                    return false;
                }
                if !l.mutable && self.carried(*id) {
                    self.diags.push(self.carried_diag(&n, t.span));
                    return false;
                }
                if !l.mutable {
                    let msg = if assign {
                        format!("cannot assign to `{n}`, which is a constant")
                    } else {
                        format!("cannot change `{n}`, which is a constant")
                    };
                    self.diags.push(
                        Diagnostic::new("E0208", t.span, msg).label(format!("`{n}` cannot change")),
                    );
                    return false;
                }
                self.changed(*id);
                true
            }
            TExprKind::Global(c) => {
                self.not_assignable(*c, t.span);
                false
            }
            TExprKind::Field(b, f) => match self.cell_field(&b.ty, *f) {
                Some(true) => true,
                Some(false) => {
                    let n = self.cell_name(&b.ty, *f);
                    self.diags.push(
                        Diagnostic::new(
                            "E0505",
                            t.span,
                            format!("cannot change `{n}`, which only its own module changes"),
                        )
                        .label(format!("`{n}` can only be read here")),
                    );
                    false
                }
                None => self.writable_part(b),
            },
            // `t[i] = ...` on a `Text`.
            TExprKind::Index { base, idx, .. }
                if matches!(idx.kind, TExprKind::Within(..))
                    && matches!(&base.kind, TExprKind::Field(b, _) if !self.text_unchanged(b)) =>
            {
                false
            }
            // The block a collection owns is a part of it: who can only read
            // the collection cannot change its elements.
            TExprKind::Index { base, .. } if self.block_owner(base).is_some() => {
                self.block_owner(base).is_none_or(|b| self.writable_part(b))
            }
            TExprKind::Index { base, .. } => match &base.ty {
                Ty::Slice(_, View::Mut) => {
                    self.changed_through(base);
                    true
                }
                Ty::Slice(..) => {
                    let what = self.root_name(base);
                    let mut d = Diagnostic::new(
                        "E0505",
                        base.span,
                        format!(
                            "cannot change the elements of {what}, a `{}`",
                            self.tyname(&base.ty)
                        ),
                    )
                    .label("it can only be read")
                    .help("take a `ref` slice to change the elements");
                    if let TExprKind::Local(id) = &base.kind {
                        if let Some((_, s)) = self.const_refs.iter().find(|(l, _)| l == id) {
                            d = d.edit(*s, "ref");
                        }
                    }
                    self.diags.push(d);
                    false
                }
                _ => self.writable_part(base),
            },
            TExprKind::Error => false,
            TExprKind::Deref(r) => {
                if matches!(r.ty, Ty::Ref(_, true)) {
                    return true;
                }
                self.diags.push(
                    Diagnostic::new(
                        "E0505",
                        t.span,
                        "cannot change a value through a `const ref`",
                    )
                    .label("it can only be read")
                    .help(match r.kind {
                        TExprKind::Field(..) => "make the field a `ref` to change the value",
                        _ => "return a `ref` to change the value",
                    }),
                );
                false
            }
            _ => {
                self.diags
                    .error("E0201", t.span, "this expression cannot be changed");
                false
            }
        }
    }

    /// The collection or the pool that owns the block a slice is of.
    pub(super) fn block_owner<'t>(&self, slice: &'t TExpr) -> Option<&'t TExpr> {
        let TExprKind::Field(owner, _) = &slice.kind else {
            return None;
        };
        let owns = |s: &StructId| self.sigs.structs[s.0].release.is_some();
        let block = matches!(slice.ty, Ty::Slice(_, View::Mut));
        matches!(&owner.ty, Ty::Struct(s) if block && owns(s)).then_some(&**owner)
    }

    /// For a `@cell` field: whether this module may change it, which its own
    /// module does even through a `const ref` (R11). `None` for any other.
    pub(super) fn cell_field(&self, owner: &Ty, field: usize) -> Option<bool> {
        let Ty::Struct(s) = owner else { return None };
        let info = &self.sigs.structs[s.0];
        info.fields
            .get(field)
            .filter(|f| f.cell)
            .map(|_| info.module == self.module)
    }

    pub(super) fn cell_name(&self, owner: &Ty, field: usize) -> String {
        match owner {
            Ty::Struct(s) => self.sigs.structs[s.0].fields[field].name.clone(),
            _ => String::new(),
        }
    }

    /// `writable` for the variable a field or element belongs to.
    pub(super) fn writable_part(&mut self, base: &TExpr) -> bool {
        if let TExprKind::Local(id) = base.kind {
            let l = &self.locals[id];
            if !l.mutable && !l.read_only {
                let n = l.name.clone();
                if self.carried(id) {
                    self.diags.push(self.carried_diag(&n, base.span));
                    return false;
                }
                self.diags.push(
                    Diagnostic::new(
                        "E0208",
                        base.span,
                        format!("cannot assign to a part of `{n}`, which is a constant"),
                    )
                    .label(format!("`{n}` cannot change")),
                );
                return false;
            }
        }
        self.writable(base, true)
    }

    /// Notes that a variable is changed: it may hold another text than its
    /// first, and a closure captures it to change it.
    pub(super) fn changed(&mut self, id: LocalId) {
        self.literals.remove(&id);
        if let Some(seen) = self.closure.as_mut().and_then(|c| c.seen.get_mut(id)) {
            seen.written = true;
        }
    }

    /// `changed` for the variable that holds the slice or `dyn` something is
    /// changed through: a closure that does so is the only one to use it.
    pub(super) fn changed_through(&mut self, t: &TExpr) {
        match &t.kind {
            TExprKind::Local(id) if self.closure.is_some() && !self.carried(*id) => {
                self.changed(*id)
            }
            TExprKind::Field(b, _) | TExprKind::Index { base: b, .. } => self.changed_through(b),
            _ => {}
        }
    }

    /// Whether a variable is in the brackets of the closure being checked.
    pub(super) fn carried(&self, id: LocalId) -> bool {
        let seen = self.closure.as_ref().and_then(|c| c.seen.get(id));
        seen.is_some_and(|s| s.carried)
    }

    pub(super) fn carried_diag(&self, name: &str, span: Span) -> Diagnostic {
        Diagnostic::new(
            "E0208",
            span,
            format!("`{name}` was copied into the closure, and is read-only there"),
        )
        .label("changed here")
        .help("keep a state that changes in a struct with a method")
    }

    pub(super) fn root_name(&self, t: &TExpr) -> String {
        match &t.kind {
            TExprKind::Local(id) => format!("`{}`", self.locals[*id].name),
            TExprKind::Field(b, _) | TExprKind::Index { base: b, .. } => self.root_name(b),
            TExprKind::Global(c) => format!("`{}`", self.sigs.consts[*c].name),
            _ => "this value".into(),
        }
    }

    /// Whether the expression names a place in memory: a variable, a
    /// constant, or a field or element of one.
    /// A field of bits, and one of a `@packed` struct that its type does not
    /// align, is read and assigned, and never referred to.
    pub(super) fn is_place(&self, t: &TExpr) -> bool {
        Self::in_memory(t) && !crate::tast::no_address(self.sigs, t)
    }

    /// `is_place`, and `E0802` for a place that has no address.
    pub(super) fn has_address(&mut self, t: &TExpr) -> bool {
        if !crate::tast::no_address(self.sigs, t) {
            return true;
        }
        let what = self.root_path(t);
        let bits =
            matches!(&t.kind, TExprKind::Field(b, i) if self.sigs.field_bits(&b.ty, *i).is_some());
        let (msg, label) = match bits {
            true => (
                format!("{what} is a field of bits, which has no address"),
                "no reference to it exists",
            ),
            false => (
                format!("{what} is in a `@packed` struct, where its type is not aligned"),
                "no reference to it exists",
            ),
        };
        self.diags.push(
            Diagnostic::new("E0802", t.span, msg)
                .label(label)
                .help("read it into a variable, and use the variable"),
        );
        false
    }

    fn in_memory(t: &TExpr) -> bool {
        match &t.kind {
            TExprKind::Local(_) | TExprKind::Global(_) | TExprKind::Deref(_) => true,
            TExprKind::Field(b, _) => Self::in_memory(b),
            TExprKind::Index { base, .. } => base.ty.is_slice() || Self::in_memory(base),
            _ => false,
        }
    }

    /// A value used where it is stored or handed over. A resource read from
    /// a variable is moved out of it.
    pub(super) fn consume(&mut self, t: TExpr) -> TExpr {
        if !self.sigs.is_resource(&t.ty) {
            if self.closure.is_some() && self.sigs.changes_through(&t.ty) {
                self.changed_through(&t);
            }
            return t;
        }
        match &t.kind {
            TExprKind::Local(id) => {
                let l = &self.locals[*id];
                if self.closure.as_ref().is_some_and(|c| *id < c.seen.len()) {
                    self.diags.push(
                        Diagnostic::new(
                            "E0503",
                            t.span,
                            format!("a closure cannot move `{}`, which it captured", l.name),
                        )
                        .label("moved here"),
                    );
                    return error_expr(t.span);
                }
                if l.by_ref {
                    self.diags.push(
                        Diagnostic::new(
                            "E0503",
                            t.span,
                            format!(
                                "cannot move `{}`, which {}",
                                l.name,
                                match l.global {
                                    true => "every function of the program reaches",
                                    false => "is only lent to this function",
                                }
                            ),
                        )
                        .label("moved here"),
                    );
                    return error_expr(t.span);
                }
                let mut m = t.clone();
                m.kind = TExprKind::Move(*id);
                m
            }
            TExprKind::Deref(_) => {
                self.diags.push(
                    Diagnostic::new("E0503", t.span, "cannot move a resource out of a reference")
                        .label("moved here")
                        .help("use `take` through a `ref`, which leaves its zero behind"),
                );
                error_expr(t.span)
            }
            TExprKind::Field(..) | TExprKind::Index { .. } | TExprKind::Global(_) => {
                self.diags.push(
                    Diagnostic::new(
                        "E0503",
                        t.span,
                        "cannot move a resource out of a part of a value",
                    )
                    .label("moved here")
                    .help("move the whole value"),
                );
                error_expr(t.span)
            }
            // A resource given as the value of an error union or an
            // optional moves into it.
            TExprKind::WrapOk(_) | TExprKind::WrapSome(_) => {
                let some = matches!(t.kind, TExprKind::WrapSome(_));
                let (TExprKind::WrapOk(inner) | TExprKind::WrapSome(inner)) = t.kind else {
                    unreachable!()
                };
                let inner = Box::new(self.consume(*inner));
                let kind = if some {
                    TExprKind::WrapSome(inner)
                } else {
                    TExprKind::WrapOk(inner)
                };
                texpr(kind, t.ty, t.span)
            }
            _ => t,
        }
    }

    /// `E0510`: a value with no name whose type declares `Linear` ends here.
    pub(super) fn forgotten(&mut self, t: &TExpr, span: Span) {
        if self.sigs.is_linear(&t.ty) {
            let name = self.tyname(&t.ty);
            self.diags.push(
                Diagnostic::new("E0510", span, format!("a `{name}` is left behind here"))
                    .label("must be given to a function of its type")
                    .note(format!("`{name}` declares `Linear`")),
            );
        }
    }

    /// `E0210`: the result of a call that nobody uses.
    pub(super) fn unused(&mut self, t: &TExpr, span: Span) {
        let name = match &t.kind {
            TExprKind::Call(f, _) => self.sigs.fns[*f].name.clone(),
            TExprKind::CallFn(f, _) => self.root_name(f).trim_matches('`').to_string(),
            TExprKind::Builtin(b, _) => builtin_name(*b).into(),
            TExprKind::Ask(it, _) => format!("io.ask_{}", it.name()),
            _ => {
                self.diags.push(
                    Diagnostic::new("E0210", span, "the value of this expression is not used")
                        .label(format!("a `{}`", self.tyname(&t.ty)))
                        .help("write `_ = ...` to discard it on purpose"),
                );
                return;
            }
        };
        let help = if matches!(t.ty, Ty::Res(..)) {
            "use `try` to pass the error on, or handle it with `try ... else`, `is` or `switch`"
                .to_string()
        } else {
            format!("write `_ = {name}(...)` to discard it on purpose")
        };
        let fixable = !matches!(t.ty, Ty::Res(..));
        let mut d = Diagnostic::new("E0210", span, format!("the result of `{name}` is not used"))
            .label(format!("returns a `{}`", self.tyname(&t.ty)))
            .help(help);
        if fixable {
            d = d.edit(
                Span {
                    hi: span.lo,
                    ..span
                },
                "_ = ",
            );
        }
        self.diags.push(d);
    }

    /// The name of a place as written: `` `level` `` or `` `alarm.snooze` ``.
    pub(super) fn root_path(&self, t: &TExpr) -> String {
        fn path(c: &Checker, t: &TExpr) -> Option<String> {
            match &t.kind {
                TExprKind::Local(id) => Some(c.locals[*id].name.clone()),
                TExprKind::Global(g) => Some(c.sigs.consts[*g].name.clone()),
                TExprKind::Field(b, i) => {
                    let base = path(c, b)?;
                    let Ty::Struct(s) = &b.ty else {
                        return None;
                    };
                    Some(format!("{base}.{}", c.sigs.structs[s.0].fields[*i].name))
                }
                _ => None,
            }
        }
        path(self, t).map_or_else(|| "this value".into(), |p| format!("`{p}`"))
    }

    /// A struct of this module that declares a function with this name.
    /// `take(place)`: moves the value out of a place and leaves the zero
    /// value of its type there (Chapter 17).
    pub(super) fn take(&mut self, args: &[Expr], span: Span) -> TExpr {
        if args.len() != 1 {
            self.diags.push(
                Diagnostic::new("E0201", span, "`take` takes one place: `take(a[i])`")
                    .label(format!("{} arguments", args.len())),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let p = self.place(&args[0]);
        if p.ty.is_error() {
            return p;
        }
        if let Some(r) = self.zero_less(&p.ty) {
            let name = self.sigs.ranges[r.0].name.clone();
            self.diags.push(
                Diagnostic::new(
                    "E0212",
                    args[0].span,
                    format!("`take` leaves the zero value, and `{name}` has no zero"),
                )
                .label(format!("holds `{name}`")),
            );
            return error_expr(span);
        }
        // A function has nothing to leave behind. The library takes the
        // values of a list, whose places are never read again.
        let std = self.in_library();
        let part = self.no_zero(&p.ty).map(|(_, held)| held);
        let part = part.filter(|held| self.sigs.callable(held).is_some());
        if let (false, Some(held)) = (std, part) {
            let held = self.tyname(&held);
            self.diags.push(
                Diagnostic::new(
                    "E0212",
                    args[0].span,
                    format!("`take` leaves the zero value, and `{held}` has no zero"),
                )
                .label(format!("holds `{held}`")),
            );
            return error_expr(span);
        }
        // Like `{}`: the zero value of a struct with private fields is made
        // only by its own module, unless it declares `Zero` (Chapter 14).
        // A template takes the values of its parameters, of any type, as
        // the elements of a queue (Chapter 17), and so does the library.
        if self.env.template.is_none() && !self.in_library() {
            if let Some(sid) = self.zero_private(&p.ty) {
                let info = &self.sigs.structs[sid.0];
                let module = self.sigs.modules[info.module].key.clone();
                self.diags.push(
                    Diagnostic::new(
                        "E0304",
                        args[0].span,
                        format!(
                            "`take` leaves the zero value, and `{}` has private fields and does not declare `Zero`",
                            info.name
                        ),
                    )
                    .label(format!("only the module `{module}` can create this value")),
                );
                return error_expr(span);
            }
        }
        if !self.has_address(&p) {
            return error_expr(span);
        }
        let ty = p.ty.clone();
        texpr(TExprKind::Take(Box::new(p)), ty, span)
    }
}

/// Every part of a function that would refer to a place with no address.
pub(super) fn without_address(c: &mut Checker, body: &[TStmt]) {
    let mut found: Vec<TExpr> = Vec::new();
    crate::tast::each_expr(body, &mut |e| match &e.kind {
        TExprKind::SliceOf { base: x, .. } | TExprKind::ToDyn(x)
            if crate::tast::no_address(c.sigs, x) =>
        {
            found.push((**x).clone());
        }
        _ => {}
    });
    for t in found {
        c.has_address(&t);
    }
}

impl Checker<'_> {
    /// A value for the field `i` of a struct: a field of bits holds what its
    /// width does (Chapter 30). `E0214` for a constant out of it, and `E0202`
    /// for a value that may be.
    pub(super) fn for_field(&mut self, v: TExpr, owner: &Ty, i: usize, span: Span) -> TExpr {
        let (Some(bits), Ty::Int(it)) = (self.sigs.field_bits(owner, i), &v.ty) else {
            return v;
        };
        let (least, most) = Sigs::bits_hold(*it, bits.width);
        let (lo, hi) = self.may_be(&v);
        if lo >= least && hi <= most {
            return v;
        }
        let name = self.cell_name(owner, i);
        let line = self.sources.line_col(bits.span.file, bits.span.lo).0;
        let note = format!(
            "`{name}` is declared with `@bits({}, {})`, on line {line}",
            bits.start, bits.width
        );
        let wide = match bits.width {
            1 => "1 bit".to_string(),
            n => format!("{n} bits"),
        };
        let d = match v.cval {
            Some(n) => Diagnostic::new(
                "E0214",
                span,
                format!("{n} is outside `{name}`, which holds {least} to {most}"),
            )
            .label(format!("does not fit in {wide}")),
            None => Diagnostic::new(
                "E0202",
                span,
                format!(
                    "`{name}` holds {least} to {most}, and this `{}` may be another number",
                    it.name()
                ),
            )
            .label(format!("may not fit in {wide}"))
            .help(format!(
                "give the field a type with a range, `type Name = {} in {least}..{};`, and convert with `Name(...)`",
                it.name(),
                most + 1
            )),
        };
        self.diags.push(d.note(note));
        error_expr(span)
    }

    /// The least and the greatest number an integer may be, by its type and
    /// by where it is read from.
    fn may_be(&self, e: &TExpr) -> (i128, i128) {
        if let Some(v) = e.cval {
            return (v, v);
        }
        match (&e.kind, &e.ty) {
            (TExprKind::Field(b, i), Ty::Int(it)) => match self.sigs.field_bits(&b.ty, *i) {
                Some(bits) => Sigs::bits_hold(*it, bits.width),
                None => (it.min(), it.max()),
            },
            (TExprKind::BitMethod(crate::tast::BitOp::Field, _, args), Ty::Int(it)) => {
                match args[1].cval {
                    Some(w) if !it.signed() && (1..=64).contains(&w) => {
                        Sigs::bits_hold(*it, w as u32)
                    }
                    _ => (it.min(), it.max()),
                }
            }
            (TExprKind::Widen(x), _) => self.may_be(x),
            // What does not fit in the type ends in a trap.
            (TExprKind::Convert(ConvKind::Checked | ConvKind::Sat, x), Ty::Int(it)) => {
                let (lo, hi) = self.may_be(x);
                (lo.clamp(it.min(), it.max()), hi.clamp(it.min(), it.max()))
            }
            (_, Ty::Int(it)) => (it.min(), it.max()),
            (_, Ty::Ranged(r)) => {
                let r = &self.sigs.ranges[r.0];
                (r.lo, r.max)
            }
            _ => (i128::MIN, i128::MAX),
        }
    }
}
