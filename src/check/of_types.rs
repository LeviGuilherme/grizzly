//! The constants that every type has: `T.name`, `T.kind`, `T.size` and
//! `T.align` (Chapter 32).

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
                let mut at = inner.span;
                let (m, n) = match &inner.kind {
                    ExprKind::Name(n) => (None, n),
                    ExprKind::Field(of, n, nspan) => match &of.kind {
                        ExprKind::Name(m) => {
                            at = *nspan;
                            self.module_alias(of)?;
                            (Some(m.clone()), n)
                        }
                        _ => return None,
                    },
                    _ => return None,
                };
                let written = ast::TypeExpr {
                    kind: ast::TypeKind::Generic(m, n.clone(), args.clone()),
                    span: base.span,
                };
                let ty = crate::sigs::resolve_type(
                    self.sigs,
                    self.module,
                    self.owner.as_ref(),
                    &self.env,
                    &written,
                    false,
                    &mut self.diags,
                );
                self.type_name(at, &ty);
                Some(ty)
            }
            _ => self.type_of_module(base),
        }
    }

    /// `T.size` and the others, when `field` is one of them and `base` names a
    /// type, or a field of one (`check/parts.rs`).
    pub(super) fn of_type(
        &mut self,
        base: &Expr,
        field: &str,
        fspan: Span,
        span: Span,
    ) -> Option<TExpr> {
        let generic = matches!(base.kind, ExprKind::Generic(..));
        let list = matches!(field, "fields" | "variants");
        let word = generic || list || matches!(field, "size" | "align" | "name" | "kind");
        // The name of a `for` over fields has words of its own.
        if !word && self.copies.is_empty() && !crate::names::is_on() {
            return None;
        }
        if let ExprKind::Name(n) = &base.kind {
            let part = self.find_local(n).map(|id| self.locals[id].part.clone());
            if let Some(Some(p)) = part {
                self.part_named(&p, n, base.span);
                return Some(self.of_part(&p, field, fspan, span));
            }
        }
        if !word {
            return None;
        }
        let ty = self.type_named(base)?;
        self.of_param |= self.is_of_param(base);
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
        if list {
            let msg = format!("`{field}` is a list for a `for` to go through");
            self.diags.push(
                Diagnostic::new("E0201", span, msg)
                    .label("not a value")
                    .help(format!(
                        "write `for (x in T.{field})`, or `T.{field}.len()`"
                    )),
            );
            return Some(error_expr(span));
        }
        let waits = crate::sigs::depends(self.sigs, &ty);
        let unknown = |ty: Ty| texpr(TExprKind::ValueParam(usize::MAX), ty, span);
        match field {
            "name" if waits => return Some(unknown(Ty::str())),
            "name" => {
                let name = self.tyname(&ty).into_bytes();
                return Some(texpr(TExprKind::Str(name), Ty::str(), span));
            }
            "kind" => {
                let t = self.kind_of(&ty, span);
                return Some(if waits { unknown(t.ty) } else { t });
            }
            _ => {}
        }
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
