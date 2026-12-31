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
        if name == "to" {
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
        if !matches!(method, "read" | "write" | "offset") || !self.sigs.is_void(to) {
            return false;
        }
        let tn = self.tyname(ty);
        self.diags.push(
            Diagnostic::new(
                "E0805",
                at,
                format!("`{method}` needs to know what a `{tn}` reaches"),
            )
            .label("the pointer does not say")
            .help("say it first, as in `pointer.cast<u8>()`"),
        );
        true
    }
}
