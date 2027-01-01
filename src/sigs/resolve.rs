//! A type as it is written, to the type it is.

use super::*;

/// Resolves the type of a result or a local, the two places where a
/// reference to one value may be written (Chapter 6): `ref T` is
/// `Ty::Ref`, and `ref? T` is `Ty::Opt(Ty::Ref)`.
pub fn resolve_held_type(
    sigs: &Sigs,
    module: usize,
    self_ty: Option<&Ty>,
    env: &Env,
    te: &TypeExpr,
    allow_void: bool,
    diags: &mut Diags,
) -> Ty {
    let TypeKind::Ref(inner, write, optional) = &te.kind else {
        return resolve_type(sigs, module, self_ty, env, te, allow_void, diags);
    };
    let t = resolve_type(sigs, module, self_ty, env, inner, false, diags);
    if t.is_error() {
        return Ty::Error;
    }
    if matches!(t, Ty::Dyn(..)) {
        diags.push(
            Diagnostic::new(
                "E0201",
                te.span,
                "a `dyn` is not held by a reference to one value",
            )
            .label("not a reference here"),
        );
        return Ty::Error;
    }
    let r = Ty::Ref(Box::new(t), *write);
    if *optional {
        Ty::Opt(Box::new(r))
    } else {
        r
    }
}

/// The type that a module gives another name.
fn aliased(sigs: &Sigs, module: usize, name: &str, diags: &mut Diags) -> Ty {
    match sigs.alias(module, name) {
        Some((m, te)) => resolve_reached(sigs, m, None, &Env::default(), te, false, diags),
        None => Ty::Error,
    }
}

/// Resolves a written type in the context of a module. `self_ty` is the
/// struct whose body the type is written in, which `Self` names. A type whose
/// fields the header of C does not have is `E0805`: no value of it is here.
pub fn resolve_type(
    sigs: &Sigs,
    module: usize,
    self_ty: Option<&Ty>,
    env: &Env,
    te: &TypeExpr,
    allow_void: bool,
    diags: &mut Diags,
) -> Ty {
    let t = resolve_reached(sigs, module, self_ty, env, te, allow_void, diags);
    let written = match &te.kind {
        // The type that a template received.
        TypeKind::Named(None, n) => env.get(n).is_none(),
        TypeKind::Named(..) => true,
        _ => false,
    };
    if !written || !sigs.is_blind(&t) {
        return t;
    }
    let name = sigs.type_name(&t);
    diags.push(
        Diagnostic::new(
            "E0805",
            te.span,
            format!("`{name}` exists only behind a pointer"),
        )
        .label("the header of C does not say what is in it")
        .help(format!("write `Ptr<{name}>`")),
    );
    Ty::Error
}

/// The same, for what a `Ptr` reaches.
fn resolve_reached(
    sigs: &Sigs,
    module: usize,
    self_ty: Option<&Ty>,
    env: &Env,
    te: &TypeExpr,
    allow_void: bool,
    diags: &mut Diags,
) -> Ty {
    match &te.kind {
        TypeKind::Named(None, name) if env.get(name).is_some() => match env.get(name) {
            Some((_, GenArg::Ty(t))) => t.clone(),
            _ => {
                diags.push(
                    Diagnostic::new("E0103", te.span, format!("`{name}` is a value, not a type"))
                        .label("a value parameter"),
                );
                Ty::Error
            }
        },
        TypeKind::Generic(m, name, args) => resolve_generic(
            sigs,
            module,
            self_ty,
            env,
            te,
            m.as_deref(),
            name,
            args,
            diags,
        ),
        TypeKind::Value(_) => {
            diags.push(
                Diagnostic::new("E0103", te.span, "a value where a type is expected")
                    .label("not a type"),
            );
            Ty::Error
        }
        TypeKind::Fn(f) => {
            let ret = resolve_type(sigs, module, self_ty, env, &f.ret, true, diags);
            let mut params = Vec::new();
            for (mode, te) in &f.params {
                let ty = match &te.kind {
                    TypeKind::Dyn(m, n, a) => {
                        let named = (m.as_deref(), n.as_str(), a.as_slice());
                        resolve_dyn(sigs, (module, self_ty, env), named, te.span, diags)
                    }
                    _ => resolve_type(sigs, module, self_ty, env, te, false, diags),
                };
                let written = ast::Param {
                    mode: *mode,
                    is_const: false,
                    ty: te.clone(),
                    name: "x".into(),
                    span: te.span,
                    mode_span: None,
                };
                let (ty, mode) = param_type(sigs, ty, &written, diags);
                params.push((mode, ty));
            }
            if ret.is_error() || params.iter().any(|(_, t)| t.is_error()) {
                return Ty::Error;
            }
            Ty::Fn(Box::new(FnTy { params, ret }))
        }
        TypeKind::Dyn(_, n, _) => {
            diags.push(
                Diagnostic::new(
                    "E0103",
                    te.span,
                    format!("`dyn {n}` is a type only for a parameter"),
                )
                .label("not a type here")
                .help(format!("take it as `ref dyn {n}` or `const ref dyn {n}`")),
            );
            Ty::Error
        }
        TypeKind::Ref(..) => {
            diags.push(
                Diagnostic::new(
                    "E0201",
                    te.span,
                    "a reference to one value is only a result, a local or a field of a struct",
                )
                .label("not a reference here")
                .help("hold a slice, or the value itself"),
            );
            Ty::Error
        }
        TypeKind::Slice(inner) => {
            let t = resolve_type(sigs, module, self_ty, env, inner, false, diags);
            if t.is_error() {
                return Ty::Error;
            }
            if let Some(d) = sigs.linear_kept(&t, "a slice", te.span) {
                diags.push(d);
                return Ty::Error;
            }
            Ty::Slice(Box::new(t), View::Mut)
        }
        TypeKind::Const(inner) => {
            let t = resolve_type(sigs, module, self_ty, env, inner, allow_void, diags);
            if let Ty::Slice(..) | Ty::Opt(_) | Ty::Res(..) | Ty::Fn(_) | Ty::Error = t {
                return t.read_only();
            }
            diags.push(
                Diagnostic::new(
                    "E0002",
                    te.span,
                    "`const` before a type that is not a slice",
                )
                .label("only a slice is read only by its type, as in `const u8[]`")
                .help("`Ptr<const T>` is a pointer that only reads"),
            );
            Ty::Error
        }
        TypeKind::Opt(inner) => {
            let t = resolve_type(sigs, module, self_ty, env, inner, false, diags);
            if matches!(t, Ty::Res(..)) {
                diags.push(
                    Diagnostic::new("E0201", te.span, "an error union cannot be optional")
                        .label("handle the error first, then make the value optional"),
                );
                return Ty::Error;
            }
            if matches!(t, Ty::Opt(_)) {
                diags.push(
                    Diagnostic::new("E0201", te.span, "an optional cannot be optional")
                        .label(format!("`{}?` is already optional", sigs.type_name(&t))),
                );
                return Ty::Error;
            }
            if t.is_error() {
                return Ty::Error;
            }
            if let Some(d) = sigs.linear_kept(&t, "an optional", te.span) {
                diags.push(d);
                return Ty::Error;
            }
            Ty::Opt(Box::new(t))
        }
        TypeKind::Res(ok, err) => {
            let t = resolve_type(sigs, module, self_ty, env, ok, allow_void, diags);
            let e = resolve_type(sigs, module, self_ty, env, err, false, diags);
            if t.is_error() || e.is_error() {
                return Ty::Error;
            }
            if !matches!(e, Ty::Enum(_)) {
                diags.push(
                    Diagnostic::new(
                        "E0201",
                        err.span,
                        format!(
                            "the error of a `T!E` is an enum, not `{}`",
                            sigs.type_name(&e)
                        ),
                    )
                    .label("not an enum"),
                );
                return Ty::Error;
            }
            if matches!(t, Ty::Opt(_) | Ty::Res(..)) {
                diags.push(
                    Diagnostic::new(
                        "E0201",
                        te.span,
                        format!("`{}` cannot be the value of a `T!E`", sigs.type_name(&t)),
                    )
                    .label("an optional or an error union inside an error union"),
                );
                return Ty::Error;
            }
            Ty::Res(Box::new(t), Box::new(e))
        }
        TypeKind::Named(None, name) if name == "Self" => match self_ty {
            Some(s) => s.clone(),
            None => {
                diags.push(
                    Diagnostic::new(
                        "E0103",
                        te.span,
                        "`Self` is only used inside a struct or an enum",
                    )
                    .label("not inside a struct or an enum"),
                );
                Ty::Error
            }
        },
        TypeKind::Void => {
            if allow_void {
                Ty::Void
            } else {
                diags.error("E0103", te.span, "`void` is only a function result");
                Ty::Error
            }
        }
        TypeKind::Array(inner, len) => {
            let t = resolve_type(sigs, module, self_ty, env, inner, false, diags);
            let n = match len {
                ast::ArrayLen::Lit(n) => *n,
                ast::ArrayLen::Expr(e) => match value_arg(sigs, module, env, e, diags) {
                    Some(Some(v)) if v >= 0 && v <= u32::MAX as i128 => v as u64,
                    Some(Some(_)) => {
                        diags.error(
                            "E0703",
                            e.span,
                            "this length is not a size an array can have",
                        );
                        return Ty::Error;
                    }
                    // `T[N]` is told apart from `T[M]`; any other unknown
                    // length waits for the instances.
                    Some(None) => match (&e.kind, env.template) {
                        (ExprKind::Name(n), Some(tp)) => {
                            match env.names.iter().position(|x| x == n) {
                                Some(i) => crate::types::param_len(tp, i),
                                None => crate::types::UNKNOWN_LEN,
                            }
                        }
                        _ => crate::types::UNKNOWN_LEN,
                    },
                    None => return Ty::Error,
                },
            };
            if n == 0 {
                // A pool of no places: told once, at its declaration.
                if !crate::pools::is_text(te.span, sigs.pool_file) {
                    diags.error("E0201", te.span, "an array needs at least one element");
                }
                return Ty::Error;
            }
            if t.is_error() {
                return Ty::Error;
            }
            if let Some(d) = sigs.linear_kept(&t, "an array", te.span) {
                diags.push(d);
                return Ty::Error;
            }
            if !crate::types::is_unknown_len(n) {
                if let Some(d) = sigs.too_long(&t, n, te.span) {
                    diags.push(d);
                    return Ty::Error;
                }
            }
            Ty::Array(Box::new(t), n)
        }
        TypeKind::Named(None, name) => {
            if let Some(t) = Ty::from_primitive(name) {
                return t;
            }
            match sigs.lookup_form(module, name, 0) {
                Some(ItemRef::Struct(s)) if sigs.structs[s.0].pool => {
                    pool_as_type(sigs, s, te.span, diags)
                }
                Some(ItemRef::Struct(s)) => Ty::Struct(s),
                Some(ItemRef::Enum(e)) => Ty::Enum(e),
                Some(ItemRef::Range(r)) => Ty::Ranged(r),
                _ if sigs.alias(module, name).is_some() => aliased(sigs, module, name, diags),
                _ => {
                    diags.push(
                        Diagnostic::new("E0103", te.span, format!("unknown type `{name}`"))
                            .label("not a type in this module"),
                    );
                    Ty::Error
                }
            }
        }
        TypeKind::Named(Some(m), name) => {
            // `Tasks.Id` and `Tasks.Error`, of a pool of the module or one
            // brought by its name.
            match sigs.lookup(module, &format!("{m}.{name}")) {
                Some(ItemRef::Struct(s)) => return pool_as_type(sigs, s, te.span, diags),
                Some(ItemRef::Enum(e)) => return Ty::Enum(e),
                _ => {}
            }
            let target = sigs.modules[module].imports.get(m).copied();
            if target == Some(Target::StdFs) && name == "File" {
                return Ty::File;
            }
            if target == Some(Target::StdFs) && name == "Error" {
                return Ty::Enum(FS_ERROR);
            }
            if target == Some(Target::StdIo) && name == "Writer" {
                return Ty::Struct(WRITER);
            }
            let Some(Target::Module(other)) = target else {
                diags.push(Diagnostic::new(
                    "E0103",
                    te.span,
                    format!("unknown type `{m}.{name}`"),
                ));
                return Ty::Error;
            };
            match sigs.lookup_form(other, name, 0) {
                Some(ItemRef::Struct(s)) => {
                    if !sigs.structs[s.0].is_pub {
                        diags.push(
                            Diagnostic::new(
                                "E0302",
                                te.span,
                                format!("struct `{name}` is private to module `{m}`"),
                            )
                            .help(format!("mark it `pub` in `{m}` to use it here")),
                        );
                    }
                    pool_as_type(sigs, s, te.span, diags)
                }
                Some(ItemRef::Enum(e)) => {
                    if !sigs.enums[e.0].is_pub {
                        diags.push(
                            Diagnostic::new(
                                "E0302",
                                te.span,
                                format!("enum `{name}` is private to module `{m}`"),
                            )
                            .help(format!("mark it `pub` in `{m}` to use it here")),
                        );
                    }
                    Ty::Enum(e)
                }
                Some(ItemRef::Range(r)) => {
                    if !sigs.ranges[r.0].is_pub {
                        diags.push(
                            Diagnostic::new(
                                "E0302",
                                te.span,
                                format!("type `{name}` is private to module `{m}`"),
                            )
                            .help(format!("mark it `pub` in `{m}` to use it here")),
                        );
                    }
                    Ty::Ranged(r)
                }
                _ if sigs.alias(other, name).is_some() => aliased(sigs, other, name, diags),
                _ => {
                    diags.push(sigs.refusal(other, name, te.span).unwrap_or_else(|| {
                        Diagnostic::new("E0103", te.span, format!("unknown type `{m}.{name}`"))
                    }));
                    Ty::Error
                }
            }
        }
    }
}

/// The interface a name in module `module` stands for: one of the module,
/// one imported (`mem.Allocator`), or one of the library.
/// `dyn I` for a parameter. The interface must have functions, each taking
/// `Self` first and by reference and nowhere else: a table holds one function
/// per name, and a call through it knows only one value of the type.
pub(super) fn resolve_dyn(
    sigs: &Sigs,
    (module, owner, env): (usize, Option<&Ty>, &Env),
    (alias, name, args): (Option<&str>, &str, &[TypeExpr]),
    span: Span,
    diags: &mut Diags,
) -> Ty {
    let full = match alias {
        Some(m) => format!("{m}.{name}"),
        None => name.to_string(),
    };
    let named = Named {
        name: &full,
        args,
        span,
    };
    let Some(i) = named_iface(sigs, module, owner, env, &named, diags) else {
        return Ty::Error;
    };
    // Those of the declaration, whose functions say the same.
    let fns = &sigs.ifaces[sigs.iface_parts(i).0].fns;
    let bad = fns.iter().find(|f| !given::in_table(f));
    if fns.is_empty() || bad.is_some() {
        let why = match bad {
            Some(f) => format!("`{}` does not take one `Self` first, by reference", f.name),
            None => format!("`{name}` has no functions to put in a table"),
        };
        diags.push(
            Diagnostic::new("E0103", span, format!("`dyn {name}` is not a type"))
                .label(why)
                .help(format!(
                    "take a `T` bound by `{name}` instead: `<T: {name}>`"
                )),
        );
        return Ty::Error;
    }
    Ty::Dyn(i, true)
}

/// Whether `Self` of an interface appears in the type.
pub(super) fn mentions_self(ty: &Ty) -> bool {
    match ty {
        Ty::Param(t, _) => *t == crate::ifaces::SELF_T,
        Ty::Array(t, _) | Ty::Slice(t, _) | Ty::Opt(t) | Ty::Ref(t, _) => mentions_self(t),
        Ty::Res(t, e) => mentions_self(t) || mentions_self(e),
        Ty::Fn(f) => mentions_self(&f.ret) || f.params.iter().any(|(_, t)| mentions_self(t)),
        _ => false,
    }
}

pub fn resolve_iface(
    sigs: &Sigs,
    module: usize,
    name: &str,
    span: Span,
    diags: &mut Diags,
) -> Option<usize> {
    let found = match name.split_once('.') {
        Some((alias, n)) => match sigs.modules[module].imports.get(alias) {
            Some(Target::Module(other)) => match sigs.modules[*other].items.get(n) {
                Some(ItemRef::Iface(i)) => {
                    if !sigs.ifaces[*i].is_pub {
                        diags.error(
                            "E0302",
                            span,
                            format!("interface `{n}` is private to its module"),
                        );
                    }
                    Some(*i)
                }
                _ => None,
            },
            _ => None,
        },
        None => match sigs.lookup(module, name) {
            Some(ItemRef::Iface(i)) => Some(i),
            Some(_) => {
                diags.error("E0103", span, format!("`{name}` is not an interface"));
                return None;
            }
            None => crate::ifaces::CORE
                .iter()
                .position(|(_, n)| *n == name)
                .or_else(|| sigs.iterator().filter(|_| name == "Iterator")),
        },
    };
    if found.is_none() {
        diags.push(
            Diagnostic::new("E0103", span, format!("unknown interface `{name}`"))
                .label("not an interface of this module or of the library"),
        );
    }
    found
}

/// The value of the constant `c`, named `n`, where a value known at compile
/// time is expected.
pub(super) fn const_value(
    sigs: &Sigs,
    c: usize,
    n: &str,
    span: Span,
    diags: &mut Diags,
) -> Option<Option<i128>> {
    match &sigs.consts[c].value {
        ConstVal::Int(v) => Some(Some(*v)),
        ConstVal::Bool(b) => Some(Some(*b as i128)),
        // Its own error was reported at the constant.
        ConstVal::Error => None,
        _ => {
            diags.error("E0205", span, format!("`{n}` is not a number"));
            None
        }
    }
}

/// `CAP` or `lim.CAP` written where a type could be, read as a value.
pub fn named_value(module: Option<&str>, name: &str, span: Span) -> ast::Expr {
    let name_expr = |n: &str| ast::Expr {
        kind: ExprKind::Name(n.to_string()),
        span,
        paren: false,
    };
    match module {
        None => name_expr(name),
        Some(m) => ast::Expr {
            kind: ExprKind::Field(Box::new(name_expr(m)), name.to_string(), span),
            span,
            paren: false,
        },
    }
}

/// The value of an argument or a length written in a type: `4`, `N`, `N * 2`
/// or a constant. `Some(None)` when it depends on a value parameter not known
/// yet; `None` after an error.
pub fn value_arg(
    sigs: &Sigs,
    module: usize,
    env: &Env,
    e: &ast::Expr,
    diags: &mut Diags,
) -> Option<Option<i128>> {
    match sigs.option(module, e) {
        Some(Ok(value)) => return value_arg(sigs, module, env, &value, diags),
        Some(Err(d)) => {
            diags.push(*d);
            return None;
        }
        None => {}
    }
    match &e.kind {
        ExprKind::Int(v) => Some(Some(*v as i128)),
        ExprKind::Bool(b) => Some(Some(*b as i128)),
        ExprKind::Name(n) => {
            if let Some((_, a)) = env.get(n) {
                return match a {
                    GenArg::Val(v) => Some(*v),
                    GenArg::Ty(_) => {
                        diags.error(
                            "E0205",
                            e.span,
                            format!("`{n}` is a type, and a value is expected here"),
                        );
                        None
                    }
                };
            }
            if let Some(ItemRef::Const(c)) = sigs.lookup(module, n) {
                return const_value(sigs, c, n, e.span, diags);
            }
            diags.push(
                Diagnostic::new("E0101", e.span, format!("unknown name `{n}`"))
                    .label("not a value known at compile time"),
            );
            None
        }
        // `lim.CAP`: a constant of another module.
        ExprKind::Field(base, n, _) if matches!(&base.kind, ExprKind::Name(_)) => {
            let ExprKind::Name(m) = &base.kind else {
                unreachable!()
            };
            let Some(Target::Module(other)) = sigs.modules[module].imports.get(m).copied() else {
                // The bits of a value in a `Packed`, for the library alone.
                if let (Some((_, GenArg::Ty(t))), "bits") = (env.get(m), &**n) {
                    if is_std(&sigs.modules[module].key) {
                        return Some(sigs.packed_bits(t).map(|(bits, _)| i128::from(bits)));
                    }
                }
                let size = matches!(&**n, "size" | "align");
                let ty = env.get(m).is_some() || Ty::from_primitive(m).is_some();
                if size && ty || !ty && sigs.lookup(module, m).is_some() {
                    return called(sigs, module, env, e, diags);
                }
                diags.push(
                    Diagnostic::new("E0201", e.span, "this is not a value known at compile time")
                        .label("a number, a value parameter or a constant"),
                );
                return None;
            };
            let Some(ItemRef::Const(c)) = sigs.lookup(other, n) else {
                diags.push(
                    Diagnostic::new("E0201", e.span, "this is not a value known at compile time")
                        .label("a number, a value parameter or a constant"),
                );
                return None;
            };
            if !sigs.consts[c].is_pub {
                diags.error(
                    "E0302",
                    e.span,
                    format!("constant `{n}` is private to module `{m}`"),
                );
                return None;
            }
            const_value(sigs, c, n, e.span, diags)
        }
        ExprKind::Unary(UnOp::Neg, x) => Some(value_arg(sigs, module, env, x, diags)?.map(|v| -v)),
        ExprKind::Unary(UnOp::Not, x) => {
            Some(value_arg(sigs, module, env, x, diags)?.map(|v| (v == 0) as i128))
        }
        ExprKind::Binary(op, a, b, _) => {
            let a = value_arg(sigs, module, env, a, diags)?;
            let b = value_arg(sigs, module, env, b, diags)?;
            let (Some(a), Some(b)) = (a, b) else {
                return Some(None);
            };
            let v = match op {
                BinOp::Add => a.checked_add(b),
                BinOp::Sub => a.checked_sub(b),
                BinOp::Mul => a.checked_mul(b),
                BinOp::Div if b != 0 => Some(a / b),
                BinOp::Rem if b != 0 => Some(a % b),
                BinOp::Eq => Some((a == b) as i128),
                BinOp::Ne => Some((a != b) as i128),
                BinOp::Lt => Some((a < b) as i128),
                BinOp::Le => Some((a <= b) as i128),
                BinOp::Gt => Some((a > b) as i128),
                BinOp::Ge => Some((a >= b) as i128),
                BinOp::And => Some((a != 0 && b != 0) as i128),
                BinOp::Or => Some((a != 0 || b != 0) as i128),
                _ => None,
            };
            match v {
                Some(v) => Some(Some(v)),
                None => {
                    diags.error(
                        "E0703",
                        e.span,
                        "this value cannot be computed for these arguments",
                    );
                    None
                }
            }
        }
        _ => called(sigs, module, env, e, diags),
    }
}

/// A value that a function gives, or something in a constant: a question for
/// the check of the bodies. `None` also while it has no answer, as the round
/// that asks it is not the last.
fn called(
    sigs: &Sigs,
    module: usize,
    env: &Env,
    e: &ast::Expr,
    diags: &mut Diags,
) -> Option<Option<i128>> {
    let unknown = |a: &GenArg| match a {
        GenArg::Val(v) => v.is_none(),
        GenArg::Ty(t) => depends(sigs, t),
    };
    if env.args.iter().any(unknown) {
        return Some(None);
    }
    let answer = sigs.ask(Ask {
        key: (e.span, env.args.clone()),
        module,
        env: env.clone(),
        e: e.clone(),
        ty: None,
        of: None,
    });
    match answer? {
        Ok(ConstVal::Int(v)) => Some(Some(v)),
        Ok(ConstVal::Bool(b)) => Some(Some(i128::from(b))),
        Ok(_) => {
            diags.push(
                Diagnostic::new("E0205", e.span, "this value is not a number")
                    .label("a number or a `bool` is expected here"),
            );
            None
        }
        Err(d) => {
            diags.push(*d);
            None
        }
    }
}

/// `Queue<u8, 4>`: the instance of a template for the arguments written. The
/// conditions of its `where` are checked here, at the use (E0703).
#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_generic(
    sigs: &Sigs,
    module: usize,
    self_ty: Option<&Ty>,
    env: &Env,
    te: &TypeExpr,
    m: Option<&str>,
    name: &str,
    args: &[TypeExpr],
    diags: &mut Diags,
) -> Ty {
    let item = match m {
        None => sigs.lookup_form(module, name, args.len()),
        Some(m) => match sigs.modules[module].imports.get(m) {
            Some(Target::Module(other)) => sigs.lookup_form(*other, name, args.len()),
            _ => None,
        },
    };
    let Some(ItemRef::Template(t)) = item else {
        diags.push(
            Diagnostic::new("E0103", te.span, format!("unknown template `{name}`"))
                .label("not a generic struct"),
        );
        return Ty::Error;
    };
    if m.is_some() && sigs.templates[t].kind == TemplKind::Struct && !sigs.templates[t].is_pub {
        diags.push(
            Diagnostic::new(
                "E0302",
                te.span,
                format!("struct `{name}` is private to its module"),
            )
            .help("mark it `pub` to use it here"),
        );
    }
    resolve_instance(sigs, (module, self_ty, env), t, (args, te.span), diags)
}

/// The type that the template `t` makes of the arguments written at `at`.
pub fn resolve_instance(
    sigs: &Sigs,
    (module, self_ty, env): (usize, Option<&Ty>, &Env),
    t: usize,
    (args, at): (&[TypeExpr], Span),
    diags: &mut Diags,
) -> Ty {
    // `Ptr<const T>` is a type of its own, and `Ptr<void>` one that nobody
    // reads (Chapter 30).
    let mut t = t;
    let mut own: Vec<TypeExpr> = Vec::new();
    if let (Some(_), [a]) = (sigs.pointer_template(t), args) {
        let mut a = a.clone();
        if let TypeKind::Const(inner) = a.kind {
            t = sigs.pointer_to(false).unwrap_or(t);
            a = *inner;
        }
        if matches!(a.kind, TypeKind::Void) {
            let m = sigs.templates[t].module;
            let Some(ItemRef::Struct(s)) = sigs.lookup(m, "Void") else {
                return Ty::Error;
            };
            let known = sigs.instance(t, &[GenArg::Ty(Ty::Struct(s))], at);
            return known
                .and_then(|i| sigs.instances[i].sid)
                .map_or(Ty::Error, Ty::Struct);
        }
        own.push(a);
    }
    let args = if own.is_empty() { args } else { &own };
    let tinfo = &sigs.templates[t];
    let name = plain_name(&tinfo.name);
    if tinfo.kind != TemplKind::Struct {
        diags.error("E0103", at, format!("`{name}` is a function, not a type"));
        return Ty::Error;
    }
    if args.len() != tinfo.params.len() {
        diags.push(
            Diagnostic::new(
                "E0205",
                at,
                format!(
                    "`{name}` takes {} argument(s), and {} are written",
                    tinfo.params.len(),
                    args.len()
                ),
            )
            .label(format!(
                "`{name}<{}>`",
                tinfo
                    .params
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        );
        return Ty::Error;
    }
    let mut out = Vec::new();
    for (p, a) in tinfo.params.iter().zip(args) {
        match &p.val_ty {
            Some(vt) => {
                let v = match &a.kind {
                    TypeKind::Value(e) => value_arg(sigs, module, env, e, diags),
                    TypeKind::Named(None, n) if n == "auto" => {
                        diags.push(
                            Diagnostic::new(
                                "E0216",
                                a.span,
                                format!("`auto` in place of `{}` here", p.name),
                            )
                            .label("only a local variable with its initial value counts it")
                            .help("write the number"),
                        );
                        None
                    }
                    TypeKind::Named(m, n) => value_arg(
                        sigs,
                        module,
                        env,
                        &named_value(m.as_deref(), n, a.span),
                        diags,
                    ),
                    _ => {
                        diags.push(
                            Diagnostic::new(
                                "E0205",
                                a.span,
                                format!("`{}` is a value, and this is a type", p.name),
                            )
                            .label("a value is expected here"),
                        );
                        None
                    }
                };
                let Some(v) = v else { return Ty::Error };
                if let (Some(x), Ty::Int(it)) = (v, vt) {
                    if !it.fits(x) {
                        diags.error("E0703", a.span, format!("{x} does not fit `{}`", it.name()));
                        return Ty::Error;
                    }
                }
                out.push(GenArg::Val(v));
            }
            None => {
                if let TypeKind::Value(_) = a.kind {
                    diags.push(
                        Diagnostic::new(
                            "E0205",
                            a.span,
                            format!("`{}` is a type, and this is a value", p.name),
                        )
                        .label("a type is expected here"),
                    );
                    return Ty::Error;
                }
                let reached = sigs.pointer_template(t).is_some();
                let resolve = if reached {
                    resolve_reached
                } else {
                    resolve_type
                };
                let ty = resolve(sigs, module, self_ty, env, a, false, diags);
                if ty.is_error() {
                    return Ty::Error;
                }
                out.push(GenArg::Ty(ty));
            }
        }
    }
    if !conds_hold(sigs, t, &out, at, diags) {
        return Ty::Error;
    }
    if let (true, Some(GenArg::Ty(ty))) = (tinfo.kept, out.first()) {
        if !matches!(ty, Ty::Fn(_) | Ty::Param(..)) {
            let tn = sigs.type_name(ty);
            diags.push(
                Diagnostic::new(
                    "E0702",
                    args[0].span,
                    format!("`{tn}` is not the type of a function"),
                )
                .label("a function is expected here, as in `u32 fn(u32)`"),
            );
            return Ty::Error;
        }
    }
    // Each type must be what its parameter is bound by (E0702).
    for (i, a) in out.iter().enumerate() {
        let GenArg::Ty(ty) = a else { continue };
        let at = args.get(i).map_or(at, |x| x.span);
        if let Some(d) = sigs
            .linear_arg(ty, at)
            .or_else(|| sigs.atomic_arg(t, ty, at))
            .or_else(|| sigs.register_arg(t, ty, at))
            .or_else(|| sigs.pointer_arg(t, ty, at))
            .or_else(|| sigs.lane_arg(t, ty, at))
            .or_else(|| sigs.quant_arg(t, ty, at))
        {
            diags.push(d);
            return Ty::Error;
        }
        for &need in &sigs.templates[t].params[i].bounds {
            let known: Vec<Option<GenArg>> = out.iter().cloned().map(Some).collect();
            let Some(need) = sigs.subst_iface(need, t, &known) else {
                return Ty::Error;
            };
            if !sigs.implements(ty, need, env) {
                let at = args.get(i).map_or(at, |x| x.span);
                let (tn, iname) = (sigs.type_name(ty), sigs.iface_name(need));
                diags.push(
                    Diagnostic::new("E0702", at, format!("`{tn}` is not a `{iname}`"))
                        .label(format!("this is a `{tn}`"))
                        .note(format!(
                            "`{}` requires `{iname}`",
                            sigs.templates[t].params[i].name
                        )),
                );
                return Ty::Error;
            }
        }
    }
    for (i, a) in out.iter().enumerate() {
        let GenArg::Ty(ty) = a else { continue };
        let Some(f) = &sigs.templates[t].params[i].func else {
            continue;
        };
        let found: Vec<Option<GenArg>> = out.iter().cloned().map(Some).collect();
        let Some(want) = sigs.subst(&Ty::Fn(Box::new(f.clone())), t, &found, at) else {
            return Ty::Error;
        };
        let fits = matches!(&want, Ty::Fn(w) if sigs.callable(ty) == Some(w));
        if !fits {
            let at = args.get(i).map_or(at, |x| x.span);
            let (tn, wn) = (sigs.type_name(ty), sigs.type_name(&want));
            diags.push(
                Diagnostic::new("E0702", at, format!("`{tn}` is not a `{wn}`"))
                    .label(format!("this is a `{tn}`"))
                    .note(format!(
                        "`{}` requires `{wn}`",
                        sigs.templates[t].params[i].name
                    )),
            );
            return Ty::Error;
        }
    }
    match sigs.instance(t, &out, at) {
        Some(i) => match sigs.instances[i].sid {
            Some(sid) => Ty::Struct(sid),
            None => Ty::Error,
        },
        None => Ty::Error,
    }
}

/// The `where` conditions of a struct template for these arguments. A
/// condition that does not hold is E0703 at the use.
pub fn conds_hold(sigs: &Sigs, t: usize, args: &[GenArg], at: Span, diags: &mut Diags) -> bool {
    let tinfo = &sigs.templates[t];
    let env = template_env(tinfo, t, args);
    for c in &tinfo.conds {
        let mut scratch = Diags::default();
        if let Some(Some(0)) = value_arg(sigs, tinfo.module, &env, c, &mut scratch) {
            let shown = format!("{}<{}>", plain_name(&tinfo.name), args_text(sigs, args));
            let text = c_text(c);
            diags.push(
                Diagnostic::new("E0703", at, format!("`{shown}` does not meet `{text}`"))
                    .label(format!("`{shown}`")),
            );
            return false;
        }
    }
    true
}

/// A condition as it was written, for a message.
pub(super) fn c_text(e: &ast::Expr) -> String {
    match &e.kind {
        ExprKind::Int(v) => v.to_string(),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Name(n) => n.clone(),
        ExprKind::Unary(UnOp::Neg, x) => format!("-{}", c_text(x)),
        ExprKind::Unary(UnOp::Not, x) => format!("!{}", c_text(x)),
        ExprKind::Binary(op, a, b, _) => format!("{} {} {}", c_text(a), op.symbol(), c_text(b)),
        _ => "...".into(),
    }
}
