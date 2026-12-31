//! Raw pointers (Chapter 30): `Ptr.to`, whose type says whether the pointer
//! writes, and `Ptr.at`, whose type is the one the program expects.

use super::*;

impl Checker<'_> {
    /// `Ptr`, `pointer.Ptr` or `Ptr<T>` before a dot, for a function that
    /// makes a pointer. `None` when the call is something else.
    pub(super) fn pointer_made(
        &mut self,
        base: &Expr,
        (name, nspan): (&str, Span),
        args: &[Expr],
        span: Span,
    ) -> Option<TExpr> {
        if let ExprKind::Generic(..) = &base.kind {
            let ty = self.type_named(base)?;
            if ty.is_error() {
                self.args_only(args);
                return Some(error_expr(span));
            }
            self.sigs.pointer(&ty)?;
            return Some(self.type_call(&ty, (name, nspan), None, args, span));
        }
        let item = match &base.kind {
            ExprKind::Name(n) if self.find_local(n).is_none() => self.sigs.lookup(self.module, n),
            ExprKind::Field(m, n, _) => match self.module_alias(m)?.1 {
                Target::Module(m) => self.sigs.lookup(m, n),
                _ => None,
            },
            _ => None,
        };
        let Some(ItemRef::Template(t)) = item else {
            return None;
        };
        self.sigs.pointer_template(t)?;
        let (ExprKind::Name(_) | ExprKind::Field(..)) = &base.kind else {
            return None;
        };
        let at = match &base.kind {
            ExprKind::Field(_, _, at) => *at,
            _ => base.span,
        };
        crate::names::record(at, crate::names::Def::Template(t));
        if name == "to" {
            let to = crate::names::Def::PartMember(false, "to".into());
            crate::names::record(nspan, to);
            return Some(self.pointer_to(args, span));
        }
        let want = match self.want.clone() {
            Some(Ty::Opt(t)) => Some(*t),
            other => other,
        };
        if let Some(ty) = want.filter(|t| self.sigs.pointer(t).is_some()) {
            return Some(self.type_call(&ty, (name, nspan), None, args, span));
        }
        self.diags.push(
            Diagnostic::new("E0205", base.span, "the type of `T` cannot be deduced here")
                .label("nothing in the call gives it")
                .help(format!("write it: `Ptr<...>.{name}(...)`")),
        );
        self.args_only(args);
        Some(error_expr(span))
    }

    /// `Ptr.to(&place)` and `Ptr.to(place)`: the address of a variable, or of
    /// the first element of an array or a slice.
    fn pointer_to(&mut self, args: &[Expr], span: Span) -> TExpr {
        let [a] = args else {
            self.diags
                .error("E0205", span, "`Ptr.to` takes one place of the program");
            self.args_only(args);
            return error_expr(span);
        };
        let (place, write) = match &a.kind {
            ExprKind::Borrow(v) => (v.as_ref(), true),
            _ => (a, false),
        };
        let place = self.expr(place, None);
        if place.ty.is_error() {
            return place;
        }
        // A slice made here, `&data[2..5]`, reaches a place that lasts.
        let lasts = self.is_place(&place) || place.ty.is_slice();
        if !lasts {
            self.diags.push(
                Diagnostic::new("E0201", a.span, "a pointer reaches a place of the program")
                    .label("this value has none")
                    .help("put it in a variable first"),
            );
            return error_expr(span);
        }
        if !self.has_address(&place) || write && !self.writable(&place, false) {
            return error_expr(span);
        }
        let elem = match &place.ty {
            Ty::Array(t, _) | Ty::Slice(t, _) => (**t).clone(),
            t => t.clone(),
        };
        if let Some(t) = self.sigs.pointer_to(write) {
            if let Some(d) = self.sigs.pointer_arg(t, &elem, a.span) {
                self.diags.push(d);
                return error_expr(span);
            }
            let ty = self.sigs.instance(t, &[GenArg::Ty(elem)], span);
            let ty = ty.and_then(|i| self.sigs.instances[i].sid).map(Ty::Struct);
            if let Some(ty) = ty {
                let of = place.ty.clone();
                let at = match of.is_slice() {
                    true => place,
                    false => texpr(TExprKind::Borrow(Box::new(place)), of, a.span),
                };
                return texpr(
                    TExprKind::Builtin(Builtin::MemAddress(write), vec![at]),
                    ty,
                    span,
                );
            }
        }
        error_expr(span)
    }

    /// Whether `from` is a pointer that `to` only reads through: `Ptr<T>` as
    /// `Ptr<const T>`, and the same under `?`.
    pub(super) fn pointer_narrows(&self, from: &Ty, to: &Ty) -> bool {
        match (from, to) {
            (Ty::Opt(a), Ty::Opt(b)) => self.pointer_narrows(a, b),
            _ => match (self.sigs.pointer(from), self.sigs.pointer(to)) {
                (Some((a, true)), Some((b, false))) => a == b,
                _ => false,
            },
        }
    }

    /// Whether a pointer is given to a function of C, where each one may be
    /// null.
    pub(super) fn pointer_to_c(&self, from: &Ty, to: &ParamInfo) -> bool {
        let of_c = |f| {
            self.sigs
                .modules
                .iter()
                .any(|m| m.file == f && m.side.is_some())
        };
        match &to.ty {
            Ty::Opt(t) if self.sigs.pointer(t).is_some() => {
                of_c(to.span.file) && (from == &**t || self.pointer_narrows(from, t))
            }
            _ => false,
        }
    }

    /// The name of a function where C asks for one to call (rule 25 of
    /// `specs/040-c-both-ways`): one that is exported, with what C gives and
    /// takes.
    pub(super) fn called_by_c(&mut self, e: &Expr, want: &Ty) -> Option<TExpr> {
        if !matches!(
            e.kind,
            ExprKind::Name(_) | ExprKind::Field(..) | ExprKind::Closure(..)
        ) {
            return None;
        }
        let sig = self.sigs.called_by_c(want)?;
        if let ExprKind::Closure(..) = &e.kind {
            self.diags.push(
                Diagnostic::new("E0805", e.span, "C cannot call a closure")
                    .label("C needs a function with a name of its own")
                    .help("write a function with `@export(\"name\")`, and give its name here"),
            );
            return Some(error_expr(e.span));
        }
        let (ItemRef::Fn(f), at) = self.named_item(e)? else {
            return None;
        };
        if self.sigs.fns[f].c.is_some() {
            return None;
        }
        crate::names::record(at, crate::names::Def::Fn(f));
        let info = &self.sigs.fns[f];
        if info.export.is_none() {
            let name = info.name.clone();
            // The attribute is there, and has its own error.
            self.diags.push(
                Diagnostic::new("E0805", e.span, format!("C cannot call `{name}`"))
                    .label("the function is not exported")
                    .help(format!(
                        "write `@export(\"{name}\")` before it, and make it `pub`"
                    )),
            );
            return Some(error_expr(e.span));
        }
        // C gives a pointer that may be null, and the entry holds a `Ptr<T>`
        // to its promise.
        let takes = |own: &Ty, c: &Ty| {
            let bare = match c {
                Ty::Opt(t) => &**t,
                t => t,
            };
            let to = match own {
                Ty::Opt(t) => &**t,
                t => t,
            };
            own == c || bare == to || self.pointer_narrows(bare, to)
        };
        let gives = |own: &Ty, c: &Ty| match c {
            Ty::Opt(t) => own == c || *own == **t || self.pointer_narrows(own, t),
            c => own == c,
        };
        let same = info.params.len() == sig.params.len()
            && (info.params.iter().zip(&sig.params)).all(|(p, (_, c))| takes(&p.ty, c))
            && gives(&info.ret, &sig.ret);
        if !same {
            let asked = self.tyname(&Ty::Fn(Box::new(sig)));
            let what = format!("C asks for a `{asked}`, and `{}` is not one", info.name);
            self.diags
                .push(Diagnostic::new("E0201", e.span, what).label("another type of function"));
            return Some(error_expr(e.span));
        }
        let inner = match want {
            Ty::Opt(t) => (**t).clone(),
            t => t.clone(),
        };
        let made = texpr(
            TExprKind::Builtin(Builtin::Exported(f), Vec::new()),
            inner,
            e.span,
        );
        Some(match want {
            Ty::Opt(_) => texpr(TExprKind::WrapSome(Box::new(made)), want.clone(), e.span),
            _ => made,
        })
    }

    /// An argument after the ones that a function of C declares: a number,
    /// `bool` or a pointer.
    pub(super) fn more_for_c(&mut self, a: &Expr) -> TExpr {
        let t = self.expr(a, None);
        let inside = match &t.ty {
            Ty::Opt(t) => t,
            t => t,
        };
        let goes = match &t.ty {
            Ty::Int(i) => i.bits() <= 64,
            Ty::Float(_) | Ty::Bool | Ty::Error => true,
            _ => self.sigs.pointer(inside).is_some(),
        };
        if goes {
            return t;
        }
        let tn = self.tyname(&t.ty);
        self.diags.push(
            Diagnostic::new("E0805", a.span, format!("a `{tn}` does not go to C here"))
                .label("only numbers, `bool` and pointers go after the parameters"),
        );
        error_expr(a.span)
    }

    /// `p.cast<U>()`: the same address, with another type. `U` may be `void`,
    /// or have `const` before it.
    pub(super) fn cast(
        &mut self,
        from: TExpr,
        to: &[ast::TypeExpr],
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let Some(t) = self.sigs.pointer_to(true) else {
            return error_expr(span);
        };
        if !args.is_empty() {
            self.diags.error("E0205", span, "`cast` takes no arguments");
            self.args_only(args);
            return error_expr(span);
        }
        let at = to.first().map_or(span, |t| t.span);
        let ty = crate::sigs::resolve_instance(
            self.sigs,
            (self.module, self.owner.as_ref(), &self.env),
            t,
            (to, at),
            &mut self.diags,
        );
        if ty.is_error() {
            return error_expr(span);
        }
        texpr(
            TExprKind::Builtin(Builtin::MemPointerAs, vec![from]),
            ty,
            span,
        )
    }

    /// `E0805`: what is behind the pointer has no size, so it is not read,
    /// written or counted.
    pub(super) fn pointer_blind(&mut self, ty: &Ty, method: &str, at: Span) -> bool {
        let Some((to, _)) = self.sigs.pointer(ty) else {
            return false;
        };
        if !matches!(method, "read" | "write" | "offset") {
            return false;
        }
        let blind = self.sigs.is_blind(to);
        if !blind && !self.sigs.is_void(to) {
            return false;
        }
        let tn = self.tyname(ty);
        self.diags.push(
            Diagnostic::new(
                "E0805",
                at,
                format!("`{method}` needs to know what a `{tn}` reaches"),
            )
            .label(match blind {
                true => "the header of C does not say what is in it",
                false => "the pointer does not say",
            })
            .help("say it first, as in `pointer.cast<u8>()`"),
        );
        true
    }
}
