//! The part of phase 3 that checks functions as values: closures and what
//! they capture, functions given by their name, and the calls of both
//! (Chapter 22).
//!
//! A closure is a struct with what it captured, by reference or, for a name
//! in brackets, by value, and a function that receives these and then its
//! own parameters (ADR-0039). Its body is checked as the one of any
//! function, with the variables around it as its first ones.

use super::*;

/// What a closure must be, as far as it is known.
pub(super) struct Shape {
    pub params: Vec<(ParamMode, Ty)>,
    /// `None` when the closure says it, as `U` in `map<U, F: U fn(T)>`.
    pub ret: Option<Ty>,
}

impl Checker<'_> {
    /// A closure where a value of type `expected` goes.
    pub(super) fn closure(&mut self, c: &ast::Closure, expected: Option<&Ty>, span: Span) -> TExpr {
        let sig = expected.and_then(|t| self.sigs.callable(t)).cloned();
        let Some(sig) = sig else {
            if !expected.is_some_and(Ty::is_error) {
                self.diags.push(
                    Diagnostic::new("E0201", span, "a closure goes only where a function does")
                        .label("the types of its parameters are not known here")
                        .help("give the variable a type, as in `bool fn(u8) test = b => b == 0;`"),
                );
            }
            return error_expr(span);
        };
        let shape = Shape {
            params: sig.params,
            ret: Some(sig.ret),
        };
        match self.closure_value(c, shape, span) {
            Some(t) => t,
            None => error_expr(span),
        }
    }

    /// The function around what is checked, if it is in one.
    pub(super) fn around(&self) -> Option<usize> {
        (self.fn_id != crate::sigs::OUTSIDE).then_some(self.fn_id)
    }

    /// A closure of a known shape: the struct with what it captures. `None`
    /// after an error, or when its body needs an instance not made yet.
    pub(super) fn closure_value(
        &mut self,
        c: &ast::Closure,
        shape: Shape,
        span: Span,
    ) -> Option<TExpr> {
        let id = self.sigs.closure_id(ClosureKey::Written(
            span,
            self.around(),
            self.copies.clone(),
        ));
        let carries = c.carried.is_some();
        let mut seen = Vec::new();
        let mut inner = Checker::bare(
            self.sigs,
            self.sources,
            self.contracts,
            self.module,
            self.fn_id,
        );
        for (name, vid) in self.scopes.iter().rev().flat_map(|s| s.iter().rev()) {
            if inner.scopes[0].iter().any(|(n, _)| n == name) {
                continue;
            }
            let l = &self.locals[*vid];
            let k = inner.locals.len();
            inner.scopes[0].push((name.clone(), k));
            let base = c_ident(name);
            let n = inner.c_names.entry(base.clone()).or_insert(0);
            let c_name = match *n {
                0 => base,
                n => format!("{base}_{n}"),
            };
            *n += 1;
            let carried = c.carried.iter().flatten().any(|(x, _)| x == name);
            inner.locals.push(Local {
                c_name,
                by_ref: true,
                mutable: l.mutable && !carried,
                read_only: l.read_only && !carried,
                ..l.clone()
            });
            if let Some((_, s)) = self.const_refs.iter().find(|(l, _)| l == vid) {
                inner.const_refs.push((k, *s));
            }
            seen.push(Seen {
                name: name.clone(),
                used: false,
                written: false,
                carried,
                at: span,
            });
        }
        for (name, at) in c.carried.iter().flatten() {
            if crate::names::is_cursor(name) {
                let names = self.visible();
                self.at_cursor(Place::Names(names), *at);
                continue;
            }
            match self.find_local(name) {
                Some(vid) => {
                    let l = &self.locals[vid];
                    let def = crate::names::Def::Local {
                        decl: l.span,
                        ty: l.ty.clone(),
                    };
                    crate::names::record(*at, def);
                }
                None => {
                    self.diags.push(
                        Diagnostic::new(
                            "E0101",
                            *at,
                            format!("cannot find `{name}` in this scope"),
                        )
                        .label("not declared"),
                    );
                    return None;
                }
            }
        }
        // A name in the brackets is carried even when the body does not use
        // it: a file given to a closure closes with it.
        for s in seen.iter_mut().filter(|s| s.carried) {
            s.used = true;
        }
        inner.owner = self.owner.clone();
        inner.env = self.env.clone();
        inner.copies = self.copies.clone();
        inner.closure = Some(InClosure {
            seen,
            carries,
            infer: false,
        });
        inner.scopes.push(Vec::new());
        let ok = inner.closure_as(id, Some(self), c, &shape.params, shape.ret, span);
        self.diags.extend(std::mem::take(&mut inner.diags));
        self.closures.extend(std::mem::take(&mut inner.closures));
        self.questions.append(&mut inner.questions);
        if !ok {
            return None;
        }
        let seen = inner.closure.map(|c| c.seen).unwrap_or_default();
        let mut fields = Vec::new();
        for s in seen.into_iter().filter(|s| s.used) {
            let vid = self.find_local(&s.name)?;
            let v = self.local_value(vid, s.at);
            if v.ty.is_error() {
                return None;
            }
            let v = if s.carried {
                self.consume(v)
            } else {
                if s.written {
                    self.changed(vid);
                }
                let ty = Ty::Ref(Box::new(v.ty.clone()), s.written);
                texpr(TExprKind::Borrow(Box::new(v)), ty, s.at)
            };
            if v.ty.is_error() {
                return None;
            }
            fields.push((fields.len(), v));
        }
        Some(texpr(
            TExprKind::InitStruct(StructId(id), fields),
            Ty::Struct(StructId(id)),
            span,
        ))
    }

    /// Checks the body of the closure `id`, in the checker made for it, and
    /// gives the closure its struct and its function. `home` is the checker
    /// of the function around it. Whether it is right.
    pub(super) fn closure_as(
        &mut self,
        id: usize,
        home: Option<&Checker>,
        c: &ast::Closure,
        params: &[(ParamMode, Ty)],
        ret: Option<Ty>,
        span: Span,
    ) -> bool {
        let missed = self.sigs.missed.get();
        if c.params.len() != params.len() {
            let takes = |n: usize| format!("{n} parameter{}", if n == 1 { "" } else { "s" });
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    span,
                    format!(
                        "this closure has {}, and {} given to it",
                        takes(c.params.len()),
                        match params.len() {
                            0 => "nothing is".to_string(),
                            1 => "one value is".to_string(),
                            n => format!("{n} values are"),
                        }
                    ),
                )
                .label("another number of parameters"),
            );
            return false;
        }
        let mut own = Vec::new();
        let mut infos = Vec::new();
        for ((name, at), (mode, ty)) in c.params.iter().zip(params) {
            let info = ParamInfo {
                name: format!("a{}", infos.len()),
                ty: ty.clone(),
                mode: *mode,
                span: *at,
                mode_span: None,
                captured: false,
            };
            let k = self.declare_checked(name, *at, ty.clone(), true);
            self.locals[k].by_ref = info.by_pointer();
            self.locals[k].read_only = *mode == ParamMode::ConstRef;
            own.push(k);
            infos.push(info);
        }
        if let Some(k) = &mut self.closure {
            k.infer = ret.is_none();
        }
        self.ret = ret.clone().unwrap_or(Ty::Void);
        let mut body = match &c.body {
            ast::ClosureBody::Block(b) => self.block(b, true),
            ast::ClosureBody::Expr(e) => {
                let s = self.closure_expr(e, span);
                let held = std::mem::take(&mut self.held);
                let mut out = Vec::new();
                if !held.is_empty() {
                    out.push(TStmt::Hold(held, span));
                }
                out.extend(s);
                out
            }
        };
        self.report_literal_cuts();
        let ends_ok = matches!(&self.ret, Ty::Res(t, _) if **t == Ty::Void);
        if ends_ok && matches!(c.body, ast::ClosureBody::Expr(_)) && !returns(&body) {
            let ok = texpr(TExprKind::OkVoid, self.ret.clone(), span);
            body.push(TStmt::Return(Some(ok), span));
        }
        if self.ret != Ty::Void && !ends_ok && !self.ret.is_error() && !returns(&body) {
            if self.diags.is_empty() {
                self.diags.push(
                    Diagnostic::new(
                        "E0205",
                        span,
                        "this closure does not give a value on every path",
                    )
                    .label(format!("must give a `{}`", self.tyname(&self.ret))),
                );
            }
            return false;
        }
        if !self.diags.is_empty() || self.sigs.missed.get() != missed {
            return false;
        }
        // A variable whose type is not known yet, as the first list of a new
        // element: the closure is checked again when it is.
        let unknown = |k: usize| self.locals[k].ty.is_error();
        let mut seen = self.closure.iter().flat_map(|c| &c.seen).enumerate();
        if seen.any(|(k, s)| s.used && unknown(k)) {
            return false;
        }
        let mut fields = Vec::new();
        let mut captured = Vec::new();
        let mut first = Vec::new();
        for (k, s) in self.closure.iter().flat_map(|c| &c.seen).enumerate() {
            if !s.used {
                continue;
            }
            let ty = self.locals[k].ty.clone();
            let write = s.written && !s.carried;
            fields.push(FieldInfo {
                name: s.name.clone(),
                ty: if s.carried {
                    ty.clone()
                } else {
                    Ty::Ref(Box::new(ty.clone()), write)
                },
                is_pub: true,
                span: s.at,
                cell: false,
                promise: None,
                at: None,
                align: None,
                bits: None,
                label: None,
                skip: false,
            });
            captured.push(ParamInfo {
                name: format!("c{}", captured.len()),
                ty,
                mode: if write {
                    ParamMode::Ref
                } else {
                    ParamMode::ConstRef
                },
                span: self.locals[k].span,
                mode_span: None,
                captured: true,
            });
            first.push(k);
        }
        for (&k, p) in first.iter().zip(&captured) {
            self.locals[k].read_only = p.mode == ParamMode::ConstRef;
        }
        first.extend(own);
        captured.extend(infos);
        let sig = FnTy {
            params: params.to_vec(),
            ret: self.ret.clone(),
        };
        let home = home.and_then(Checker::around);
        let around = home.map(|f| &self.sigs.fns[f]);
        let base = match around {
            Some(f) => f.c_name.clone(),
            None => format!("{}_const", self.sigs.modules[self.module].c_prefix),
        };
        let name = format!("{base}_fn{}", self.sigs.closure_number(id));
        let info = FnInfo {
            module: self.module,
            name: "the closure".into(),
            is_pub: false,
            span,
            decl: span,
            params: captured,
            ret: self.ret.clone(),
            c_name: name.clone(),
            owner: self.owner.clone(),
            contract: Vec::new(),
            test: None,
            inline: false,
            no_traps: false,
            c: None,
            export: None,
            is_unsafe: false,
            inst: around.and_then(|f| f.inst),
            iface: None,
            unmet: None,
            from_decl: None,
            from: None,
        };
        let of = ClosureOf {
            f: id,
            sig: sig.clone(),
            home,
        };
        let st = closure_struct(self.module, self.sigs, of, fields, &name, span);
        self.sigs.keep_closure(id, st, Some(info));
        self.closures.insert(
            id,
            TFn {
                id,
                locals: std::mem::take(&mut self.locals),
                params: first,
                body,
                contract: None,
                after: None,
                dyn_uses: std::mem::take(&mut self.dyn_uses),
                fn_uses: std::mem::take(&mut self.fn_uses),
                hashed: std::mem::take(&mut self.hashed),
            },
        );
        true
    }

    /// The body of `x => value`.
    fn closure_expr(&mut self, e: &Expr, span: Span) -> Option<TStmt> {
        let infer = self.closure.as_ref().is_some_and(|c| c.infer);
        if infer {
            let t = self.expr(e, None);
            self.ret = t.ty.clone();
            if t.ty == Ty::Void || t.ty.is_error() {
                return Some(TStmt::Expr(t, e.span));
            }
            let t = self.consume(t);
            return Some(TStmt::Return(Some(t), e.span));
        }
        let ret = self.ret.clone();
        if is_ref_ty(&ret) {
            let t = self.ref_value(e, &ret);
            return Some(TStmt::Return(Some(t), e.span));
        }
        let hint = Some(&ret).filter(|t| **t != Ty::Void);
        let t = self.expr(e, hint);
        if t.ty.is_error() {
            return None;
        }
        let nothing = matches!(&ret, Ty::Res(t, _) if **t == Ty::Void);
        if t.ty == Ty::Void && (ret == Ty::Void || nothing) {
            return Some(TStmt::Expr(t, e.span));
        }
        if t.ty == Ty::Void || ret == Ty::Void {
            let (msg, label) = if ret == Ty::Void {
                (
                    "this closure gives a value, and none is expected".to_string(),
                    format!("this is a `{}`", self.tyname(&t.ty)),
                )
            } else {
                (
                    "this closure gives no value".to_string(),
                    format!("must give a `{}`", self.tyname(&ret)),
                )
            };
            let mut d = Diagnostic::new("E0205", span, msg).label(label);
            if ret == Ty::Void {
                d = d.help("write `{ _ = ...; }` as its body to discard the value");
            }
            self.diags.push(d);
            return None;
        }
        let gives = self.tyname(&t.ty);
        let before = self.diags.list.len();
        let t = self.coerce(t, &ret, e.span);
        // A value of another type makes it a closure of another shape.
        if let [d] = &mut self.diags.list[before..] {
            if d.code == "E0201" && t.ty.is_error() {
                let ret = self.tyname(&ret);
                let msg = format!("this closure gives a `{gives}`, and a `{ret}` is expected");
                self.diags.list[before] =
                    Diagnostic::new("E0205", span, msg).label(format!("its value is a `{gives}`"));
                return None;
            }
        }
        let t = self.consume(t);
        Some(TStmt::Return(Some(t), e.span))
    }

    /// `break` and `continue` in a closure, outside a loop of its own.
    pub(super) fn leaves_closure(&mut self, what: &str, span: Span) -> bool {
        if self.closure.is_none() {
            return false;
        }
        self.diags.push(
            Diagnostic::new("E0201", span, format!("`{what}` cannot leave a closure"))
                .label("the loop is outside the closure")
                .help("`return` ends the closure"),
        );
        true
    }

    /// A name that is a function, as a value: `printable`, `ascii.is_digit`,
    /// `Point.norm` or `larger<u8>`. `None` when it is something else.
    pub(super) fn fn_named(&mut self, e: &Expr, expected: Option<&Ty>) -> Option<TExpr> {
        let sig = expected.and_then(|t| self.sigs.callable(t)).cloned();
        let (f, at) = self.named_item(e)?;
        let f = match f {
            ItemRef::Fn(f) => f,
            ItemRef::Template(t) => self.instance_of(t, e, sig.as_ref(), at)?,
            _ => return None,
        };
        crate::names::record(at, crate::names::Def::Fn(f));
        if self.refuse_drop(f, e.span) {
            return Some(error_expr(e.span));
        }
        let info = &self.sigs.fns[f];
        if let Some(d) = info.not_a_value(e.span) {
            self.diags.push(d);
            return Some(error_expr(e.span));
        }
        let sid = StructId(self.sigs.fn_struct(f, e.span));
        let kind = TExprKind::InitStruct(sid, Vec::new());
        let t = texpr(kind, Ty::Struct(sid), e.span);
        // Where a template takes any function, the function itself; a `fn`
        // otherwise.
        let itself = expected == Some(&t.ty);
        if itself || expected.is_some_and(|t| self.sigs.kept(t).is_some()) {
            return Some(t);
        }
        Some(self.as_fn(t))
    }

    /// The function or template a name stands for, and where the name is.
    pub(super) fn named_item(&mut self, e: &Expr) -> Option<(ItemRef, Span)> {
        let item = match &e.kind {
            ExprKind::Name(n) => {
                if self.find_local(n).is_some() || self.env.get(n).is_some() {
                    return None;
                }
                (self.sigs.lookup(self.module, n)?, e.span)
            }
            ExprKind::Generic(inner, _) => {
                let (item, at) = self.named_item(inner)?;
                if !matches!(item, ItemRef::Template(_)) {
                    return None;
                }
                (item, at)
            }
            ExprKind::Field(base, name, at) => {
                if let ExprKind::Name(b) = &base.kind {
                    if self.find_local(b).is_some() || self.env.get(b).is_some() {
                        return None;
                    }
                    let owner = match self.sigs.lookup(self.module, b) {
                        Some(ItemRef::Struct(s)) => Some(Ty::Struct(s)),
                        Some(ItemRef::Enum(e)) => Some(Ty::Enum(e)),
                        None if b == "Self" => self.owner.clone(),
                        _ => None,
                    };
                    if let Some(owner) = owner {
                        self.type_name(base.span, &owner);
                        let f = self.sigs.method_of(&owner, name)?;
                        let module = self.sigs.module_of(&owner).unwrap_or(self.module);
                        if module != self.module && !self.sigs.fns[f].is_pub {
                            let shown = self.tyname(&owner);
                            self.private_fn(f, name, &shown, *at);
                        }
                        return Some((ItemRef::Fn(f), *at));
                    }
                }
                let (alias, Target::Module(m)) = self.module_alias(base)? else {
                    return None;
                };
                let item = self.sigs.lookup(m, name)?;
                if matches!(item, ItemRef::Fn(f) if self.sigs.is_c_var(f)) {
                    return None;
                }
                if m != self.module && !self.sigs.item_is_pub(item) {
                    match item {
                        ItemRef::Fn(f) => self.private_fn(f, name, &alias, *at),
                        ItemRef::Template(_) => self.private(name, &alias, *at),
                        _ => {}
                    }
                }
                (item, *at)
            }
            _ => return None,
        };
        match item.0 {
            ItemRef::Fn(_) => Some(item),
            ItemRef::Template(t) if self.sigs.templates[t].kind == crate::sigs::TemplKind::Fn => {
                Some(item)
            }
            _ => None,
        }
    }

    /// The instance of a function template given as a value: its arguments
    /// are written, or come from the type expected there.
    fn instance_of(&mut self, t: usize, e: &Expr, sig: Option<&FnTy>, at: Span) -> Option<usize> {
        let n = self.sigs.templates[t].params.len();
        let mut found: Vec<Option<GenArg>> = vec![None; n];
        if let ExprKind::Generic(_, written) = &e.kind {
            for (i, w) in written.iter().enumerate().take(n) {
                found[i] = self.template_arg(t, i, w);
            }
        } else if let Some(sig) = sig {
            let abs = crate::sigs::abstract_args(&self.sigs.templates[t], t);
            let i = self.sigs.inst_index.get(&(t, abs)).copied()?;
            let f = self.sigs.instances[i].fid?;
            let own = fn_sig(&self.sigs.fns[f]);
            for ((_, p), (_, a)) in own.params.iter().zip(&sig.params) {
                unify(self.sigs, p, a, t, &mut found);
            }
            unify(self.sigs, &own.ret, &sig.ret, t, &mut found);
        }
        let name = crate::modules::plain_name(&self.sigs.templates[t].name).to_string();
        if found.iter().any(Option::is_none) {
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    at,
                    format!("the arguments of `{name}` cannot be deduced here"),
                )
                .label("a template is a function only with its arguments")
                .help(format!("write them: `{name}<...>`")),
            );
            return None;
        }
        let args: Vec<GenArg> = found.into_iter().flatten().collect();
        let i = self.sigs.instance(t, &args, at)?;
        self.sigs.instances[i].fid
    }

    /// The position in template `t` of the parameter that `ty` is, when a
    /// `fn` type bounds it.
    pub(super) fn fn_bound(&self, t: usize, ty: &Ty) -> Option<usize> {
        match ty {
            Ty::Param(tt, i) if *tt == t => {
                self.sigs.templates[t].params[*i].func.as_ref().map(|_| *i)
            }
            _ => None,
        }
    }

    /// Deduces the parameter `pi` of template `t`, bound by a `fn` type, from
    /// the function `a` given for it, and with it what the bound names. The
    /// diagnostics say why when it is not one.
    pub(super) fn deduce_fn(
        &mut self,
        t: usize,
        pi: usize,
        a: &Expr,
        found: &mut [Option<GenArg>],
        span: Span,
    ) -> bool {
        let a = match &a.kind {
            ExprKind::NamedArg(_, _, v) => v.as_ref(),
            _ => a,
        };
        let Some(bound) = self.sigs.templates[t].params[pi].func.clone() else {
            return false;
        };
        let given = if let ExprKind::Closure(c) = &a.kind {
            let mut params = Vec::new();
            for (mode, ty) in &bound.params {
                let missed = self.sigs.missed.get();
                let Some(ty) = self.sigs.subst(ty, t, found, span) else {
                    if self.sigs.missed.get() == missed {
                        self.diags.push(
                            Diagnostic::new(
                                "E0205",
                                a.span,
                                "the types of this closure's parameters cannot be deduced here",
                            )
                            .label("nothing else in the call gives them"),
                        );
                    }
                    return false;
                };
                params.push((*mode, ty));
            }
            let ret = self.sigs.subst(&bound.ret, t, found, span);
            self.closure_value(c, Shape { params, ret }, a.span)
        } else {
            let named = match self.named_item(a) {
                Some((ItemRef::Fn(_), _)) => self.fn_named(a, None),
                Some(_) => {
                    let all = self
                        .sigs
                        .subst(&Ty::Fn(Box::new(bound.clone())), t, found, span);
                    self.fn_named(a, all.as_ref())
                }
                None => None,
            };
            match named {
                Some(v) => match v.kind {
                    TExprKind::ToFn(f) => Some(*f),
                    _ => None,
                },
                None => Some(self.expr(a, None))
                    .filter(|v| !v.ty.is_error())
                    // A closure that is kept is lent, as to any function.
                    .map(|v| match self.sigs.kept(&v.ty) {
                        Some(_) => self.as_fn(v),
                        None => v,
                    }),
            }
        };
        let Some(given) = given else {
            return false;
        };
        let Some(sig) = self.sigs.callable(&given.ty).cloned() else {
            let (tn, want) = (
                self.tyname(&given.ty),
                self.tyname(&Ty::Fn(Box::new(bound))),
            );
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    a.span,
                    format!("expected a function `{want}`, found `{tn}`"),
                )
                .label("not a function"),
            );
            return false;
        };
        for ((_, p), (_, g)) in bound.params.iter().zip(&sig.params) {
            unify(self.sigs, p, g, t, found);
        }
        unify(self.sigs, &bound.ret, &sig.ret, t, found);
        if found[pi].is_none() {
            found[pi] = Some(GenArg::Ty(given.ty));
        }
        true
    }

    /// Whether each function given to template `t` is what its bound says.
    pub(super) fn fn_args_fit(
        &mut self,
        t: usize,
        targs: &[GenArg],
        aparams: &[ParamInfo],
        args: &[Expr],
        nspan: Span,
    ) -> bool {
        for (i, ta) in targs.iter().enumerate() {
            let (GenArg::Ty(ty), Some(bound)) = (ta, &self.sigs.templates[t].params[i].func) else {
                continue;
            };
            let found: Vec<_> = targs.iter().cloned().map(Some).collect();
            let bound = Ty::Fn(Box::new(bound.clone()));
            let Some(want) = self.sigs.subst(&bound, t, &found, nspan) else {
                continue;
            };
            if matches!(&want, Ty::Fn(w) if self.sigs.callable(ty) == Some(w)) {
                continue;
            }
            let at = aparams
                .iter()
                .position(|p| p.ty == Ty::Param(t, i))
                .and_then(|k| args.get(k))
                .map_or(nspan, |a| a.span);
            let (tn, want) = (self.tyname(ty), self.tyname(&want));
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    at,
                    format!("expected a function `{want}`, found `{tn}`"),
                )
                .label("another type"),
            );
            return false;
        }
        true
    }

    /// A closure, or a parameter bound by a `fn` type, as a `fn`: it refers
    /// to where the closure is, which is a variable with no name when it is
    /// written there.
    pub(super) fn as_fn(&mut self, t: TExpr) -> TExpr {
        let Some(sig) = self.sigs.callable(&t.ty).cloned() else {
            return t;
        };
        if !self.fn_uses.contains(&t.ty) {
            self.fn_uses.push(t.ty.clone());
        }
        let span = t.span;
        let empty = matches!(&t.ty, Ty::Struct(s) if self.sigs.structs[s.0].fields.is_empty());
        let inner = if empty || self.is_place(&t) {
            t
        } else {
            let ty = t.ty.clone();
            let k = self.locals.len();
            self.locals.push(Local {
                name: "#closure".into(),
                ty: ty.clone(),
                mutable: false,
                c_name: format!("grz_env{k}"),
                by_ref: false,
                read_only: false,
                span,
                pool: false,
                global: false,
                part: None,
            });
            self.held.push(k);
            texpr(TExprKind::Stored(k, Box::new(t)), ty, span)
        };
        texpr(
            TExprKind::ToFn(Box::new(inner)),
            Ty::Fn(Box::new(sig)),
            span,
        )
    }

    /// A closure, or a function given by its name, where a `Closure<F, N>`
    /// is expected. `None` when it is something else.
    pub(super) fn keep(&mut self, e: &TExpr, target: &Ty, span: Span) -> Option<TExpr> {
        let kept = self.sigs.kept(target)?.clone();
        let Ty::Struct(s) = &e.ty else {
            return None;
        };
        let of = self.sigs.structs[s.0].closure.as_ref()?;
        if of.sig != kept.sig {
            return None;
        }
        if let (Some(size), Some(room)) = (self.sigs.carried_size(&e.ty), kept.room) {
            if size > room {
                self.too_much(e, target, (size, room), span);
                return Some(error_expr(span));
            }
        }
        if !self.fn_uses.contains(&e.ty) {
            self.fn_uses.push(e.ty.clone());
        }
        let kind = TExprKind::Keep(Box::new(e.clone()));
        Some(texpr(kind, target.clone(), span))
    }

    /// `E0215`: a closure that carries more than its `Closure<F, N>` holds.
    fn too_much(&mut self, e: &TExpr, target: &Ty, (size, room): (u64, u64), span: Span) {
        let Ty::Struct(s) = &e.ty else { return };
        let mut sizes = Vec::new();
        for f in &self.sigs.structs[s.0].fields {
            let n = self.sigs.layout(&f.ty).map_or(0, |(n, _)| n);
            sizes.push((format!("`{}`", f.name), n));
        }
        let same = sizes.iter().all(|(_, n)| *n == sizes[0].1);
        let bytes = |n: u64| format!("{n} byte{}", if n == 1 { "" } else { "s" });
        let label = match sizes.as_slice() {
            [(name, n)] => format!("{name} is {}", bytes(*n)),
            [(a, n), (b, _)] if same => format!("{a} and {b} are {} each", bytes(*n)),
            _ => sizes
                .iter()
                .map(|(name, n)| format!("{name} is {}", bytes(*n)))
                .collect::<Vec<_>>()
                .join(", "),
        };
        let shown = self.tyname(target);
        let sig = self.sigs.callable(target).cloned();
        let sig = sig.map(|s| self.tyname(&Ty::Fn(Box::new(s))));
        self.diags.push(
            Diagnostic::new(
                "E0215",
                span,
                format!(
                    "this closure carries {}, and a `{shown}` holds {room}",
                    bytes(size)
                ),
            )
            .label(label)
            .help(format!(
                "use a `Closure<{}, {size}>` or larger",
                sig.unwrap_or_default()
            )),
        );
    }

    /// `Closure<F, auto> f = ...;`: the closure in a `Closure` of the size
    /// it needs. `None` for any other declaration.
    pub(super) fn counted_closure(
        &mut self,
        te: &ast::TypeExpr,
        init: &Expr,
        els: Option<&OrElse>,
    ) -> Option<TExpr> {
        let (t, at) = self.sigs.auto_kept(self.module, te)?;
        if at.span != te.span {
            return None;
        }
        let f = self.auto_fn(te)?;
        let v = match els {
            Some(els) => self.or_else(init, els, None),
            None => self.expr(init, Some(&f)),
        };
        let v = self.unlent(v);
        if v.ty.is_error() {
            return Some(v);
        }
        if self.sigs.kept(&v.ty).is_some() && self.sigs.callable(&v.ty) == self.sigs.callable(&f) {
            return Some(v);
        }
        let closure = matches!(&v.ty, Ty::Struct(s) if self.sigs.structs[s.0].closure.is_some());
        if !closure || self.sigs.callable(&v.ty) != self.sigs.callable(&f) {
            let (want, got) = (self.tyname(&f), self.tyname(&v.ty));
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    init.span,
                    format!("a `Closure` keeps a closure `{want}`, found `{got}`"),
                )
                .label("not a closure written here"),
            );
            return Some(error_expr(init.span));
        }
        let size = self.sigs.carried_size(&v.ty).map(i128::from);
        let made = self
            .sigs
            .instance(t, &[GenArg::Ty(f), GenArg::Val(size)], te.span);
        let Some(sid) = made.and_then(|i| self.sigs.instances[i].sid) else {
            return Some(error_expr(init.span));
        };
        self.keep(&v, &Ty::Struct(sid), init.span)
    }

    /// A function given by its name, before it became a `fn`.
    fn unlent(&self, v: TExpr) -> TExpr {
        match v.kind {
            TExprKind::ToFn(inner) if !matches!(inner.kind, TExprKind::Stored(..)) => *inner,
            _ => v,
        }
    }

    /// The `F` of a `Closure<F, auto>`.
    fn auto_fn(&mut self, te: &ast::TypeExpr) -> Option<Ty> {
        let ast::TypeKind::Generic(_, _, args) = &te.kind else {
            return None;
        };
        let f = crate::sigs::resolve_type(
            self.sigs,
            self.module,
            self.owner.as_ref(),
            &self.env,
            &args[0],
            false,
            &mut self.diags,
        );
        matches!(f, Ty::Fn(_)).then_some(f)
    }

    /// What a function whose result is a `Closure<F, auto>` counts, while
    /// nothing was counted yet.
    pub(super) fn what_counts(
        &mut self,
        ret: &ast::TypeExpr,
    ) -> Option<(Ty, crate::sigs::AutoKey)> {
        let (_, te) = self.sigs.auto_kept(self.module, ret)?;
        if !self.sigs.fns[self.fn_id].ret.is_error() {
            return None;
        }
        let f = self.auto_fn(te)?;
        Some((f, (ret.span, self.env.args.clone())))
    }

    /// `return` in a function whose `Closure<F, auto>` is being counted. The
    /// result has no type yet, and the next round checks it again.
    pub(super) fn count_returned(&mut self, e: &Expr) -> TExpr {
        let Some((f, key)) = self.counts.clone() else {
            return error_expr(e.span);
        };
        let v = self.expr(e, Some(&f));
        let v = self.unlent(v);
        let inner = match &v.ty {
            Ty::Opt(t) | Ty::Res(t, _) => (**t).clone(),
            t => t.clone(),
        };
        if let Some(k) = self.sigs.kept(&inner) {
            self.sigs.count_auto(&key, k.room);
        } else if matches!(&inner, Ty::Struct(s) if self.sigs.structs[s.0].closure.is_some()) {
            self.sigs.count_auto(&key, self.sigs.carried_size(&inner));
        }
        error_expr(e.span)
    }

    /// A call of a value that is a function.
    pub(super) fn call_value(&mut self, f: TExpr, args: &[Expr], span: Span) -> TExpr {
        let Some(sig) = self.sigs.callable(&f.ty).cloned() else {
            if !f.ty.is_error() {
                if matches!(f.ty, Ty::Opt(_) | Ty::Res(..)) {
                    self.maybe_none(&f);
                } else {
                    self.diags.push(
                        Diagnostic::new("E0201", f.span, "this is not a function")
                            .label(format!("this is a `{}`", self.tyname(&f.ty))),
                    );
                }
            }
            self.args_only(args);
            return error_expr(span);
        };
        let params: Vec<ParamInfo> = sig
            .params
            .iter()
            .map(|(mode, ty)| ParamInfo {
                name: "_".into(),
                ty: ty.clone(),
                mode: *mode,
                span: f.span,
                mode_span: None,
                captured: false,
            })
            .collect();
        if self.sigs.may_reenter(&sig) {
            self.changed_through(&f);
        }
        let name = self.root_name(&f).trim_matches('`').to_string();
        match self.call_args(&name, &params, None, args, span) {
            Some(args) => texpr(TExprKind::CallFn(Box::new(f), args), sig.ret, span),
            None => error_expr(span),
        }
    }
}
