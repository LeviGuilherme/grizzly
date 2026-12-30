//! The constants that every type has, `T.size` and `T.align` (Chapter 32).

use super::*;

impl Checker<'_> {
    /// The type that an expression before a dot names: `u32`, `Self`, `T` in
    /// a template, `Header`, `net.Header` or `Pair<u8, u32>`.
    pub(super) fn type_named(&mut self, base: &Expr) -> Option<Ty> {
        match &base.kind {
            ExprKind::Name(n) if self.find_local(n).is_some() => None,
            ExprKind::Name(n) => {
                if let Some((i, a)) = self.env.get(n) {
                    let GenArg::Ty(t) = a else {
                        return None;
                    };
                    if let Some(of) = self.env.template {
                        let decl = self.sigs.templates[of].params[i].span;
                        crate::names::record(base.span, crate::names::Def::Generic(decl));
                    }
                    return Some(t.clone());
                }
                let ty = match self.sigs.lookup(self.module, n) {
                    Some(ItemRef::Struct(s)) if self.sigs.structs[s.0].pool => return None,
                    Some(ItemRef::Struct(s)) => Ty::Struct(s),
                    Some(ItemRef::Enum(e)) => Ty::Enum(e),
                    Some(ItemRef::Range(r)) => {
                        crate::names::record(base.span, crate::names::Def::Range(r));
                        Ty::Ranged(r)
                    }
                    Some(_) => return None,
                    None if n == "Self" => return self.owner.clone(),
                    None => Ty::from_primitive(n)?,
                };
                self.type_name(base.span, &ty);
                Some(ty)
            }
            ExprKind::Generic(inner, args) => {
                let (m, n) = match &inner.kind {
                    ExprKind::Name(n) => (None, n),
                    ExprKind::Field(m, n, _) => match &m.kind {
                        ExprKind::Name(m) => (Some(m.clone()), n),
                        _ => return None,
                    },
                    _ => return None,
                };
                let written = ast::TypeExpr {
                    kind: ast::TypeKind::Generic(m, n.clone(), args.clone()),
                    span: base.span,
                };
                Some(crate::sigs::resolve_type(
                    self.sigs,
                    self.module,
                    self.owner.as_ref(),
                    &self.env,
                    &written,
                    false,
                    &mut self.diags,
                ))
            }
            _ => self.type_of_module(base),
        }
    }

    /// `T.size` and `T.align`, when `field` is one of them and `base` names a
    /// type.
    pub(super) fn of_type(
        &mut self,
        base: &Expr,
        field: &str,
        fspan: Span,
        span: Span,
    ) -> Option<TExpr> {
        let generic = matches!(base.kind, ExprKind::Generic(..));
        if !matches!(field, "size" | "align") && !generic {
            return None;
        }
        let ty = self.type_named(base)?;
        if ty.is_error() {
            return Some(error_expr(span));
        }
        if let Ty::Enum(e) = &ty {
            // A variant with the name comes first.
            self.sigs.enums[e.0]
                .variant(field)
                .is_none()
                .then_some(())?;
        }
        let member = crate::names::Def::Member(ty.clone(), false, field.into());
        crate::names::record(fspan, member);
        if !matches!(field, "size" | "align") {
            let msg = format!("`{}` has no `{field}`", self.tyname(&ty));
            self.diags.error("E0207", fspan, msg);
            return Some(error_expr(span));
        }
        let number = Ty::Int(IntTy::Usize);
        // In a template on its own, or in a round that does not know the
        // type yet, the number is not known.
        let Some((size, align)) = self.sigs.measured(&ty, span) else {
            return Some(texpr(TExprKind::ValueParam(usize::MAX), number, span));
        };
        let v = i128::from(if field == "size" { size } else { align });
        let mut t = texpr(TExprKind::Int(v), number, span);
        t.cval = Some(v);
        Some(t)
    }
}
