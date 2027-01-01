//! Calls: of functions, methods, templates and interfaces, and their arguments.

use super::*;

/// A parameter of a function of the standard library.
pub(super) fn param(name: &str, ty: Ty, mode: ParamMode) -> ParamInfo {
    ParamInfo {
        name: name.into(),
        ty,
        mode,
        span: Span::new(crate::span::FileId(0), 0, 0),
        mode_span: None,
        captured: false,
    }
}

impl Checker<'_> {
    pub(super) fn call(&mut self, callee: &Expr, args: &[Expr], span: Span) -> TExpr {
        let mut t = self.call_of(callee, args, span);
        if let TExprKind::Call(f, _) = &t.kind {
            let named = match &callee.kind {
                ExprKind::Generic(inner, _) => inner.as_ref(),
                _ => callee,
            };
            let at = match &named.kind {
                ExprKind::Field(_, _, mspan) => Some(*mspan),
                ExprKind::Name(_) => Some(named.span),
                _ => None,
            };
            if let Some(at) = at {
                crate::names::record(at, crate::names::Def::Fn(self.dot_named(*f)));
            }
            // Nothing runs after `trap.end()`, as after a `panic`.
            let info = &self.sigs.fns[*f];
            if self.sigs.is_of_trap(info.module, &info.name, "end") {
                t.kind = TExprKind::Builtin(Builtin::Task(TaskFn::TrapEnd), Vec::new());
            }
        }
        t
    }

    /// Notes, for the editor, that a name is the one of a struct or an enum.
    pub(crate) fn type_name(&self, at: Span, ty: &Ty) {
        match ty {
            Ty::Struct(s) => crate::names::record(at, crate::names::Def::Struct(*s)),
            Ty::Enum(e) => crate::names::record(at, crate::names::Def::Enum(*e)),
            _ => {}
        }
    }

    pub(super) fn call_of(&mut self, callee: &Expr, args: &[Expr], span: Span) -> TExpr {
        if let Some(t) = self.part_call(callee, args, span) {
            return t;
        }
        if let ExprKind::Generic(inner, targs) = &callee.kind {
            let word = match &inner.kind {
                ExprKind::Name(n) | ExprKind::Field(_, n, _) => crate::names::is_cursor(n),
                _ => false,
            };
            if word {
                let t = self.expr(inner, None);
                self.args_only(args);
                return t;
            }
            if let ExprKind::Name(n) = &inner.kind {
                if let Some(ItemRef::Template(t)) = self.sigs.lookup(self.module, n) {
                    return self.call_generic(t, Some(targs), args, inner.span, span);
                }
            }
            // `value.name<u32>(...)`: a method with parameters of its own.
            if let ExprKind::Field(base, name, mspan) = &inner.kind {
                // `sync.atomic<u32>(...)`: a function of a module.
                if let Some((alias, Target::Module(m))) = self.module_alias(base) {
                    if let Some(ItemRef::Template(t)) = self.sigs.lookup(m, name) {
                        if self.sigs.templates[t].kind == crate::sigs::TemplKind::Fn {
                            if !self.sigs.templates[t].is_pub {
                                self.private(name, &alias, span);
                            }
                            return self.call_generic(t, Some(targs), args, *mspan, span);
                        }
                    }
                }
                let of_type = match &base.kind {
                    ExprKind::Name(b) if self.find_local(b).is_none() => {
                        match self.sigs.lookup(self.module, b) {
                            Some(ItemRef::Struct(s)) => Some(Ty::Struct(s)),
                            Some(ItemRef::Enum(e)) => Some(Ty::Enum(e)),
                            None if b == "Self" => self.owner.clone(),
                            _ => None,
                        }
                    }
                    _ => self.type_of_module(base),
                };
                if let Some(t) = of_type {
                    if self.sigs.own_template(&t, name).is_some() {
                        self.type_name(base.span, &t);
                        return self.type_call(&t, (name, *mspan), Some(targs), args, span);
                    }
                } else if self.named_item(inner).is_none() {
                    let b = self.expr(base, None);
                    if b.ty.is_error() {
                        self.args_only(args);
                        return b;
                    }
                    if name == "cast" && self.sigs.pointer(&b.ty).is_some() {
                        if let Some((t, _)) = self.sigs.own_template(&b.ty, "cast") {
                            crate::names::record(*mspan, crate::names::Def::Template(t));
                        }
                        return self.cast(b, targs, args, span);
                    }
                    if let Some(t) = self.owned_call(&b, (name, *mspan), Some(targs), args, span) {
                        return t;
                    }
                }
            }
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    callee.span,
                    "only a generic function takes arguments before its call",
                )
                .label("not a generic function")
                .help("if `<` and `>` compare values here, write the comparison in parentheses: `(a < b)`"),
            );
            self.args_only(args);
            return error_expr(span);
        }
        match &callee.kind {
            ExprKind::Name(n) | ExprKind::Field(_, n, _) if crate::names::is_cursor(n) => {
                let t = self.expr(callee, None);
                self.args_only(args);
                t
            }
            ExprKind::Name(n) if self.find_local(n).is_none() => {
                if let Some(Ty::Int(it)) = Ty::from_primitive(n) {
                    return self.convert(ConvKind::Checked, it, args, span);
                }
                if let Some(t @ Ty::Float(_)) = Ty::from_primitive(n) {
                    return self.convert_float(t, args, span);
                }
                if n == "rune" {
                    self.diags.push(
                        Diagnostic::new("E0202", span, "not every number is a letter")
                            .label("a conversion to `rune`")
                            .help("`rune.from(n)` gives the letter, or `none`"),
                    );
                    self.args_only(args);
                    return error_expr(span);
                }
                match self.sigs.lookup(self.module, n) {
                    Some(ItemRef::Fn(f)) => self.call_fn(f, None, args, span),
                    Some(ItemRef::Range(r)) => {
                        crate::names::record(callee.span, crate::names::Def::Range(r));
                        self.convert_range(ConvKind::Checked, r, args, span)
                    }
                    Some(ItemRef::Template(t)) => {
                        self.call_generic(t, None, args, callee.span, span)
                    }
                    None if self.mem_module() == Some(self.module) && is_mem_builtin(n) => {
                        self.mem_call(n, callee.span, args, span)
                    }
                    None if matches!(n.as_str(), "take" | "panic" | "assert") => {
                        let word = crate::names::Def::Language(n.clone());
                        crate::names::record(callee.span, word);
                        match n.as_str() {
                            "take" => self.take(args, span),
                            "panic" => self.panic(args, span),
                            _ => self.assert(args, span),
                        }
                    }
                    Some(ItemRef::Const(_)) => {
                        let f = self.expr(callee, None);
                        self.call_value(f, args, span)
                    }
                    Some(_) => {
                        self.diags
                            .error("E0201", callee.span, format!("`{n}` is not a function"));
                        self.args_only(args);
                        error_expr(span)
                    }
                    None => {
                        let mut d = Diagnostic::new(
                            "E0101",
                            callee.span,
                            format!("cannot find function `{n}` in this scope"),
                        )
                        .label("not declared");
                        if let Some(s) = self.struct_with_fn(n) {
                            let info = &self.sigs.fns[self.sigs.structs[s.0].fns[n]];
                            let sname = &self.sigs.structs[s.0].name;
                            d = d.help(if info.is_method() {
                                format!("`{n}` is a method of `{sname}`: call it with a dot, as in `value.{n}(...)`")
                            } else {
                                format!("`{n}` is declared in `{sname}`: call it as `{sname}.{n}(...)`")
                            });
                        }
                        self.diags.push(d);
                        self.args_only(args);
                        error_expr(span)
                    }
                }
            }
            ExprKind::Field(base, method, mspan) => {
                if let Some(pool) = self.pool_place(base) {
                    return self.pool_call(pool, base, (method, *mspan), args, span);
                }
                if let ExprKind::Name(b) = &base.kind {
                    if self.find_local(b).is_none() {
                        // `u32.parse(text)`, `f64.parse(text)`, `bool.parse(text)`.
                        if let Some(t) = Ty::from_primitive(b) {
                            let word = crate::names::Def::Member(t.clone(), false, method.clone());
                            crate::names::record(*mspan, word);
                            if matches!(t, Ty::Int(_) | Ty::Float(_) | Ty::Bool) {
                                if let Some(p) = self.parse_call(&t, method, *mspan, args, span) {
                                    return p;
                                }
                            }
                            if t == Ty::str() {
                                return self.str_call(method, *mspan, args, span);
                            }
                            if t == Ty::Rune && method == "from" {
                                let params =
                                    [param("number", Ty::Int(IntTy::U32), ParamMode::Value)];
                                let ret = Ty::Opt(Box::new(Ty::Rune));
                                let (b, name) = (Builtin::RuneFrom, "rune.from");
                                return self.builtin(b, name, &params, ret, args, span);
                            }
                            if !matches!(t, Ty::Int(_)) {
                                self.diags.error(
                                    "E0101",
                                    *mspan,
                                    format!("`{b}` has no function `{method}`"),
                                );
                                self.args_only(args);
                                return error_expr(span);
                            }
                        }
                        if let Some(Ty::Int(it)) = Ty::from_primitive(b) {
                            let kind = match method.as_str() {
                                "wrap" => ConvKind::Wrap,
                                "sat" => ConvKind::Sat,
                                "from_be" | "from_le" if it.bits() > 8 => {
                                    return self.order_back(it, method == "from_be", args, span);
                                }
                                _ => {
                                    self.diags.error(
                                        "E0101",
                                        *mspan,
                                        format!("`{b}` has no function `{method}`"),
                                    );
                                    return error_expr(span);
                                }
                            };
                            return self.convert(kind, it, args, span);
                        }
                        if let Some(ItemRef::Range(r)) = self.sigs.lookup(self.module, b) {
                            crate::names::record(base.span, crate::names::Def::Range(r));
                            return self.range_call(r, method, *mspan, args, span);
                        }
                        let owner = match self.sigs.lookup(self.module, b) {
                            Some(ItemRef::Struct(s)) => Some(Ty::Struct(s)),
                            Some(ItemRef::Enum(e)) => Some(Ty::Enum(e)),
                            None if b == "Self" => self.owner.clone(),
                            _ => None,
                        };
                        match owner {
                            Some(Ty::Enum(e)) => {
                                crate::names::record(base.span, crate::names::Def::Enum(e));
                                return self.enum_call(e, method, *mspan, args, span);
                            }
                            Some(t) => {
                                if let Ty::Struct(s) = &t {
                                    crate::names::record(base.span, crate::names::Def::Struct(*s));
                                }
                                return self.type_call(&t, (method, *mspan), None, args, span);
                            }
                            None => {}
                        }
                    }
                }
                if let Some(t) = self.pointer_made(base, (method, *mspan), args, span) {
                    return t;
                }
                match self.type_of_module(base) {
                    Some(Ty::Enum(e)) => return self.enum_call(e, method, *mspan, args, span),
                    Some(Ty::Ranged(r)) => return self.range_call(r, method, *mspan, args, span),
                    Some(t) => return self.type_call(&t, (method, *mspan), None, args, span),
                    None => {}
                }
                if let Some((alias, target)) = self.module_alias(base) {
                    if !matches!(target, Target::Module(_)) {
                        let word =
                            crate::names::Def::InModule(self.module, alias.clone(), method.clone());
                        crate::names::record(*mspan, word);
                    }
                    return match target {
                        Target::StdIo => self.io_call(method, *mspan, args, span),
                        Target::StdFs => self.fs_call(method, *mspan, args, span),
                        Target::Options => {
                            self.args_only(args);
                            self.expr(callee, None);
                            error_expr(span)
                        }
                        Target::Module(m) => match self.sigs.lookup(m, method) {
                            None if Some(m) == self.mem_module()
                                && is_mem_builtin(method)
                                && self.in_library() =>
                            {
                                self.mem_call(method, *mspan, args, span)
                            }
                            Some(ItemRef::Fn(f)) if self.sigs.is_c_var(f) => {
                                let f = self.expr(callee, None);
                                self.call_value(f, args, span)
                            }
                            Some(ItemRef::Fn(f)) => {
                                // The library calls its own functions.
                                let std =
                                    |m: usize| crate::modules::is_std(&self.sigs.modules[m].key);
                                let own = std(self.module) && std(self.sigs.fns[f].module);
                                if !self.sigs.fns[f].is_pub && !own {
                                    self.private_fn(f, method, &alias, span);
                                }
                                self.call_fn(f, None, args, span)
                            }
                            Some(ItemRef::Range(r)) => {
                                if !self.sigs.ranges[r.0].is_pub {
                                    self.private(method, &alias, span);
                                }
                                crate::names::record(*mspan, crate::names::Def::Range(r));
                                self.convert_range(ConvKind::Checked, r, args, span)
                            }
                            Some(ItemRef::Template(t))
                                if self.sigs.templates[t].kind == crate::sigs::TemplKind::Fn =>
                            {
                                if !self.sigs.templates[t].is_pub {
                                    self.private(method, &alias, span);
                                }
                                self.call_generic(t, None, args, *mspan, span)
                            }
                            Some(ItemRef::Const(_)) => {
                                let f = self.expr(callee, None);
                                self.call_value(f, args, span)
                            }
                            _ => {
                                let d = self.sigs.refusal(m, method, *mspan);
                                self.diags.push(d.unwrap_or_else(|| {
                                    let what =
                                        format!("module `{alias}` has no function `{method}`");
                                    Diagnostic::new("E0101", *mspan, what)
                                }));
                                self.args_only(args);
                                error_expr(span)
                            }
                        },
                    };
                }
                if let ExprKind::Name(b) = &base.kind {
                    if self.find_local(b).is_none()
                        && self.sigs.lookup(self.module, b).is_none()
                        && !crate::names::is_cursor(b)
                    {
                        self.diags.push(
                            Diagnostic::new(
                                "E0101",
                                base.span,
                                format!("cannot find `{b}` in this scope"),
                            )
                            .label("not declared")
                            .help(match b.as_str() {
                                "io" => "add `import std.io;` at the top of the file",
                                "fs" => "add `import std.fs;` at the top of the file",
                                _ => "import the module that declares it",
                            }),
                        );
                        self.args_only(args);
                        return error_expr(span);
                    }
                }
                let b = self.expr(base, None);
                if self.pointer_blind(&b.ty, method, *mspan) {
                    self.args_only(args);
                    return error_expr(span);
                }
                if self.inner_pool(&b.ty) {
                    return self.pool_call(b, base, (method, *mspan), args, span);
                }
                // A field that is a function: `op.run(3)`.
                if let Ty::Struct(s) = &b.ty {
                    let field = self.sigs.structs[s.0].fields.iter();
                    if field
                        .clone()
                        .any(|f| f.name == *method && self.sigs.callable(&f.ty).is_some())
                    {
                        let f = self.expr(callee, None);
                        return self.call_value(f, args, span);
                    }
                }
                if method == "iter" && args.is_empty() && self.elem_of(&b.ty).is_some() {
                    return self.iter_of(base, &b.ty, *mspan, span);
                }
                if method == "read" && b.ty == Ty::File {
                    let word = crate::names::Def::Member(Ty::File, true, method.clone());
                    crate::names::record(*mspan, word);
                    return self.read_block(base, args, *mspan, span);
                }
                let has = self.sigs.has_method(&b.ty, method, &self.env);
                // Each copy says what a type not known yet has.
                let waits = b.ty.is_error() || crate::sigs::depends(self.sigs, &b.ty);
                if !has && !waits && !matches!(b.ty, Ty::Dyn(..)) {
                    let word = crate::names::Def::Member(b.ty.clone(), true, method.clone());
                    crate::names::record(*mspan, word);
                }
                // A function a program gives the type comes first.
                if let (false, Some(f)) = (has, self.letters_fn(&b.ty, method)) {
                    let to = self.sigs.fns[f].params[0].ty.clone();
                    let b = if b.ty == Ty::Rune {
                        let number = TExprKind::EnumNumber(Box::new(b));
                        texpr(number, to, base.span)
                    } else {
                        self.coerce(b, &to, base.span)
                    };
                    return self.call_fn(f, Some(b), args, span);
                }
                if method == "len" && matches!(b.ty, Ty::Array(..) | Ty::Slice(..) | Ty::Error) {
                    if !args.is_empty() {
                        self.diags
                            .error("E0205", span, "`len()` takes no arguments");
                    }
                    return match b.ty {
                        // A length that is a value parameter of the template
                        // being checked on its own is not a constant there.
                        Ty::Array(_, n) if crate::types::is_unknown_len(n) => {
                            texpr(TExprKind::Len(Box::new(b)), Ty::Int(IntTy::Usize), span)
                        }
                        Ty::Array(_, n) => {
                            let mut t =
                                texpr(TExprKind::Int(n as i128), Ty::Int(IntTy::Usize), span);
                            t.cval = Some(n as i128);
                            t
                        }
                        Ty::Slice(..) => {
                            texpr(TExprKind::Len(Box::new(b)), Ty::Int(IntTy::Usize), span)
                        }
                        _ => error_expr(span),
                    };
                }
                if self.sigs.has_method(&b.ty, method, &self.env)
                    && !matches!(b.ty, Ty::Struct(_) | Ty::Enum(_) | Ty::Param(..))
                {
                    return self.method_call(b, method, *mspan, args, span);
                }
                if let Some(h) = self.builtin_hash(&b, method, args, span) {
                    return h;
                }
                if method == "len" && b.ty == Ty::Rune {
                    if !args.is_empty() {
                        self.diags
                            .error("E0205", span, "`len()` takes no arguments");
                        self.args_only(args);
                    }
                    let len = TExprKind::Builtin(Builtin::RuneLen, vec![b]);
                    return texpr(len, Ty::Int(IntTy::Usize), span);
                }
                if let Some(t) = self.lanes_call(&b, method, *mspan, args, span) {
                    return t;
                }
                if let Ty::Int(it) = b.ty {
                    return self.bit_method(it, b, method, *mspan, args, span);
                }
                if matches!(
                    b.ty,
                    Ty::Struct(_) | Ty::Enum(_) | Ty::Param(..) | Ty::Dyn(..)
                ) {
                    return self.method_call(b, method, *mspan, args, span);
                }
                if matches!(b.ty, Ty::Opt(_) | Ty::Res(..)) {
                    self.maybe_none(&b);
                    self.args_only(args);
                    return error_expr(span);
                }
                if !b.ty.is_error() {
                    self.diags.error(
                        "E0201",
                        *mspan,
                        format!("`{}` has no function `{method}`", self.tyname(&b.ty)),
                    );
                }
                self.args_only(args);
                error_expr(span)
            }
            _ => {
                let f = self.expr(callee, None);
                self.call_value(f, args, span)
            }
        }
    }

    /// `call_generic` of a function written in a struct or an interface: its
    /// first arguments are `known`, from the type of the value `recv` it is
    /// called on.
    pub(super) fn call_owned(
        &mut self,
        t: usize,
        (known, recv): (Vec<GenArg>, Option<TExpr>),
        written: Option<&Vec<ast::TypeExpr>>,
        args: &[Expr],
        nspan: Span,
        span: Span,
    ) -> TExpr {
        let tinfo = &self.sigs.templates[t];
        if tinfo.kind != crate::sigs::TemplKind::Fn {
            self.diags.error(
                "E0201",
                nspan,
                format!("`{}` is a type, not a function", tinfo.name),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let tname = crate::modules::plain_name(&tinfo.name).to_string();
        let first = known.len();
        let n = tinfo.params.len() - first;
        let mut found: Vec<Option<GenArg>> = known.into_iter().map(Some).collect();
        found.resize(first + n, None);
        if let Some(ws) = written {
            // The type of a closure has no name: one bound by a `fn` type is
            // left out, or every one is written.
            let named: Vec<usize> = (first..first + n)
                .filter(|&i| ws.len() == n || tinfo.params[i].func.is_none())
                .collect();
            if ws.len() != named.len() {
                let n = named.len();
                self.diags.error(
                    "E0205",
                    nspan,
                    format!(
                        "`{tname}` takes {n} argument(s) before its call, and {} are written",
                        ws.len()
                    ),
                );
                self.args_only(args);
                return error_expr(span);
            }
            for (&i, w) in named.iter().zip(ws) {
                let a = self.template_arg(t, i, w);
                let Some(a) = a else {
                    self.args_only(args);
                    return error_expr(span);
                };
                found[i] = Some(a);
            }
        }
        // The abstract instance holds the parameter types with `T` in them.
        let abs_args: Vec<GenArg> = self.sigs.templates[t]
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| match p.val_ty {
                Some(_) => GenArg::Val(None),
                None => GenArg::Ty(Ty::Param(t, i)),
            })
            .collect();
        let Some(ai) = self.sigs.inst_index.get(&(t, abs_args)).copied() else {
            self.args_only(args);
            return error_expr(span);
        };
        let Some(afid) = self.sigs.instances[ai].fid else {
            self.args_only(args);
            return error_expr(span);
        };
        if recv.is_some() && !self.sigs.fns[afid].is_method() {
            self.on_the_type(&tname, &recv, nspan);
            self.args_only(args);
            return error_expr(span);
        }
        // The value before the dot is already typed.
        let on = usize::from(recv.is_some());
        let aparams = self.sigs.fns[afid].params.clone();
        let aparams = aparams[on.min(aparams.len())..].to_vec();
        let mut broken = false;
        let mut missing_fn = false;
        self.deduce_ifaces(t, &mut found);
        if found.iter().any(Option::is_none) {
            // Deduce: type the arguments on their own and match them
            // against the parameters, left to right.
            // The arguments that have a type of their own first, then the
            // type the call's value is expected to have, then the literals.
            let ret = match &self.sigs.fns[afid].ret {
                Ty::Ref(t, _) => (**t).clone(),
                ret => ret.clone(),
            };
            let mut order: Vec<usize> = (0..args.len().min(aparams.len()))
                .filter(|&i| !self.flexible(&args[i]))
                .collect();
            order.push(usize::MAX);
            order.extend((0..args.len().min(aparams.len())).filter(|&i| self.flexible(&args[i])));
            // A function given for a parameter bound by a `fn` type comes last:
            // the types of a closure's parameters come from the others.
            order.sort_by_key(|&i| i != usize::MAX && self.fn_bound(t, &aparams[i].ty).is_some());
            for i in order {
                if i == usize::MAX {
                    if let Some(want) = self.want.clone() {
                        unify(self.sigs, &ret, &want, t, &mut found);
                    }
                    continue;
                }
                let (p, a) = (&aparams[i], &args[i]);
                // A value parameter still to find may be in any parameter
                // whose type names a template (`Box<N>`).
                let values_left = self.sigs.templates[t]
                    .params
                    .iter()
                    .zip(&found)
                    .any(|(tp, f)| tp.val_ty.is_some() && f.is_none());
                if !mentions_param(self.sigs, &p.ty, t) && !values_left {
                    continue;
                }
                let mut scratch = Diags::default();
                std::mem::swap(&mut scratch, &mut self.diags);
                let locals = self.locals.len();
                let held = self.held.len();
                if let Some(pi) = self.fn_bound(t, &p.ty) {
                    let found_one = self.deduce_fn(t, pi, a, &mut found, span);
                    self.forget_locals(locals);
                    self.held.truncate(held);
                    std::mem::swap(&mut scratch, &mut self.diags);
                    if !found_one {
                        // What is wrong with the function is told here: the
                        // call may never be checked against it.
                        self.diags.extend(scratch);
                        missing_fn = true;
                    }
                    continue;
                }
                // `&x` for a `ref` parameter: the type is the one of `x`.
                let a = match &a.kind {
                    ExprKind::NamedArg(_, _, v) => v.as_ref(),
                    _ => a,
                };
                let a = match &a.kind {
                    ExprKind::Borrow(v) => v.as_ref(),
                    _ => a,
                };
                let ta = self.expr(a, None);
                self.forget_locals(locals);
                self.held.truncate(held);
                std::mem::swap(&mut scratch, &mut self.diags);
                if ta.ty.is_error() {
                    broken = true;
                } else {
                    unify(self.sigs, &p.ty, &ta.ty, t, &mut found);
                    // A list where a slice is expected gives its elements
                    // (Chapter 16).
                    if let (Ty::Slice(x, _), Some(elem)) = (&p.ty, self.seq_elem(&ta.ty)) {
                        unify(self.sigs, x, &elem, t, &mut found);
                    }
                    if let Some(written) = self.sigs.templates[t].param_types.get(on + i) {
                        let written = written.clone();
                        deduce_values(self.sigs, &written, &ta.ty, t, &mut found);
                    }
                    self.deduce_ifaces(t, &mut found);
                }
            }
        }
        if missing_fn {
            return error_expr(span);
        }
        if broken && found.iter().any(Option::is_none) {
            // An argument with an error of its own was already reported.
            self.args_only(args);
            return error_expr(span);
        }
        if let Some(i) = found.iter().position(Option::is_none) {
            let pname = self.sigs.templates[t].params[i].name.clone();
            let fname = tname;
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    nspan,
                    format!("the type of `{pname}` cannot be deduced here"),
                )
                .label("nothing in the call gives it")
                .help(format!("write it: `{fname}<...>(...)`")),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let targs: Vec<GenArg> = found.into_iter().map(Option::unwrap).collect();
        // Each type must be what its parameter is bound by (E0702), told at
        // the argument that gave it.
        for (i, ta) in targs.iter().enumerate() {
            let GenArg::Ty(ty) = ta else { continue };
            let wrong = self.sigs.linear_arg(ty, nspan);
            if let Some(d) = wrong
                .or_else(|| self.sigs.atomic_arg(t, ty, nspan))
                .or_else(|| self.sigs.quant_arg(t, ty, nspan))
            {
                self.diags.push(d);
                self.args_only(args);
                return error_expr(span);
            }
            for &need in &self.sigs.templates[t].params[i].bounds.clone() {
                let known: Vec<_> = targs.iter().cloned().map(Some).collect();
                let Some(need) = self.sigs.subst_iface(need, t, &known) else {
                    self.args_only(args);
                    return error_expr(span);
                };
                if self.sigs.implements(ty, need, &self.env) {
                    continue;
                }
                fn holds(ty: &Ty, t: usize, i: usize) -> bool {
                    match ty {
                        Ty::Param(tt, ii) => *tt == t && *ii == i,
                        Ty::Array(x, _) | Ty::Slice(x, _) | Ty::Opt(x) => holds(x, t, i),
                        Ty::Res(a, b) => holds(a, t, i) || holds(b, t, i),
                        _ => false,
                    }
                }
                let at = aparams
                    .iter()
                    .position(|p| holds(&p.ty, t, i))
                    .and_then(|k| args.get(k))
                    .map_or(nspan, |a| a.span);
                let (tn, iname) = (self.tyname(ty), self.sigs.iface_name(need));
                self.diags.push(
                    Diagnostic::new("E0702", at, format!("`{tn}` is not a `{iname}`"))
                        .label(format!("this is a `{tn}`"))
                        .note(format!("`{tn}` does not declare `{iname}`")),
                );
                self.args_only(args);
                return error_expr(span);
            }
        }
        if !self.fn_args_fit(t, &targs, &aparams, args, nspan) {
            self.args_only(args);
            return error_expr(span);
        }
        match self.sigs.instance(t, &targs, span) {
            Some(i) => match self.sigs.instances[i].fid {
                Some(f) => self.call_fn(f, recv, args, span),
                None => error_expr(span),
            },
            None => {
                // Made in the next round (research.md R1).
                self.args_only(args);
                error_expr(span)
            }
        }
    }

    /// `E0201`: a function that does not take `Self` first, called on a
    /// value.
    pub(super) fn on_the_type(&mut self, name: &str, recv: &Option<TExpr>, nspan: Span) {
        let sname = recv
            .as_ref()
            .map(|r| self.tyname(&r.ty))
            .unwrap_or_default();
        self.diags.push(
            Diagnostic::new(
                "E0201",
                nspan,
                format!("`{name}` does not take a `{sname}` first: call it on the type"),
            )
            .help(format!("write `{sname}.{name}(...)`")),
        );
    }

    /// A function that an interface gives the value's type, or a method with
    /// parameters of its own (Chapter 22). `None` when there is none.
    pub(super) fn owned_call(
        &mut self,
        recv: &TExpr,
        (name, nspan): (&str, Span),
        written: Option<&Vec<ast::TypeExpr>>,
        args: &[Expr],
        span: Span,
    ) -> Option<TExpr> {
        let own = self.sigs.own_template(&recv.ty, name);
        let (t, known) = own.or_else(|| self.sigs.given(&recv.ty, name, &self.env))?;
        let info = &self.sigs.templates[t];
        let instance = self.sigs.concrete_inst(self.fn_id);
        if info.module != self.module && !info.is_pub && !instance {
            let sname = self.tyname(&recv.ty);
            self.private(name, &sname, nspan);
        }
        let known = (known, Some(recv.clone()));
        Some(self.call_owned(t, known, written, args, nspan, span))
    }

    /// `u32.from_be(x)` and `u32.from_le(x)`, which exchange the same bytes
    /// as the way there (Chapter 30).
    fn order_back(&mut self, it: IntTy, big: bool, args: &[Expr], span: Span) -> TExpr {
        let name = if big { "from_be" } else { "from_le" };
        let [x] = args else {
            let msg = format!("`{}.{name}` takes one number", it.name());
            self.diags
                .push(Diagnostic::new("E0205", span, msg).label(format!("{} given", args.len())));
            self.args_only(args);
            return error_expr(span);
        };
        let ty = Ty::Int(it);
        let v = self.expr(x, Some(&ty));
        let v = self.coerce(v, &ty, x.span);
        if v.ty.is_error() {
            return v;
        }
        let op = if big {
            crate::tast::BitOp::ToBe
        } else {
            crate::tast::BitOp::ToLe
        };
        texpr(TExprKind::BitMethod(op, Box::new(v), Vec::new()), ty, span)
    }

    /// `Type.name(...)`: a function of the struct that does not take the
    /// struct first (FR-031).
    pub(super) fn type_call(
        &mut self,
        owner: &Ty,
        (name, nspan): (&str, Span),
        written: Option<&Vec<ast::TypeExpr>>,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        if matches!(name, "parse" | "parse_base")
            && matches!(owner, Ty::Int(_) | Ty::Float(_) | Ty::Bool)
        {
            if let Some(t) = self.parse_call(owner, name, nspan, args, span) {
                return t;
            }
        }
        let sname = self.tyname(owner);
        let module = self.sigs.module_of(owner).unwrap_or(self.module);
        let Some(&f) = self.sigs.fns_of(owner).and_then(|t| t.get(name)) else {
            if let Some((t, known)) = self.sigs.own_template(owner, name) {
                if module != self.module && !self.sigs.templates[t].is_pub {
                    self.private(name, &sname, nspan);
                }
                return self.call_owned(t, (known, None), written, args, nspan, span);
            }
            self.diags.push(
                Diagnostic::new(
                    "E0101",
                    nspan,
                    format!("`{sname}` has no function `{name}`"),
                )
                .label("not declared in the type"),
            );
            self.args_only(args);
            return error_expr(span);
        };
        if self.sigs.fns[f].is_method() {
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    nspan,
                    format!("`{name}` is a method: call it on a value of `{sname}`"),
                )
                .help(format!("write `value.{name}(...)`")),
            );
            self.args_only(args);
            return error_expr(span);
        }
        if module != self.module && !self.sigs.fns[f].is_pub {
            self.private_fn(f, name, &sname, span);
        }
        self.call_fn(f, None, args, span)
    }

    /// `value.name(...)`: a method of the value's struct (FR-030). The value
    /// is the first argument, and the dot supplies its `&`.
    /// `E0205` for a `write` on a `ReadReg`, with the field it is.
    fn read_only_register(&self, recv: &TExpr, ty: &str, at: Span) -> Diagnostic {
        let field = match &recv.kind {
            TExprKind::Field(base, i) => match &base.ty {
                Ty::Struct(s) => Some(&self.sigs.structs[s.0].fields[*i]),
                _ => None,
            },
            _ => None,
        };
        let what = field.map_or("this".into(), |f| format!("`{}`", f.name));
        let msg = format!("{what} is a `{ty}`, which can only be read");
        let d = Diagnostic::new("E0205", at, msg).label("no `write` on a read-only register");
        match field {
            Some(f) => {
                let line = self.sources.line_col(f.span.file, f.span.lo).0;
                d.note(format!("declared as `{ty} {}` on line {line}", f.name))
            }
            None => d,
        }
    }

    pub(super) fn method_call(
        &mut self,
        recv: TExpr,
        name: &str,
        nspan: Span,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let owner = recv.ty.clone();
        // `out.print(...)` inside a `show`: the writer takes a format.
        if owner == Ty::Struct(crate::sigs::WRITER) && (name == "print" || name == "println") {
            return self.print(name == "println", args, span);
        }
        if let Ty::Dyn(..) = owner {
            return self.dyn_call(recv, name, nspan, args, span);
        }
        if name == "format" && self.is_text(&owner) {
            return self.format_into(recv, args, span);
        }
        if let Some(t) = self.lanes_call(&recv, name, nspan, args, span) {
            return t;
        }
        let sname = self.tyname(&owner);
        let module = self.sigs.module_of(&owner).unwrap_or(self.module);
        let Some(f) = self.sigs.method_of(&owner, name) else {
            if let Some(h) = self.builtin_hash(&recv, name, args, span) {
                return h;
            }
            if let Some(t) = self.owned_call(&recv, (name, nspan), None, args, span) {
                return t;
            }
            let field = match &owner {
                Ty::Struct(s) => self.sigs.structs[s.0].fields.iter().any(|x| x.name == name),
                _ => false,
            };
            if matches!(owner, Ty::Param(..)) {
                self.diags.push(
                    Diagnostic::new(
                        "E0701",
                        nspan,
                        format!("`{name}` is called on a `{sname}`, and no interface it is bound by has it"),
                    )
                    .label(format!("`{sname}` may not have `{name}`"))
                    .help(format!("bound `{sname}` by an interface that requires `{name}`")),
                );
                self.args_only(args);
                return error_expr(span);
            }
            if name == "write" && self.sigs.register(&owner) == Some(false) {
                self.diags
                    .push(self.read_only_register(&recv, &sname, nspan));
                self.args_only(args);
                return error_expr(span);
            }
            if matches!(name, "spawn" | "spawn_sized") && self.sigs.is_supervised(&owner) {
                self.diags.push(
                    Diagnostic::new(
                        "E0513",
                        nspan,
                        "a supervised group does not lend variables to its tasks",
                    )
                    .label("a task that fails could leave them half changed")
                    .help("give the task what it needs, with `start`"),
                );
                // The work keeps its own errors.
                let work = Ty::Fn(Box::new(crate::types::FnTy {
                    params: Vec::new(),
                    ret: Ty::Void,
                }));
                if let Some((last, rest)) = args.split_last() {
                    self.args_only(rest);
                    self.expr(last, Some(&work));
                }
                return error_expr(span);
            }
            let mut d =
                Diagnostic::new("E0207", nspan, format!("`{sname}` has no method `{name}`"))
                    .label("unknown method");
            if field {
                d = d.help(format!("`{name}` is a field: write it without `()`"));
            }
            self.diags.push(d);
            self.args_only(args);
            return error_expr(span);
        };
        if let Some((arg, need)) = self.sigs.unmet_in(f, &self.env) {
            let (an, iname) = (self.tyname(&arg), self.sigs.iface_name(need));
            self.diags.push(
                Diagnostic::new("E0702", nspan, format!("`{an}` is not a `{iname}`"))
                    .label(format!("`{name}` exists only where it is a `{iname}`"))
                    .note(format!(
                        "`{name}` requires `{iname}`, and `{sname}` holds a `{an}`"
                    )),
            );
            self.args_only(args);
            return error_expr(span);
        }
        if let (Ty::Param(t, i), Some(iface)) = (&owner, self.sigs.fns[f].iface) {
            if !self.sigs.implements(&owner, iface, &self.env) {
                let (pn, iname) = (self.tyname(&owner), self.sigs.iface_name(iface));
                let _ = (t, i);
                self.diags.push(
                    Diagnostic::new(
                        "E0701",
                        nspan,
                        format!("`{name}` is called on a `{pn}`, which is not known to be a `{iname}` here"),
                    )
                    .label(format!("`{pn}` may not have `{name}`"))
                    .help(format!("add `where {pn}: {iname}`")),
                );
                self.args_only(args);
                return error_expr(span);
            }
        }
        if !self.sigs.fns[f].is_method() {
            self.on_the_type(name, &Some(recv), nspan);
            self.args_only(args);
            return error_expr(span);
        }
        // In an instance, what the interface of a `T` requires is called on
        // the type that has it: the template says what it may call.
        // So is the `next` a `for` calls.
        let by_for = matches!(recv.kind, TExprKind::Local(id) if self.locals[id].name == "#for");
        let instance = self.sigs.concrete_inst(self.fn_id) || by_for;
        // Also where an argument is wrong.
        if !by_for {
            crate::names::record(nspan, crate::names::Def::Fn(f));
        }
        if module != self.module && !self.sigs.fns[f].is_pub && !instance {
            self.private_fn(f, name, &sname, span);
        }
        self.call_fn(f, Some(recv), args, span)
    }

    pub(super) fn args_only(&mut self, args: &[Expr]) {
        for a in args {
            let a = match &a.kind {
                ExprKind::NamedArg(_, _, v) => v.as_ref(),
                ExprKind::Borrow(v) => v.as_ref(),
                _ => a,
            };
            if !matches!(a.kind, ExprKind::Str(_) | ExprKind::None) {
                self.expr(a, None);
            }
        }
    }

    pub(super) fn call_fn(
        &mut self,
        f: usize,
        recv: Option<TExpr>,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let f = self.dot_of(f, args);
        let info = self.sigs.fns[f].clone();
        if let Some(Ty::Struct(s)) = &info.owner {
            let st = &self.sigs.structs[s.0];
            if st.name == "Heap" && self.sigs.modules[st.module].key == "std.mem" {
                self.heap_call("mem.Heap", &info.name, span);
                if !self.in_library() {
                    return error_expr(span);
                }
            }
        }
        if self.refuse_drop(f, span) {
            self.args_only(args);
            return error_expr(span);
        }
        let ret = info.ret.clone();
        // `printf("...", n, x)`: C takes more arguments after the ones it
        // declares.
        let more = self.sigs.crossing(f).is_some_and(|c| c.more);
        let (args, rest) = match more && args.len() > info.params.len() {
            true => args.split_at(info.params.len()),
            false => (args, &[][..]),
        };
        let notes = match &recv {
            Some(r) => self.instance_notes(f, r),
            None => Vec::new(),
        };
        let saved = std::mem::replace(&mut self.arg_notes, notes);
        let checked = self.call_args(&info.name, &info.params, recv, args, span);
        self.arg_notes = saved;
        let rest: Vec<TExpr> = rest.iter().map(|a| self.more_for_c(a)).collect();
        if rest.iter().any(|t| t.ty.is_error()) {
            return error_expr(span);
        }
        match checked {
            Some(mut targs) => {
                targs.extend(rest);
                self.texts_for_c(f, &targs);
                self.contract_known(f, &targs, span);
                texpr(TExprKind::Call(f, targs), ret, span)
            }
            None => error_expr(span),
        }
    }

    /// `E0805`: a chip has no memory for a copy of a text, so C receives one
    /// that the program carries.
    fn texts_for_c(&mut self, f: usize, args: &[TExpr]) {
        let info = &self.sigs.fns[f];
        let side = self.sigs.modules[info.module].side.as_ref();
        let texts = side.and_then(|s| s.texts.get(&info.name));
        let (Some(texts), true) = (texts, crate::target::current().is_board()) else {
            return;
        };
        for a in texts.iter().filter_map(|n| args.get(*n)) {
            let carried = match &a.kind {
                TExprKind::Str(_) => true,
                TExprKind::Global(c) => {
                    let c = &self.sigs.consts[*c];
                    !c.global && matches!(c.value, ConstVal::Str(_))
                }
                _ => false,
            };
            if !carried {
                let msg = "this text is not known at compile time";
                self.diags.push(
                    Diagnostic::new("E0805", a.span, msg)
                        .label("C needs it with a zero at the end")
                        .help(
                            "a chip has no memory for a copy: give a text in quotes or a constant",
                        ),
                );
            }
        }
    }

    /// A call whose arguments are known at compile time and break the
    /// contract of the function is an error here, not a trap (Chapter 12).
    pub(super) fn contract_known(&mut self, f: usize, args: &[TExpr], span: Span) {
        let Some(clause) = self.contracts.get(f).and_then(Option::as_ref) else {
            return;
        };
        let env: Vec<Option<i128>> = args.iter().map(|a| a.cval).collect();
        let c = &clause.cond;
        if eval_known(c, &env) != Some(0) && !self.known_broken(clause, args, span) {
            return;
        }
        let info = &self.sigs.fns[f];
        let file = self.sources.file(c.span.file);
        let text = file
            .text
            .get(c.span.lo as usize..c.span.hi as usize)
            .unwrap_or("")
            .to_string();
        let line = self.sources.line_col(c.span.file, c.span.lo).0;
        // The argument the contract is about, when it uses only one.
        let mut used = Vec::new();
        locals_in(c, &mut used);
        used.sort_unstable();
        used.dedup();
        let one = match used.as_slice() {
            [p] => args.get(*p).and_then(|a| a.cval.map(|v| (a.span, v))),
            _ => None,
        };
        let mut d = match one {
            Some((at, v)) => Diagnostic::new(
                "E0214",
                at,
                format!("`{}` requires `{text}`, and this is {v}", info.name),
            ),
            None => Diagnostic::new(
                "E0214",
                span,
                format!("`{}` requires `{text}`, and this call does not", info.name),
            ),
        }
        .label("does not meet the contract");
        d = d.note(format!(
            "the contract is declared at {}:{line}",
            file.display
        ));
        self.diags.push(d);
    }

    /// Matches the arguments of a call to the parameters: positional ones
    /// first, then the ones given by name (FR-036), and checks the `&` of
    /// each one (FR-010). `recv` is the value before the dot of a method.
    pub(super) fn call_args(
        &mut self,
        fname: &str,
        params: &[ParamInfo],
        recv: Option<TExpr>,
        args: &[Expr],
        span: Span,
    ) -> Option<Vec<TExpr>> {
        let skip = usize::from(recv.is_some());
        let mut slots: Vec<Option<&Expr>> = vec![None; params.len()];
        let mut positional = 0;
        let mut ok = true;
        let mut extra = 0;
        let mut seen_named = false;
        for a in args {
            if let ExprKind::NamedArg(name, nspan, value) = &a.kind {
                seen_named = true;
                if crate::names::is_cursor(name) {
                    let given = |p: &ParamInfo| {
                        args.iter()
                            .any(|a| matches!(&a.kind, ExprKind::NamedArg(n, ..) if *n == p.name))
                    };
                    let left = params
                        .iter()
                        .skip(skip + positional)
                        .filter(|p| !given(p))
                        .map(|p| (p.name.clone(), p.ty.clone()))
                        .collect();
                    self.at_cursor(Place::Param(left), *nspan);
                    ok = false;
                    continue;
                }
                match params.iter().skip(skip).position(|p| p.name == *name) {
                    Some(i) => {
                        let i = i + skip;
                        let (decl, ty) = (params[i].span, params[i].ty.clone());
                        crate::names::record(*nspan, crate::names::Def::Local { decl, ty });
                        if slots[i].is_some() {
                            self.diags
                                .error("E0205", *nspan, format!("`{name}` is given twice"));
                            ok = false;
                        }
                        slots[i] = Some(value);
                    }
                    None => {
                        let mut d = Diagnostic::new(
                            "E0205",
                            *nspan,
                            format!("`{fname}` has no parameter named `{name}`"),
                        )
                        .label("unknown name");
                        if let Some(close) =
                            closest(name, params.iter().skip(skip).map(|p| p.name.as_str()))
                        {
                            d = d
                                .help(format!("there is a parameter named `{close}`"))
                                .edit(*nspan, format!(".{close}"));
                        }
                        self.diags.push(d);
                        self.expr(value, None);
                        ok = false;
                    }
                }
            } else {
                if seen_named {
                    self.diags.push(
                        Diagnostic::new(
                            "E0205",
                            a.span,
                            "an argument without a name comes before the named ones",
                        )
                        .label("after a named argument"),
                    );
                    ok = false;
                }
                if positional + skip < params.len() {
                    slots[positional + skip] = Some(a);
                } else {
                    extra += 1;
                }
                positional += 1;
            }
        }
        let missing: Vec<&str> = params
            .iter()
            .enumerate()
            .skip(skip)
            .filter(|(i, _)| slots[*i].is_none())
            .map(|(_, p)| p.name.as_str())
            .collect();
        if extra > 0 || (!missing.is_empty() && ok) {
            let given = args.len();
            let want = params.len() - skip;
            let mut d = Diagnostic::new(
                "E0205",
                span,
                format!(
                    "`{fname}` takes {want} argument{}, but {given} {} given",
                    if want == 1 { "" } else { "s" },
                    if given == 1 { "was" } else { "were" }
                ),
            )
            .label("wrong number of arguments");
            if extra == 0 {
                d = d.help(format!(
                    "missing: {}",
                    missing
                        .iter()
                        .map(|m| format!("`{m}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            self.diags.push(d);
            ok = false;
        }
        if !ok && crate::names::has_cursor() {
            // The cursor may be in a value whose type the parameter says.
            for (p, a) in params.iter().zip(&slots) {
                if let Some(a) = a {
                    self.argument(fname, p, a);
                }
            }
            return None;
        }
        if !ok {
            for a in args {
                if !matches!(a.kind, ExprKind::NamedArg(..)) {
                    self.args_only(std::slice::from_ref(a));
                }
            }
            return None;
        }
        let mut out = Vec::new();
        if let Some(r) = recv {
            out.push(self.receiver(fname, &params[0], r));
        }
        for (i, p) in params.iter().enumerate().skip(skip) {
            let a = slots[i].expect("every parameter has an argument");
            out.push(self.argument(fname, p, a));
        }
        if out.iter().any(|t| t.ty.is_error()) {
            return None;
        }
        Some(out)
    }

    /// The value before the dot, as the first argument of a method.
    pub(super) fn receiver(&mut self, fname: &str, p: &ParamInfo, r: TExpr) -> TExpr {
        let _ = fname;
        match p.mode {
            ParamMode::Ref => {
                if !self.has_address(&r) {
                    return error_expr(r.span);
                }
                if !self.is_place(&r) {
                    self.diags.error(
                        "E0201",
                        r.span,
                        "this method changes the value, which must be a variable",
                    );
                    return error_expr(r.span);
                }
                if !self.writable(&r, false) {
                    return error_expr(r.span);
                }
                let span = r.span;
                texpr(TExprKind::Borrow(Box::new(r)), p.ty.clone(), span)
            }
            ParamMode::ConstRef => {
                let span = r.span;
                texpr(TExprKind::Borrow(Box::new(r)), p.ty.clone(), span)
            }
            ParamMode::Value => self.consume(r),
        }
    }

    /// One argument, for parameter `p`.
    pub(super) fn argument(&mut self, fname: &str, p: &ParamInfo, a: &Expr) -> TExpr {
        let amp = matches!(a.kind, ExprKind::Borrow(_));
        if p.takes_amp() {
            let ExprKind::Borrow(inner) = &a.kind else {
                let shown = self.sigs_source_name(a);
                self.diags.push(
                    Diagnostic::new(
                        "E0502",
                        a.span,
                        format!(
                            "`{fname}` changes this argument, so it must be passed as `&{shown}`"
                        ),
                    )
                    .label(format!("write `&{shown}`")),
                );
                self.expr(a, None);
                return error_expr(a.span);
            };
            let span = a.span;
            if let Ty::Slice(elem, View::Mut) = &p.ty {
                // `&buffer` for a `ref u8[]`: a slice of all of `buffer` that
                // can change it; `&a[i..j]` is already one.
                if let ExprKind::Slice(base, lo, hi) = &inner.kind {
                    return self.slice(base, lo, hi, true, span);
                }
                let t = self.expr(inner, None);
                if t.ty.is_error() {
                    return t;
                }
                if self.seq_elem(&t.ty).as_ref() == Some(&**elem) {
                    if !self.text_unchanged(&t) || !self.writable(&t, false) {
                        return error_expr(span);
                    }
                    let mut v = self.seq_view(t, true);
                    v.span = span;
                    return v;
                }
                return match &t.ty {
                    Ty::Array(e, _) if e == elem => {
                        if !self.writable(&t, false) {
                            return error_expr(span);
                        }
                        texpr(
                            TExprKind::SliceOf {
                                base: Box::new(t),
                                range: None,
                                mutable: true,
                                cut: false,
                            },
                            p.ty.clone(),
                            span,
                        )
                    }
                    Ty::Slice(e, View::Mut) if e == elem => {
                        self.changed_through(&t);
                        t
                    }
                    other => {
                        self.diags.error(
                            "E0205",
                            inner.span,
                            format!(
                                "expected an argument of type `{}`, found `{}`",
                                self.tyname(&p.ty),
                                self.tyname(other)
                            ),
                        );
                        error_expr(span)
                    }
                };
            }
            if let Ty::Dyn(i, _) = p.ty {
                let t = self.expr_raw(inner, None);
                return self.as_dyn(t, i, true, span);
            }
            let t = self.expr_raw(inner, None);
            if t.ty.is_error() {
                return t;
            }
            if t.ty != p.ty {
                self.diags.error(
                    "E0205",
                    inner.span,
                    format!(
                        "expected an argument of type `{}`, found `{}`",
                        self.tyname(&p.ty),
                        self.tyname(&t.ty)
                    ),
                );
                return error_expr(span);
            }
            if !self.has_address(&t) {
                return error_expr(span);
            }
            if !self.is_place(&t) {
                self.diags.error(
                    "E0201",
                    inner.span,
                    "`&` lends a variable, or a field or element of one",
                );
                return error_expr(span);
            }
            if !self.writable(&t, false) {
                return error_expr(span);
            }
            return texpr(TExprKind::Borrow(Box::new(t)), p.ty.clone(), span);
        }
        if amp {
            let ExprKind::Borrow(inner) = &a.kind else {
                unreachable!()
            };
            let shown = self.sigs_source_name(inner);
            self.diags.push(
                Diagnostic::new(
                    "E0502",
                    a.span,
                    format!("`{fname}` only reads this argument, so it takes no `&`"),
                )
                .label(format!("write `{shown}`")),
            );
            self.expr(inner, None);
            return error_expr(a.span);
        }
        if let Ty::Dyn(i, false) = p.ty {
            let t = self.expr_raw(a, None);
            return self.as_dyn(t, i, false, a.span);
        }
        let t = self.expr(a, Some(&p.ty));
        if t.ty.is_error() || p.ty.is_error() {
            return t;
        }
        if t.ty != p.ty {
            // A plain value for an optional parameter has a value (Chapter 10).
            let ok = match &p.ty {
                Ty::Opt(inner) if !matches!(t.ty, Ty::Opt(_)) => {
                    self.pointer_to_c(&t.ty, p) || t.ty == **inner || self.accepted(&t, inner)
                }
                want => self.accepted(&t, want),
            };
            if !ok {
                let mut d = Diagnostic::new(
                    "E0205",
                    a.span,
                    format!(
                        "expected an argument of type `{}`, found `{}`",
                        self.tyname(&p.ty),
                        self.tyname(&t.ty)
                    ),
                );
                d = self.say_the_type(d, &t, &p.ty);
                if let Some((_, note)) = self.arg_notes.iter().find(|(n, _)| *n == p.name) {
                    d = d.note(note.clone());
                }
                self.diags.push(d);
                return error_expr(a.span);
            }
        }
        let t = self.coerce(t, &p.ty, a.span);
        if p.mode == ParamMode::ConstRef {
            let span = t.span;
            return texpr(TExprKind::Borrow(Box::new(t)), p.ty.clone(), span);
        }
        self.consume(t)
    }

    /// Whether a value of another type is an argument for a parameter of type
    /// `want`; `coerce` then makes it one.
    fn accepted(&self, t: &TExpr, want: &Ty) -> bool {
        // A number for a type with a range: `coerce` checks the range.
        matches!(want, Ty::Ranged(_))
            || self.pointer_narrows(&t.ty, want)
            || matches!((&t.ty, want), (Ty::Int(x), Ty::Int(y)) if x.widens_to(*y))
            || matches!((&t.ty, want), (Ty::Array(a, _) | Ty::Slice(a, _), Ty::Slice(b, View::Const)) if a == b)
            || (*want == Ty::str() && (self.is_text(&t.ty) || self.is_bytes(&t.ty)))
            || matches!((self.seq_elem(&t.ty), want), (Some(a), Ty::Slice(b, View::Const)) if a == **b)
            || (matches!(t.kind, TExprKind::Str(_)) && self.is_text(want))
            || self.sigs.callable(want).is_some_and(|f| {
                let takes = matches!(want, Ty::Fn(_)) || self.sigs.kept(want).is_some();
                let kept = self.sigs.kept(want).and(self.sigs.kept(&t.ty)).is_some();
                let lent = matches!(t.ty, Ty::Fn(_));
                takes && !kept && !lent && self.sigs.callable(&t.ty) == Some(f)
            })
    }

    /// A value given for a `ref dyn I` (`mutable`) or `const ref dyn I`: a
    /// `dyn I` already, or a place of a type that is an `I`.
    pub(super) fn as_dyn(&mut self, t: TExpr, iface: usize, mutable: bool, span: Span) -> TExpr {
        let want = Ty::Dyn(iface, mutable);
        if t.ty.is_error() {
            return t;
        }
        if let Ty::Dyn(j, m) = t.ty {
            if j == iface && (m || !mutable) {
                return TExpr { ty: want, ..t };
            }
        }
        if t.ty == Ty::Dyn(iface, false) && mutable {
            let iname = self.sigs.iface_name(iface);
            self.diags.push(
                Diagnostic::new(
                    "E0505",
                    span,
                    format!("this `const ref dyn {iname}` only reads its value, and the call changes it"),
                )
                .label("lent for reading only"),
            );
            return error_expr(span);
        }
        if matches!(t.ty, Ty::Dyn(..)) || !self.sigs.implements(&t.ty, iface, &self.env) {
            let (tn, iname) = (self.tyname(&t.ty), self.sigs.iface_name(iface));
            self.diags.push(
                Diagnostic::new("E0702", span, format!("`{tn}` is not a `{iname}`"))
                    .label(format!("this is a `{tn}`"))
                    .note(format!("`{tn}` does not declare `{iname}`")),
            );
            return error_expr(span);
        }
        if mutable {
            if !self.is_place(&t) {
                self.diags.error(
                    "E0201",
                    t.span,
                    "`&` lends a variable, or a field or element of one",
                );
                return error_expr(span);
            }
            if !self.writable(&t, false) {
                return error_expr(span);
            }
        }
        // Every function of the interface goes in the table: the type's
        // own, or for `Show` on a value the language writes, the writing.
        let show = crate::ifaces::core_id(crate::ifaces::Core::Show);
        let missing = self
            .sigs
            .iface_fns(iface)
            .iter()
            .find(|f| {
                self.sigs.method_of(&t.ty, &f.name).is_none()
                    && !(iface == show && self.printable_plain(&t.ty))
            })
            .map(|f| f.name.clone());
        if let Some(fname) = missing {
            let (tn, iname) = (self.tyname(&t.ty), self.sigs.iface_name(iface));
            self.diags.push(
                Diagnostic::new("E0702", span, format!("`{tn}` is not a `dyn {iname}`"))
                    .label(format!("this is a `{tn}`"))
                    .note(format!(
                        "`{tn}` has no `{fname}` of its own to put in a table"
                    )),
            );
            return error_expr(span);
        }
        if !matches!(t.ty, Ty::Param(..)) && !self.dyn_uses.contains(&(t.ty.clone(), iface)) {
            self.dyn_uses.push((t.ty.clone(), iface));
            // The instances of the functions the interface gives.
            for f in self.sigs.table_fns(iface) {
                self.sigs.table_fn(&t.ty, iface, f);
            }
        }
        texpr(TExprKind::ToDyn(Box::new(t)), want, span)
    }

    /// `value.name(args)` on a `dyn I`: a call through the table.
    pub(super) fn dyn_call(
        &mut self,
        recv: TExpr,
        name: &str,
        nspan: Span,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let Ty::Dyn(iface, mutable) = recv.ty else {
            unreachable!("a call through a table has a `dyn` receiver")
        };
        let decl = &self.sigs.ifaces[iface];
        if decl.name == "Allocator"
            && decl
                .module
                .is_some_and(|m| self.sigs.modules[m].key == "std.mem")
            && !self.in_library()
        {
            self.heap_call("mem.Allocator", name, nspan);
            return error_expr(span);
        }
        let Some(k) = self
            .sigs
            .table_fns(iface)
            .iter()
            .position(|f| f.name == name)
        else {
            let iname = self.sigs.iface_name(iface);
            self.diags.push(
                Diagnostic::new(
                    "E0207",
                    nspan,
                    format!("`dyn {iname}` has no method `{name}`"),
                )
                .label(format!("`{iname}` does not require `{name}`")),
            );
            self.args_only(args);
            return error_expr(span);
        };
        crate::names::record(nspan, crate::names::Def::IfaceFn(iface, k));
        let f = self.sigs.table_fns(iface)[k].clone();
        if f.params[0].mode == ParamMode::Ref && !mutable {
            let iname = self.sigs.iface_name(iface);
            self.diags.push(
                Diagnostic::new(
                    "E0502",
                    nspan,
                    format!("`{name}` changes the value, and this `const ref dyn {iname}` only reads it"),
                )
                .label(format!("`{name}` takes `ref Self`")),
            );
            self.args_only(args);
            return error_expr(span);
        }
        if f.params[0].mode == ParamMode::Ref {
            self.changed_through(&recv);
        }
        // A `ref dyn` kept in a field changes its value only when the field
        // itself can be changed.
        if f.params[0].mode == ParamMode::Ref
            && matches!(recv.kind, TExprKind::Field(..) | TExprKind::Index { .. })
            && !self.writable(&recv, false)
        {
            self.args_only(args);
            return error_expr(span);
        }
        let rest = &f.params[1..];
        if args.len() != rest.len() {
            self.diags.error(
                "E0205",
                span,
                format!(
                    "`{name}` takes {} argument{}, found {}",
                    rest.len(),
                    if rest.len() == 1 { "" } else { "s" },
                    args.len()
                ),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let targs: Vec<TExpr> = rest
            .iter()
            .zip(args)
            .map(|(p, a)| self.argument(name, p, a))
            .collect();
        texpr(
            TExprKind::DynCall(iface, k, Box::new(recv), targs),
            f.ret.clone(),
            span,
        )
    }

    /// The text of an argument as written, for the help of `E0502`.
    pub(super) fn sigs_source_name(&self, e: &Expr) -> String {
        fn show(e: &Expr) -> Option<String> {
            Some(match &e.kind {
                ExprKind::Name(n) => n.clone(),
                ExprKind::Field(b, f, _) => format!("{}.{f}", show(b)?),
                ExprKind::Borrow(x) => show(x)?,
                _ => return None,
            })
        }
        show(e).unwrap_or_else(|| "...".into())
    }
}
