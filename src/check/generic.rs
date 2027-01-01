//! Calls of templates: the arguments deduced and the notes of an instance.

use super::*;

/// Whether a type written in a template mentions one of its parameters.
pub(super) fn mentions_param(sigs: &Sigs, ty: &Ty, t: usize) -> bool {
    match ty {
        Ty::Param(tt, _) => *tt == t,
        Ty::Array(x, _) | Ty::Slice(x, _) | Ty::Opt(x) => mentions_param(sigs, x, t),
        Ty::Res(a, b) => mentions_param(sigs, a, t) || mentions_param(sigs, b, t),
        Ty::Fn(f) => {
            mentions_param(sigs, &f.ret, t)
                || f.params.iter().any(|p| mentions_param(sigs, &p.1, t))
        }
        Ty::Dyn(i, _) => sigs.iface_parts(*i).1.iter().any(|a| match a {
            GenArg::Ty(x) => mentions_param(sigs, x, t),
            GenArg::Val(_) => false,
        }),
        Ty::Struct(s) => sigs.structs[s.0].inst.is_some_and(|i| {
            sigs.instances[i].args.iter().any(|a| match a {
                GenArg::Ty(x) => mentions_param(sigs, x, t),
                GenArg::Val(_) => false,
            })
        }),
        _ => false,
    }
}

/// Matches a parameter type of template `t` against the type of an argument,
/// filling the arguments found so far; the first match wins (research.md R4).
pub(super) fn unify(sigs: &Sigs, p: &Ty, a: &Ty, t: usize, found: &mut [Option<GenArg>]) {
    match (p, a) {
        (Ty::Param(tt, i), _) if *tt == t => {
            if found[*i].is_none() {
                found[*i] = Some(GenArg::Ty(a.clone()));
            }
        }
        (Ty::Array(x, _), Ty::Array(y, _))
        | (Ty::Slice(x, _), Ty::Slice(y, _))
        | (Ty::Slice(x, _), Ty::Array(y, _))
        | (Ty::Opt(x), Ty::Opt(y)) => unify(sigs, x, y, t, found),
        // A plain value for an optional.
        (Ty::Opt(x), y) if !matches!(y, Ty::Opt(_)) => unify(sigs, x, y, t, found),
        (Ty::Res(x1, x2), Ty::Res(y1, y2)) => {
            unify(sigs, x1, y1, t, found);
            unify(sigs, x2, y2, t, found);
        }
        // Two instances of one template: their arguments, one by one.
        (Ty::Struct(ps), Ty::Struct(as_)) => {
            let (Some(pi), Some(ai)) = (sigs.structs[ps.0].inst, sigs.structs[as_.0].inst) else {
                return;
            };
            let (pi, ai) = (&sigs.instances[pi], &sigs.instances[ai]);
            if pi.template != ai.template {
                return;
            }
            unify_args(sigs, &pi.args, &ai.args, t, found);
        }
        (Ty::Dyn(p, _), Ty::Dyn(a, _)) => {
            let ((pb, ps), (ab, as_)) = (sigs.iface_parts(*p), sigs.iface_parts(*a));
            if pb == ab {
                unify_args(sigs, ps, as_, t, found);
            }
        }
        (Ty::Fn(p), Ty::Fn(a)) if p.params.len() == a.params.len() => {
            for ((_, x), (_, y)) in p.params.iter().zip(&a.params) {
                unify(sigs, x, y, t, found);
            }
            unify(sigs, &p.ret, &a.ret, t, found);
        }
        _ => {}
    }
}

/// The arguments of two uses of one template or interface, one by one.
pub(super) fn unify_args(
    sigs: &Sigs,
    ps: &[GenArg],
    given: &[GenArg],
    t: usize,
    found: &mut [Option<GenArg>],
) {
    for (x, y) in ps.iter().zip(given) {
        if let (GenArg::Ty(x), GenArg::Ty(y)) = (x, y) {
            unify(sigs, x, y, t, found);
        }
    }
}

/// Deduces the value parameters of template `t` from the type of an
/// argument, against the parameter's type as written: `N` in `Box<N>` or in
/// `T[N]` is the value the argument's type has there (Chapter 18).
pub(super) fn deduce_values(
    sigs: &Sigs,
    written: &TypeExpr,
    a: &Ty,
    t: usize,
    found: &mut [Option<GenArg>],
) {
    let value_param = |te: &TypeExpr| -> Option<usize> {
        let name = match &te.kind {
            TypeKind::Named(None, n) => n,
            TypeKind::Value(e) => match &e.kind {
                ExprKind::Name(n) => n,
                _ => return None,
            },
            _ => return None,
        };
        sigs.templates[t]
            .params
            .iter()
            .position(|p| p.val_ty.is_some() && p.name == *name)
    };
    match (&written.kind, a) {
        (TypeKind::Array(x, len), Ty::Array(y, n)) => {
            if let ArrayLen::Expr(e) = len {
                if let ExprKind::Name(name) = &e.kind {
                    let i = sigs.templates[t]
                        .params
                        .iter()
                        .position(|p| p.val_ty.is_some() && p.name == *name);
                    if let Some(i) = i {
                        if found[i].is_none() {
                            found[i] = Some(GenArg::Val(Some(i128::from(*n))));
                        }
                    }
                }
            }
            deduce_values(sigs, x, y, t, found);
        }
        (TypeKind::Slice(x), Ty::Slice(y, _) | Ty::Array(y, _))
        | (TypeKind::Opt(x), Ty::Opt(y)) => deduce_values(sigs, x, y, t, found),
        (TypeKind::Opt(x), _) => deduce_values(sigs, x, a, t, found),
        (TypeKind::Const(x), _) => deduce_values(sigs, x, a, t, found),
        (TypeKind::Res(x1, x2), Ty::Res(y1, y2)) => {
            deduce_values(sigs, x1, y1, t, found);
            deduce_values(sigs, x2, y2, t, found);
        }
        (TypeKind::Generic(_, _, args), Ty::Struct(sid)) => {
            let Some(ii) = sigs.structs[sid.0].inst else {
                return;
            };
            for (w, got) in args.iter().zip(&sigs.instances[ii].args) {
                match (value_param(w), got) {
                    (Some(i), GenArg::Val(Some(v))) => {
                        if found[i].is_none() {
                            found[i] = Some(GenArg::Val(Some(*v)));
                        }
                    }
                    (_, GenArg::Ty(y)) => deduce_values(sigs, w, y, t, found),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

impl Checker<'_> {
    /// A call of a generic function: its arguments are written, or deduced
    /// from the arguments of the call (Chapter 18, research.md R4).
    pub(super) fn call_generic(
        &mut self,
        t: usize,
        written: Option<&Vec<ast::TypeExpr>>,
        args: &[Expr],
        nspan: Span,
        span: Span,
    ) -> TExpr {
        self.call_owned(t, (Vec::new(), None), written, args, nspan, span)
    }

    /// What the interfaces of the arguments found say of the others: the `T`
    /// of `I: Iterator<T>` is the one the type given for `I` declares.
    pub(super) fn deduce_ifaces(&self, t: usize, found: &mut [Option<GenArg>]) {
        for (i, p) in self.sigs.templates[t].params.iter().enumerate() {
            let Some(GenArg::Ty(ty)) = &found[i] else {
                continue;
            };
            let ty = ty.clone();
            for &need in &p.bounds {
                let (base, args) = self.sigs.iface_parts(need);
                if args.is_empty() {
                    continue;
                }
                if let Some(given) = self.sigs.declared_args(&ty, base, &self.env) {
                    unify_args(self.sigs, args, &given, t, found);
                }
            }
        }
    }

    /// A written argument of a template, for its parameter `i`.
    pub(super) fn template_arg(&mut self, t: usize, i: usize, w: &ast::TypeExpr) -> Option<GenArg> {
        let p = self.sigs.templates[t].params[i].clone();
        match p.val_ty {
            Some(_) => {
                let e = match &w.kind {
                    ast::TypeKind::Value(e) => (**e).clone(),
                    ast::TypeKind::Named(m, n) => crate::sigs::named_value(m.as_deref(), n, w.span),
                    _ => {
                        self.diags.error(
                            "E0205",
                            w.span,
                            format!("`{}` is a value, and this is a type", p.name),
                        );
                        return None;
                    }
                };
                let v =
                    crate::sigs::value_arg(self.sigs, self.module, &self.env, &e, &mut self.diags)?;
                Some(GenArg::Val(v))
            }
            None => {
                let ty = crate::sigs::resolve_type(
                    self.sigs,
                    self.module,
                    self.owner.as_ref(),
                    &self.env,
                    w,
                    false,
                    &mut self.diags,
                );
                (!ty.is_error()).then_some(GenArg::Ty(ty))
            }
        }
    }

    pub(super) fn struct_with_fn(&self, name: &str) -> Option<StructId> {
        self.sigs
            .structs
            .iter()
            .position(|s| s.module == self.module && s.fns.contains_key(name))
            .map(StructId)
    }

    /// Why the parameters of a method of an instance have their types, from
    /// the parameters of its template the abstract instance shows.
    pub(super) fn instance_notes(&self, f: usize, recv: &TExpr) -> Vec<(String, String)> {
        fn first_param(ty: &Ty) -> Option<usize> {
            match ty {
                Ty::Param(_, j) => Some(*j),
                Ty::Array(t, _) | Ty::Slice(t, _) | Ty::Opt(t) => first_param(t),
                Ty::Res(a, b) => first_param(a).or_else(|| first_param(b)),
                _ => None,
            }
        }
        let Some(inst) = self.sigs.fns[f].inst else {
            return Vec::new();
        };
        let Some(me) = self.sigs.inst_fns.iter().find(|x| x.fn_id == f) else {
            return Vec::new();
        };
        let Some(abs) = self.sigs.inst_fns.iter().find(|x| {
            x.is_abstract && x.module == me.module && x.item == me.item && x.method == me.method
        }) else {
            return Vec::new();
        };
        let file = self.sources.file(recv.span.file);
        let shown = file
            .text
            .get(recv.span.lo as usize..recv.span.hi as usize)
            .unwrap_or("")
            .to_string();
        let instance = &self.sigs.instances[inst];
        let names = &self.sigs.templates[instance.template].params;
        let mut out = Vec::new();
        for (p, ap) in self.sigs.fns[f]
            .params
            .iter()
            .zip(&self.sigs.fns[abs.fn_id].params)
        {
            let Some(j) = first_param(&ap.ty) else {
                continue;
            };
            let arg = match &instance.args[j] {
                GenArg::Ty(t) => self.tyname(t),
                GenArg::Val(Some(v)) => v.to_string(),
                GenArg::Val(None) => continue,
            };
            out.push((
                p.name.clone(),
                format!(
                    "`{}` is `{arg}` because `{shown}` is a `{}`",
                    names[j].name,
                    self.tyname(&recv.ty)
                ),
            ));
        }
        out
    }
}
