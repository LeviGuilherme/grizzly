//! The checks of the declarations: tests, interfaces, `extend`, `ref struct` and recursion.

use super::*;

/// `@inline` is the library's: on a method of a program it is not an
/// attribute, as on a function (`E0217`).
pub(super) fn only_the_library_marks(prog: &Program, diags: &mut Diags) {
    for m in &prog.modules {
        if crate::modules::is_std(&m.key) {
            continue;
        }
        for item in &m.ast.items {
            let fns = match item {
                ast::Item::Struct(s) => &s.fns,
                ast::Item::Extend(e) => &e.fns,
                _ => continue,
            };
            for a in fns.iter().flat_map(|f| &f.attrs) {
                if a.name == "inline" || a.name == "after" {
                    diags.push(
                        Diagnostic::new(
                            "E0217",
                            a.span,
                            format!("`@{}` is not an attribute", a.name),
                        )
                        .label("unknown attribute")
                        .help("the attributes are listed in Appendix D"),
                    );
                }
            }
        }
    }
}

/// `@no_traps` is written once and alone (`E0217`).
pub(super) fn no_traps_attr(attrs: &[ast::Attr], diags: &mut Diags) {
    let all = attrs.iter().filter(|a| a.name == "no_traps");
    for (i, a) in all.enumerate() {
        let (what, label) = match (i, a.has_args) {
            (0, false) => continue,
            (0, true) => ("takes no arguments", "write `@no_traps` alone"),
            _ => ("is written twice", "a second `@no_traps`"),
        };
        let msg = format!("`@no_traps` {what}");
        diags.push(Diagnostic::new("E0217", a.span, msg).label(label));
    }
}

/// The attributes of a function (Chapter 20, Appendix D): `@test`, with no
/// parameters and `void` or `void!E`, and `@trap(kind)` with it. Every other
/// attribute, and every misuse, is E0217.
pub(super) fn test_info(
    f: &ast::FnDecl,
    params: &[ParamInfo],
    ret: &Ty,
    std: bool,
    diags: &mut Diags,
) -> Option<TestInfo> {
    let mut test = None;
    let mut trap: Option<&ast::Attr> = None;
    no_traps_attr(&f.attrs, diags);
    for a in &f.attrs {
        match a.name.as_str() {
            "no_traps" => {}
            // The mark of the library for a function placed in its caller.
            "inline" if std && !a.has_args => {}
            // What the library says holds when the function returns: it is
            // typed and judged with the body (`check`).
            "after" if std && a.cond.is_some() => {}
            "test" if a.has_args => {
                diags.push(
                    Diagnostic::new("E0217", a.span, "`@test` takes no arguments")
                        .label("write `@test` alone"),
                );
            }
            "test" if test.is_some() => {
                diags.push(
                    Diagnostic::new("E0217", a.span, "`@test` is written twice")
                        .label("a second `@test`"),
                );
            }
            "test" => test = Some(a),
            "trap" if trap.is_some() => {
                diags.push(
                    Diagnostic::new("E0217", a.span, "`@trap` is written twice")
                        .label("a second `@trap`"),
                );
            }
            "trap" => {
                if test.is_some() {
                    diags.push(
                        Diagnostic::new("E0217", a.span, "`@trap` goes before `@test`")
                            .label("move it above `@test`"),
                    );
                }
                match &a.arg {
                    Some((kind, _)) if TRAP_KINDS.contains(&kind.as_str()) => {}
                    Some((kind, span)) => diags.push(
                        Diagnostic::new(
                            "E0217",
                            *span,
                            format!("`{kind}` is not a trap a test can expect"),
                        )
                        .label("not a trap of this stage")
                        .help(format!(
                            "one of {}",
                            TRAP_KINDS.map(|k| format!("`{k}`")).join(", ")
                        )),
                    ),
                    None => diags.push(
                        Diagnostic::new(
                            "E0217",
                            a.span,
                            "`@trap` needs the kind of trap, as in `@trap(bounds)`",
                        )
                        .label("which trap the test expects"),
                    ),
                }
                trap = Some(a);
            }
            "pure" | "changes" => {
                diags.push(
                    Diagnostic::new(
                        "E0217",
                        a.span,
                        format!("`@{}` is not allowed here", a.name),
                    )
                    .label("what a function changes is found by the compiler")
                    .help("it goes on a field that keeps a function, or in an interface"),
                );
            }
            // Held to its rules with the types (`exports`).
            "export" => {}
            "at" | "packed" | "align" | "as" | "bits" | "deprecated" | "bench" => {
                diags.push(
                    Diagnostic::new(
                        "E0217",
                        a.span,
                        format!("`@{}` is not available yet", a.name),
                    )
                    .label("this stage accepts only `@test` and `@trap`"),
                );
            }
            "named" | "skip" => {
                diags.push(
                    Diagnostic::new(
                        "E0217",
                        a.span,
                        format!("`@{}` is not allowed here", a.name),
                    )
                    .label("it goes before a field of a struct"),
                );
            }
            other => {
                diags.push(
                    Diagnostic::new("E0217", a.span, format!("`@{other}` is not an attribute"))
                        .label("unknown attribute")
                        .help("the attributes are listed in Appendix D"),
                );
            }
        }
    }
    let Some(t) = test else {
        if let Some(a) = trap {
            diags.push(
                Diagnostic::new("E0217", a.span, "`@trap` is only allowed on a test")
                    .label("add `@test` to make this function a test"),
            );
        }
        return None;
    };
    if let Some(a) = f.attrs.iter().find(|a| a.name == "no_traps") {
        diags.push(
            Diagnostic::new("E0217", a.span, "`@no_traps` is not allowed on a test")
                .label("a test that fails ends with a trap"),
        );
    }
    let void = match ret {
        Ty::Void => true,
        Ty::Res(v, _) => **v == Ty::Void,
        _ => false,
    };
    if f.name == "main" {
        diags.push(
            Diagnostic::new("E0217", t.span, "`main` cannot be a test")
                .label("the program starts at `main`; give the test another name"),
        );
        return None;
    }
    // The only parameter a test takes is the bytes of its input.
    let bytes = matches!(params, [p] if p.ty == Ty::bytes() && p.mode == ParamMode::Value);
    if !(params.is_empty() || bytes) || !void {
        diags.push(
            Diagnostic::new("E0217", t.span, format!("`{}` cannot be a test", f.name))
                .label("a test takes no parameters, or only `const u8[] data`, and returns `void` or `void!E`"),
        );
        return None;
    }
    if let (true, Some(a)) = (bytes, trap) {
        diags.push(
            Diagnostic::new(
                "E0217",
                a.span,
                "a test that receives bytes cannot expect a trap",
            )
            .label("it asserts that no input stops it with a trap")
            .help("remove `@trap`, or the parameter"),
        );
        return None;
    }
    Some(TestInfo {
        trap: trap.and_then(|a| a.arg.as_ref()).map(|(k, _)| k.clone()),
        bytes,
    })
}

/// A struct or an enum cannot contain itself by value.
/// E0704 and E0705: a struct has every function the interfaces it declares
/// require, with their signatures, and no two of them require the same name
/// (Chapter 18). A template is checked through its abstract instance.
pub(super) fn check_decl_ifaces(sigs: &Sigs, diags: &mut Diags) {
    use crate::ifaces::{subst_self, Core};
    for (si, info) in sigs.structs.all() {
        if info.inst.is_some_and(|i| !sigs.instances[i].is_abstract) {
            continue;
        }
        let me = Ty::Struct(StructId(si));
        let held = info.fields.iter().filter(|f| sigs.is_linear(&f.ty));
        for f in held.filter(|_| !info.linear && info.closure.is_none()) {
            let ty = sigs.type_name(&f.ty);
            diags.push(
                Diagnostic::new(
                    "E0510",
                    f.span,
                    format!(
                        "`{}` holds a `{ty}` and does not declare `Linear`",
                        info.name
                    ),
                )
                .label("could be left behind with the struct")
                .help(format!("declare `struct {} : Linear`", info.name)),
            );
        }
        let env = info
            .inst
            .map(|i| {
                let t = sigs.instances[i].template;
                template_env(&sigs.templates[t], t, &sigs.instances[i].args)
            })
            .unwrap_or_default();
        'each: for (k, d) in info.ifaces.iter().enumerate() {
            let iface = &sigs.ifaces[d.iface];
            // `Eq` and `Hash` are derived from the fields when the struct
            // writes no function for them.
            let derived = matches!(iface.core, Some(Core::Eq | Core::Hash))
                && iface.fns.iter().all(|f| !info.fns.contains_key(&f.name));
            let (iname, required) = (sigs.iface_name(d.iface), sigs.iface_fns(d.iface));
            if matches!(iface.core, Some(Core::Drop | Core::Linear)) {
                let why = if !d.cond.is_empty() {
                    Some("for every value of the type, with no condition")
                } else if iface.core == Some(Core::Linear) && info.drops {
                    Some("alone: `Drop` says what happens when a value is forgotten, and `Linear` that it cannot be")
                } else {
                    None
                };
                if let Some(why) = why {
                    diags.push(
                        Diagnostic::new(
                            "E0704",
                            d.span,
                            format!("`{}` cannot declare `{iname}` here", info.name),
                        )
                        .label(format!("`{iname}` is declared {why}")),
                    );
                    continue;
                }
            }
            for (j, other) in info.ifaces.iter().enumerate().take(k) {
                let _ = j;
                let shared = sigs
                    .iface_fns(other.iface)
                    .iter()
                    .find(|f| required.iter().any(|g| g.name == f.name));
                if sigs.iface_parts(other.iface).0 == sigs.iface_parts(d.iface).0 {
                    diags.push(already_is(sigs, &me, other.iface, d.span));
                    continue 'each;
                }
                if let Some(f) = shared {
                    diags.push(
                        Diagnostic::new(
                            "E0705",
                            d.span,
                            format!(
                                "`{}` and `{}` both require a function named `{}`",
                                sigs.iface_name(other.iface),
                                iname,
                                f.name
                            ),
                        )
                        .label(format!("the second interface with `{}`", f.name))
                        .help(format!(
                            "declare one of them on a struct that holds a `{}`",
                            info.name
                        )),
                    );
                }
            }
            if derived {
                if !sigs.implements(&me, d.iface, &env) {
                    diags.push(
                        Diagnostic::new(
                            "E0704",
                            d.span,
                            format!(
                                "`{}` declares `{}`, and not all its fields are",
                                info.name, iname
                            ),
                        )
                        .label(format!("a field is not `{iname}`")),
                    );
                }
                continue;
            }
            for req in required {
                let shown = |sigs: &Sigs| {
                    let ps: Vec<String> = req
                        .params
                        .iter()
                        .map(|p| {
                            let t = match &p.ty {
                                Ty::Param(crate::ifaces::SELF_T, _) => "Self".to_string(),
                                t => sigs.type_name(t),
                            };
                            match p.mode {
                                ParamMode::Ref => format!("ref {t}"),
                                ParamMode::ConstRef => format!("const ref {t}"),
                                ParamMode::Value => t,
                            }
                        })
                        .collect();
                    format!("{}({})", req.name, ps.join(", "))
                };
                let Some(&f) = info.fns.get(&req.name) else {
                    diags.push(
                        Diagnostic::new(
                            "E0704",
                            d.span,
                            format!(
                                "`{}` declares `{}`, and `{}` is missing from the struct",
                                info.name,
                                iname,
                                shown(sigs)
                            ),
                        )
                        .label(format!("`{iname}` requires `{}`", req.name)),
                    );
                    continue;
                };
                let have = &sigs.fns[f];
                let same =
                    have.params.len() == req.params.len()
                        && have.params.iter().zip(&req.params).all(|(h, r)| {
                            h.mode == r.mode && h.ty == subst_self(&r.ty, d.iface, &me)
                        })
                        && have.ret == subst_self(&req.ret, d.iface, &me);
                if !same {
                    diags.push(
                        Diagnostic::new(
                            "E0704",
                            d.span,
                            format!(
                                "`{}` declares `{}`, and its `{}` is not `{}`",
                                info.name,
                                iname,
                                req.name,
                                shown(sigs)
                            ),
                        )
                        .label(format!(
                            "`{iname}` requires `{} {}`",
                            sigs.type_name(&subst_self(&req.ret, d.iface, &me)),
                            shown(sigs)
                        )),
                    );
                }
            }
        }
    }
}

/// E0704 for an `extend`: every function the interface requires, with its
/// signature.
pub(super) fn check_extends(sigs: &Sigs, diags: &mut Diags) {
    use crate::ifaces::subst_self;
    for x in &sigs.extends {
        let iname = sigs.iface_name(x.iface);
        let required = sigs.iface_fns(x.iface);
        let tn = sigs.type_name(&x.ty);
        for req in required {
            let Some(&f) = x.fns.get(&req.name) else {
                diags.push(
                    Diagnostic::new(
                        "E0704",
                        x.span,
                        format!("`extend {tn} : {iname}` is missing `{}`", req.name),
                    )
                    .label(format!("`{iname}` requires `{}`", req.name)),
                );
                continue;
            };
            let have = &sigs.fns[f];
            let same =
                have.params.len() == req.params.len()
                    && have.params.iter().zip(&req.params).all(|(h, r)| {
                        h.mode == r.mode && h.ty == subst_self(&r.ty, x.iface, &x.ty)
                    })
                    && have.ret == subst_self(&req.ret, x.iface, &x.ty);
            if !same {
                diags.push(
                    Diagnostic::new(
                        "E0704",
                        have.span,
                        format!("`{0}` is not the `{0}` that `{iname}` requires", req.name),
                    )
                    .label("a different signature"),
                );
            }
        }
        for (name, &f) in &x.fns {
            let given = sigs.given(&x.ty, name, &Env::default()).is_some();
            if !given && !required.iter().any(|r| r.name == *name) {
                diags.push(
                    Diagnostic::new(
                        "E0704",
                        sigs.fns[f].span,
                        format!("`{iname}` does not require `{name}`"),
                    )
                    .label("only the functions of the interface go in an `extend`"),
                );
            }
        }
    }
}

/// E0507: a `pub struct` that holds references is declared `pub ref struct`
/// (Chapter 14). A template is checked once, through its abstract instance.
pub(super) fn check_ref_structs(sigs: &Sigs, prog: &Program, diags: &mut Diags) {
    fn refs(sigs: &Sigs, ty: &Ty, seen: &mut Vec<usize>) -> bool {
        match ty {
            Ty::Slice(..) | Ty::Fn(_) | Ty::Ref(..) => true,
            Ty::Array(t, _) | Ty::Opt(t) => refs(sigs, t, seen),
            Ty::Res(t, e) => refs(sigs, t, seen) || refs(sigs, e, seen),
            Ty::Struct(s) => {
                if seen.contains(&s.0) {
                    return false;
                }
                seen.push(s.0);
                let info = &sigs.structs[s.0];
                let mut fields = info.fields.iter();
                fields.any(|f| refs(sigs, info.held(f), seen))
            }
            Ty::Enum(e) => sigs.enums[e.0]
                .variants
                .iter()
                .any(|v| v.fields.iter().any(|f| refs(sigs, &f.ty, seen))),
            _ => false,
        }
    }
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            let ast::Item::Struct(sd) = item else {
                continue;
            };
            if !sd.is_pub || sd.is_ref {
                continue;
            }
            let sid = match sigs.lookup(mi, &sd.name) {
                Some(ItemRef::Struct(sid)) if sigs.structs[sid.0].span == sd.name_span => sid,
                Some(ItemRef::Template(t)) if sigs.templates[t].span == sd.name_span => {
                    let Some(sid) = sigs
                        .instances
                        .iter()
                        .find(|i| i.template == t && i.is_abstract)
                        .and_then(|i| i.sid)
                    else {
                        continue;
                    };
                    sid
                }
                _ => continue,
            };
            let info = &sigs.structs[sid.0];
            // A pool holds only references that last the whole program.
            if info.pool {
                continue;
            }
            let Some(i) = info
                .fields
                .iter()
                .position(|f| refs(sigs, info.held(f), &mut Vec::new()))
            else {
                continue;
            };
            let Some(field) = sd.fields.get(i) else {
                continue;
            };
            diags.push(
                Diagnostic::new(
                    "E0507",
                    field.ty.span,
                    "a `pub struct` that holds references must be declared `pub ref struct`",
                )
                .label(format!(
                    "`{}` is a reference",
                    sigs.type_name(&info.fields[i].ty)
                ))
                .help(format!("write `pub ref struct {}`", sd.name)),
            );
        }
    }
}

/// E0201 for a struct or an enum that holds itself. The field that closes the
/// circle loses its type, so what reads the types later comes to an end.
pub(super) fn check_recursive_structs(sigs: &mut Sigs, diags: &mut Diags) {
    fn fields_of(sigs: &Sigs, ty: &Ty) -> Vec<Ty> {
        match ty {
            Ty::Struct(s) => sigs.structs[s.0]
                .fields
                .iter()
                .map(|f| f.ty.clone())
                .collect(),
            Ty::Enum(e) => sigs.enums[e.0]
                .variants
                .iter()
                .flat_map(|v| v.fields.iter().map(|f| f.ty.clone()))
                .collect(),
            _ => Vec::new(),
        }
    }
    fn contains(sigs: &Sigs, ty: &Ty, target: &Ty, seen: &mut Vec<Ty>) -> bool {
        match ty {
            Ty::Struct(_) | Ty::Enum(_) => {
                if ty == target {
                    return true;
                }
                if seen.contains(ty) {
                    return false;
                }
                seen.push(ty.clone());
                fields_of(sigs, ty)
                    .iter()
                    .any(|f| contains(sigs, f, target, seen))
            }
            Ty::Array(t, _) | Ty::Opt(t) => contains(sigs, t, target, seen),
            Ty::Res(t, e) => contains(sigs, t, target, seen) || contains(sigs, e, target, seen),
            _ => false,
        }
    }
    let all = (0..sigs.structs.len())
        .map(|i| {
            (
                Ty::Struct(StructId(i)),
                "struct",
                &sigs.structs[i].name,
                sigs.structs[i].span,
            )
        })
        .chain((0..sigs.enums.len()).map(|i| {
            (
                Ty::Enum(EnumId(i)),
                "enum",
                &sigs.enums[i].name,
                sigs.enums[i].span,
            )
        }));
    let mut circular = Vec::new();
    for (ty, what, name, span) in all {
        if fields_of(sigs, &ty)
            .iter()
            .any(|f| contains(sigs, f, &ty, &mut Vec::new()))
        {
            diags.error(
                "E0201",
                span,
                format!("{what} `{name}` contains itself, so it has no size"),
            );
            circular.push(ty);
        }
    }
    let closes = |sigs: &Sigs, f: &FieldInfo, ty: &Ty| contains(sigs, &f.ty, ty, &mut Vec::new());
    for ty in &circular {
        match ty {
            Ty::Struct(s) => {
                for k in 0..sigs.structs[s.0].fields.len() {
                    if closes(sigs, &sigs.structs[s.0].fields[k], ty) {
                        sigs.structs[s.0].fields[k].ty = Ty::Error;
                    }
                }
            }
            Ty::Enum(e) => {
                for v in 0..sigs.enums[e.0].variants.len() {
                    for k in 0..sigs.enums[e.0].variants[v].fields.len() {
                        if closes(sigs, &sigs.enums[e.0].variants[v].fields[k], ty) {
                            sigs.enums[e.0].variants[v].fields[k].ty = Ty::Error;
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// The variants of an enum: their data, and the numbers of an enum with a
/// representation (Chapter 10).
pub(super) fn enum_variants(
    sigs: &mut Sigs,
    module: usize,
    id: EnumId,
    e: &ast::EnumDecl,
    diags: &mut Diags,
) {
    let owner = Ty::Enum(id);
    let repr = e.repr.as_ref().and_then(|r| {
        match resolve_type(sigs, module, None, &Env::default(), r, false, diags) {
            Ty::Int(it) => Some(it),
            Ty::Error => None,
            other => {
                diags.error(
                    "E0201",
                    r.span,
                    format!(
                        "the numbers of an enum are integers, found `{}`",
                        sigs.type_name(&other)
                    ),
                );
                None
            }
        }
    });
    let mut variants: Vec<VariantInfo> = Vec::new();
    let mut next: i128 = 0;
    for v in &e.variants {
        if variants.iter().any(|x| x.name == v.name) {
            diags.error(
                "E0102",
                v.span,
                format!("variant `{}` is declared twice", v.name),
            );
        }
        let mut fields: Vec<FieldInfo> = Vec::new();
        for f in &v.fields {
            let ty = resolve_type(
                sigs,
                module,
                Some(&owner),
                &Env::default(),
                &f.ty,
                false,
                diags,
            );
            if let Some(d) = sigs.linear_kept(&ty, "an enum", f.ty.span) {
                diags.push(d);
            }
            if fields.iter().any(|x| x.name == f.name) {
                diags.error(
                    "E0102",
                    f.span,
                    format!("`{}` is declared twice in `{}`", f.name, v.name),
                );
            }
            fields.push(FieldInfo {
                name: f.name.clone(),
                ty,
                is_pub: true,
                span: f.span,
                cell: false,
                promise: None,
                at: None,
                align: None,
                bits: None,
                label: None,
                skip: false,
            });
        }
        let mut value = next;
        if let Some(x) = &v.value {
            match (repr, &x.kind) {
                (None, _) => {
                    diags.push(
                        Diagnostic::new(
                            "E0201",
                            x.span,
                            "only an enum with a number type has values",
                        )
                        .help(format!("declare the type, as in `enum {} : u32`", e.name)),
                    );
                }
                (Some(_), _) if !v.fields.is_empty() => {
                    diags.error("E0201", x.span, "a variant with data has no value");
                }
                (Some(_), ExprKind::Int(n)) => value = *n as i128,
                (Some(_), ExprKind::Unary(UnOp::Neg, inner))
                    if matches!(inner.kind, ExprKind::Int(_)) =>
                {
                    if let ExprKind::Int(n) = inner.kind {
                        value = -(n as i128);
                    }
                }
                (Some(_), _) => {
                    diags.error("E0201", x.span, "the value of a variant is a number");
                }
            }
        }
        let tag = repr.unwrap_or(IntTy::U16);
        if !tag.fits(value) {
            let at = v.value.as_ref().map_or(v.span, |x| x.span);
            diags.push(
                Diagnostic::new(
                    "E0214",
                    at,
                    format!("the value {value} does not fit in `{}`", tag.name()),
                )
                .label(format!(
                    "`{}` holds {} to {}",
                    tag.name(),
                    tag.min(),
                    tag.max()
                )),
            );
        } else if repr.is_some() {
            if let Some(other) = variants.iter().find(|x| x.value == value) {
                diags.error(
                    "E0102",
                    v.value.as_ref().map_or(v.span, |x| x.span),
                    format!(
                        "`{}` and `{}` have the same value, {value}",
                        other.name, v.name
                    ),
                );
            }
        }
        next = value + 1;
        variants.push(VariantInfo {
            name: v.name.clone(),
            span: v.span,
            fields,
            value,
        });
    }
    if variants.is_empty() {
        diags.error(
            "E0201",
            e.name_span,
            format!("enum `{}` has no variants", e.name),
        );
    }
    sigs.enums[id.0].repr = repr;
    sigs.enums[id.0].variants = variants;
}

/// The parameters and result of a function. `owner` is the struct the
/// function is declared in, which `Self` names.
pub(super) fn fn_signature(
    sigs: &Sigs,
    module: usize,
    owner: Option<&Ty>,
    env: &Env,
    f: &ast::FnDecl,
    diags: &mut Diags,
) -> (Vec<ParamInfo>, Ty) {
    let ret = kept::counted_result(sigs, (module, owner, env), f, diags)
        .unwrap_or_else(|| resolve_held_type(sigs, module, owner, env, &f.ret, true, diags));
    let mut params: Vec<ParamInfo> = Vec::new();
    for p in &f.params {
        let ty = match &p.ty.kind {
            TypeKind::Dyn(m, n, a) => {
                let named = (m.as_deref(), n.as_str(), a.as_slice());
                resolve_dyn(sigs, (module, owner, env), named, p.ty.span, diags)
            }
            _ => resolve_type(sigs, module, owner, env, &p.ty, false, diags),
        };
        if params.iter().any(|x| x.name == p.name) {
            diags.error(
                "E0102",
                p.span,
                format!("parameter `{}` is declared twice", p.name),
            );
        }
        let (ty, mode) = param_type(sigs, ty, p, diags);
        params.push(ParamInfo {
            name: p.name.clone(),
            ty,
            mode,
            span: p.span,
            mode_span: p.mode_span,
            captured: false,
        });
    }
    (params, ret)
}

/// The type and mode of a parameter. A slice parameter says whether the
/// function only reads it (`const T[]`, or `str`) or changes it (`ref T[]`).
pub(super) fn param_type(
    sigs: &Sigs,
    ty: Ty,
    p: &ast::Param,
    diags: &mut Diags,
) -> (Ty, ParamMode) {
    if let Ty::Dyn(i, _) = ty {
        return match p.mode {
            ParamMode::Ref => (Ty::Dyn(i, true), ParamMode::Ref),
            ParamMode::ConstRef => (Ty::Dyn(i, false), ParamMode::Value),
            ParamMode::Value => {
                let n = sigs.iface_name(i);
                diags.push(
                    Diagnostic::new(
                        "E0103",
                        p.ty.span,
                        format!("a `dyn {n}` is only reached through a reference"),
                    )
                    .label("write `ref` or `const ref` before `dyn`")
                    .help(format!(
                        "`ref dyn {n} {0}` can change the value; `const ref dyn {n} {0}` only reads it",
                        p.name
                    )),
                );
                (Ty::Error, ParamMode::Value)
            }
        };
    }
    let Ty::Slice(elem, view) = ty else {
        let ty = if p.is_const { ty.read_only() } else { ty };
        return (ty, p.mode);
    };
    let mutable = view == View::Mut;
    match p.mode {
        ParamMode::Ref if mutable => (Ty::Slice(elem, View::Mut), ParamMode::Ref),
        // The caller's variable: the function can make it another text.
        ParamMode::Ref => (Ty::Slice(elem, view), ParamMode::Ref),
        ParamMode::ConstRef => (Ty::Slice(elem, view.read_only()), ParamMode::Value),
        ParamMode::Value if p.is_const || !mutable => {
            (Ty::Slice(elem, view.read_only()), ParamMode::Value)
        }
        ParamMode::Value => {
            let t = sigs.type_name(&elem);
            diags.push(
                Diagnostic::new(
                    "E0201",
                    p.ty.span,
                    "a slice parameter says whether the function changes it",
                )
                .label("write `const` or `ref` before the type")
                .help(format!(
                    "`const {t}[] {0}` only reads it; `ref {t}[] {0}` changes it",
                    p.name
                )),
            );
            (Ty::Error, ParamMode::Value)
        }
    }
}

/// A field of a struct: its type, `ref dyn I` and `const ref dyn I`
/// included, and `@cell`, which only the standard library writes.
pub(super) fn field_info(
    sigs: &Sigs,
    module: usize,
    owner: Option<&Ty>,
    env: &Env,
    f: &ast::FieldDecl,
    diags: &mut Diags,
) -> FieldInfo {
    let ty = match (&f.ty.kind, f.mode) {
        (TypeKind::Dyn(m, n, a), ParamMode::Ref | ParamMode::ConstRef) => {
            let named = (m.as_deref(), n.as_str(), a.as_slice());
            match resolve_dyn(sigs, (module, owner, env), named, f.ty.span, diags) {
                Ty::Dyn(i, _) => Ty::Dyn(i, f.mode == ParamMode::Ref),
                other => other,
            }
        }
        // One value of somebody else's (ADR-0071).
        (_, mode @ (ParamMode::Ref | ParamMode::ConstRef)) => {
            match resolve_type(sigs, module, owner, env, &f.ty, false, diags) {
                Ty::Error => Ty::Error,
                t @ Ty::Slice(..) => {
                    let name = sigs.type_name(&t);
                    diags.push(
                        Diagnostic::new("E0103", f.ty.span, "a slice is already a reference")
                            .label("no `ref` before it in a field")
                            .help(format!("write `{name}`")),
                    );
                    Ty::Error
                }
                t => Ty::Ref(Box::new(t), mode == ParamMode::Ref),
            }
        }
        _ => resolve_type(sigs, module, owner, env, &f.ty, false, diags),
    };
    let std = crate::modules::is_std(&sigs.modules[module].key);
    let mut cell = false;
    let mut promised = None;
    let mut at = None;
    let mut label = None;
    let mut skip = false;
    let mut align = None;
    let mut bits = None;
    for a in &f.attrs {
        if a.name == "named" {
            match &a.text {
                Some(text) if label.is_none() => label = Some(text.clone()),
                Some(_) => diags.push(
                    Diagnostic::new("E0217", a.span, "a field has one name for the outside")
                        .label("a second `@named`"),
                ),
                None => diags.push(
                    Diagnostic::new("E0217", a.span, "`@named` takes a text")
                        .label("no text here")
                        .help("write the name, as in `@named(\"temp_c\")`"),
                ),
            }
            continue;
        }
        if a.name == "skip" {
            if skip || a.has_args {
                diags.push(
                    Diagnostic::new("E0217", a.span, "`@skip` is written once, by itself").label(
                        if skip {
                            "a second `@skip`"
                        } else {
                            "takes nothing"
                        },
                    ),
                );
            }
            skip = true;
            continue;
        }
        if a.name == "at" {
            match a.number {
                Some((n, span)) if at.is_none() && f.mode == ParamMode::Value => {
                    at = Some((n as u64, span));
                }
                Some(_) => diags.push(
                    Diagnostic::new("E0217", a.span, "a field has one place in its struct")
                        .label("a second `@at`"),
                ),
                None => diags.push(
                    Diagnostic::new("E0217", a.span, "`@at` takes a number of bytes")
                        .label("no number here")
                        .help("write the offset of the field, as in `@at(0x14)`"),
                ),
            }
            continue;
        }
        if a.name == "align" {
            align = align_attr(a, align.is_some(), diags).or(align);
            continue;
        }
        if a.name == "bits" {
            match a.numbers[..] {
                [(start, _), (width, _)] if bits.is_none() => {
                    let small = |n: u128| u32::try_from(n).unwrap_or(u32::MAX);
                    bits = Some(Bits {
                        start: small(start),
                        width: small(width),
                        span: a.span,
                    });
                }
                [_, _] => diags.push(
                    Diagnostic::new("E0217", a.span, "a field has one group of bits")
                        .label("a second `@bits`"),
                ),
                _ => diags.push(
                    Diagnostic::new("E0217", a.span, "`@bits` takes two numbers")
                        .label("the first bit and how many they are")
                        .help("write them as in `@bits(16, 10)`"),
                ),
            }
            continue;
        }
        if a.name == "cell" && std && !a.has_args && !cell {
            cell = true;
            continue;
        }
        if matches!(a.name.as_str(), "pure" | "changes") {
            let stored = matches!(ty, Ty::Fn(_) | Ty::Error) || sigs.kept(&ty).is_some();
            if !stored {
                diags.push(
                    Diagnostic::new(
                        "E0217",
                        a.span,
                        format!("`@{}` is not allowed here", a.name),
                    )
                    .label("only a field that keeps a function makes a promise"),
                );
                continue;
            }
            promised = promise(sigs, module, a, promised.is_some(), diags).or(promised);
            continue;
        }
        diags.push(
            Diagnostic::new(
                "E0217",
                a.span,
                format!("`@{}` is not allowed here", a.name),
            )
            .label("a field takes only `@at`, `@align`, `@bits`, `@named`, `@skip`, `@pure` and `@changes`"),
        );
    }
    FieldInfo {
        name: f.name.clone(),
        ty,
        is_pub: f.is_pub,
        span: f.span,
        cell,
        promise: promised,
        at,
        align,
        bits,
        label: label.map(String::into_boxed_str),
        skip,
    }
}

/// The number of `@align(n)` and where it is, on a field or on a struct.
pub(super) fn align_attr(a: &ast::Attr, second: bool, diags: &mut Diags) -> Option<(u64, Span)> {
    let Some((n, span)) = a.number.filter(|_| !second) else {
        diags.push(match second {
            true => Diagnostic::new("E0217", a.span, "one `@align` says it all")
                .label("a second `@align`"),
            false => Diagnostic::new("E0217", a.span, "`@align` takes a number of bytes")
                .label("no number here")
                .help("write the multiple of the address, as in `@align(16)`"),
        });
        return None;
    };
    let got = align_of(n);
    if got.is_none() {
        let msg = format!("{n} is not an alignment");
        diags.push(
            Diagnostic::new("E0802", span, msg).label("a power of two, up to 4096, is expected"),
        );
    }
    got.map(|n| (n, span))
}

/// `E0217` for two fields with the same name for the outside.
pub(super) fn check_labels(fields: &[FieldInfo], diags: &mut Diags) {
    for (i, f) in fields.iter().enumerate() {
        let own = f.shown();
        let same = fields[..i].iter().find(|o| o.shown() == own);
        // The same name twice is an error of its own.
        if let Some(o) = same.filter(|o| o.name != f.name) {
            let msg = format!(
                "`{}` and `{}` have the same name for the outside",
                o.name, f.name
            );
            diags.push(Diagnostic::new("E0217", f.span, msg).label(format!("`{own}` too")));
        }
    }
}

/// The pools of `@pure`, none, and of `@changes(A, B)`.
pub(super) fn promise(
    sigs: &Sigs,
    module: usize,
    a: &ast::Attr,
    second: bool,
    diags: &mut Diags,
) -> Option<Vec<StructId>> {
    let mut wrong = |span: Span, message: String, label: &str| {
        diags.push(Diagnostic::new("E0217", span, message).label(label.to_string()));
        None
    };
    if second {
        let message = format!("`@{}` after another promise", a.name);
        return wrong(a.span, message, "one says it all");
    }
    match a.name.as_str() {
        "pure" if a.has_args => {
            let message = "`@pure` takes no arguments".into();
            wrong(a.span, message, "write `@pure` alone")
        }
        "pure" => Some(Vec::new()),
        "changes" if a.names.is_empty() => {
            let message = "`@changes` needs the names of pools, as in `@changes(Tasks)`".into();
            wrong(a.span, message, "which pools the function may change")
        }
        "changes" => {
            let mut pools = Vec::new();
            for (name, span) in &a.names {
                match sigs.pool_named(module, name) {
                    Some(p) => pools.push(p),
                    None => {
                        let message = format!("`{name}` is not a pool");
                        return wrong(
                            *span,
                            message,
                            "not a pool of this module or an imported one",
                        );
                    }
                }
            }
            Some(pools)
        }
        other => {
            let message = format!("`@{other}` is not allowed here");
            wrong(
                a.span,
                message,
                "a function of an interface takes only `@pure` and `@changes`",
            )
        }
    }
}

/// What the attributes of a struct say, as the fields of `StructInfo`.
#[derive(Default)]
pub(super) struct StructAttrs {
    sequence: Option<(usize, usize)>,
    text: bool,
    walk_only: bool,
    holes: Option<(usize, usize)>,
    lanes: bool,
    release: Option<String>,
}

impl StructAttrs {
    pub(super) fn keep_in(self, info: &mut StructInfo) {
        info.sequence = self.sequence;
        info.text = self.text;
        info.walk_only = self.walk_only;
        info.holes = self.holes;
        info.lanes = self.lanes;
        info.release = self.release;
    }
}

/// The struct a program names as a type, or `E0201` when it is a pool: only
/// the declaration makes one.
pub(super) fn pool_as_type(sigs: &Sigs, s: StructId, span: Span, diags: &mut Diags) -> Ty {
    let info = &sigs.structs[s.0];
    if !(info.pool || info.inner) || crate::pools::is_text(span, sigs.pool_file) {
        return Ty::Struct(s);
    }
    let name = &info.name;
    let help = if info.inner {
        "take the value that has the pool"
    } else {
        "every function reaches the pool by its name"
    };
    diags.push(
        Diagnostic::new("E0201", span, format!("`{name}` is a pool, not a type"))
            .label("used as a type")
            .help(format!("{help}; its handle is `{name}.Id`")),
    );
    Ty::Error
}

/// `E0205` for a pool whose memory comes from a field that is not a
/// `const ref dyn mem.Allocator`.
pub(super) fn pool_lenders(
    sigs: &Sigs,
    module: usize,
    fields: &[FieldInfo],
    s: &ast::StructDecl,
    diags: &mut Diags,
) {
    let mem = sigs.modules[module].imports.get(crate::pools::MEM);
    let iface = mem.and_then(|t| match t {
        Target::Module(m) => match sigs.lookup(*m, "Allocator")? {
            ItemRef::Iface(i) => Some(i),
            _ => None,
        },
        _ => None,
    });
    for p in &s.pools {
        let Some(lender) = crate::pools::lender(p, s) else {
            continue;
        };
        let Some(f) = fields.iter().find(|f| f.name == lender) else {
            continue;
        };
        let good = matches!(f.ty, Ty::Dyn(i, false) if Some(i) == iface);
        if good || f.ty.is_error() {
            continue;
        }
        diags.push(
            Diagnostic::new(
                "E0205",
                p.span,
                format!(
                    "the pool `{}` cannot take its memory from `{lender}`",
                    p.name
                ),
            )
            .label(format!("`{lender}` is a `{}`", sigs.type_name(&f.ty)))
            .help("declare the field as `const ref dyn mem.Allocator`"),
        );
    }
}

/// `E0201` for a pool with more places than its handles can number.
pub(super) fn pool_places(fields: &[FieldInfo], s: &ast::StructDecl, diags: &mut Diags) {
    for (info, f) in fields.iter().zip(&s.fields) {
        match info.ty {
            Ty::Array(_, n)
                if f.name == crate::pools::VALUES
                    && n > crate::pools::PLACES
                    && !crate::types::is_unknown_len(n) =>
            {
                diags.push(
                    Diagnostic::new(
                        "E0201",
                        f.ty.span,
                        format!("a pool has at most {} places", crate::pools::PLACES),
                    )
                    .label(format!("{n} places"))
                    .help("the place of a handle has 16 bits"),
                );
            }
            _ => {}
        }
    }
}

/// The attributes of a struct: `@sequence(data, count)`, `@walk`, `@text`,
/// `@lanes` and `@release(f)` in the standard library, and `E0217` for any other, or
/// anywhere else.
pub(super) fn struct_attrs(
    sigs: &Sigs,
    module: usize,
    sd: &ast::StructDecl,
    fields: &[FieldInfo],
    diags: &mut Diags,
) -> StructAttrs {
    let mut out = StructAttrs::default();
    check_labels(fields, diags);
    let mut forms: Vec<&str> = Vec::new();
    let std = crate::modules::is_std(&sigs.modules[module].key);
    for a in &sd.attrs {
        let found = |n: &str| fields.iter().position(|f| f.name == n);
        if crate::pools::is_text(a.span, sigs.pool_file) {
            continue;
        }
        if matches!(a.name.as_str(), "as" | "packed" | "align") {
            let before = forms.contains(&a.name.as_str());
            forms.push(&a.name);
            form_attr(a, before, diags);
            continue;
        }
        if a.name == "text" && std && !a.has_args {
            out.text = true;
            continue;
        }
        if a.name == "lanes" && std && !a.has_args {
            out.lanes = true;
            continue;
        }
        if a.name == "closure" && std && !a.has_args {
            continue;
        }
        if let ("release", Some((f, _)), true) = (a.name.as_str(), &a.arg, std) {
            if sd.fns.iter().any(|x| &x.name == f) {
                out.release = Some(f.clone());
                continue;
            }
        }
        if let ("walk", [_, _, (t, _), (h, _)]) = (a.name.as_str(), a.names.as_slice()) {
            out.holes = found(t).zip(found(h));
        }
        let got = match (a.name.as_str(), a.names.as_slice()) {
            ("sequence", [(d, _), (c, _)])
            | ("walk", [(d, _), (c, _)] | [(d, _), (c, _), _, _])
                if std =>
            {
                match (found(d), found(c)) {
                    (Some(d), Some(c))
                        if matches!(
                            fields[d].ty,
                            Ty::Array(..) | Ty::Slice(_, View::Mut) | Ty::Error
                        ) && matches!(fields[c].ty, Ty::Int(IntTy::Usize)) =>
                    {
                        Some((d, c))
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        match got {
            Some(s) => {
                out.sequence = Some(s);
                out.walk_only = a.name == "walk";
            }
            None => diags.push(
                Diagnostic::new(
                    "E0217",
                    a.span,
                    format!("`@{}` is not allowed here", a.name),
                )
                .label("a struct takes only `@as`, `@packed` and `@align`"),
            ),
        }
    }
    if let (true, Some(a)) = (
        forms.contains(&"as") && forms.len() > 1,
        sd.attrs.iter().find(|a| a.name != "as"),
    ) {
        diags.push(
            Diagnostic::new("E0217", a.span, "a struct `@as` a number is that number")
                .label("the number says the size and the alignment"),
        );
    }
    out
}

/// `E0217` for an `@as`, `@packed` or `@align` of a struct that says nothing.
fn form_attr(a: &ast::Attr, second: bool, diags: &mut Diags) {
    let wrong = |label: &str| {
        let msg = format!("`@{}` is not written like this", a.name);
        Diagnostic::new("E0217", a.span, msg).label(label.to_string())
    };
    if a.name == "align" {
        align_attr(a, second, diags);
    } else if second {
        diags.push(wrong("written twice"));
    } else if a.name == "packed" && a.has_args {
        diags.push(wrong("takes nothing"));
    } else if a.name == "as" {
        let known =
            matches!(&a.arg, Some((n, _)) if ["u8", "u16", "u32", "u64"].contains(&n.as_str()));
        if !known {
            diags.push(wrong(
                "`u8`, `u16`, `u32` or `u64` is expected in the parentheses",
            ));
        }
    }
}

/// The interfaces a struct declares after `:`, with their conditions.
/// Whether a struct declares this interface of the language.
pub(super) fn names(sd: &ast::StructDecl, iface: &str) -> bool {
    let mut all = sd.ifaces.iter();
    all.any(|i| i.module.is_none() && i.name == iface)
}

pub(super) fn decl_ifaces(
    sigs: &Sigs,
    module: usize,
    env: &Env,
    sd: &ast::StructDecl,
    diags: &mut Diags,
) -> Vec<crate::ifaces::DeclIface> {
    let mut out = Vec::new();
    for d in &sd.ifaces {
        let name = match &d.module {
            Some(m) => format!("{m}.{}", d.name),
            None => d.name.clone(),
        };
        let named = Named {
            name: &name,
            args: &d.args,
            span: d.span,
        };
        let Some(iface) = named_iface(sigs, module, None, env, &named, diags) else {
            continue;
        };
        let mut cond = Vec::new();
        for b in &d.cond {
            let Some(p) = sd.generics.iter().position(|g| g.name == b.param) else {
                diags.error(
                    "E0101",
                    b.span,
                    format!("`{}` is not a parameter of `{}`", b.param, sd.name),
                );
                continue;
            };
            for x in &b.ifaces {
                let named = Named {
                    name: &x.name,
                    args: &x.args,
                    span: x.span,
                };
                if let Some(i) = named_iface(sigs, module, None, env, &named, diags) {
                    cond.push((p, i));
                }
            }
        }
        out.push(crate::ifaces::DeclIface {
            iface,
            span: d.span,
            cond,
        });
    }
    out
}

/// `E0705`: a type is declared an interface a second time, with other
/// arguments.
pub(super) fn already_is(sigs: &Sigs, ty: &Ty, first: usize, span: Span) -> Diagnostic {
    Diagnostic::new(
        "E0705",
        span,
        format!(
            "`{}` is already a `{}`",
            sigs.type_name(ty),
            sigs.iface_name(first)
        ),
    )
    .label("the same interface, once more")
    .help("a type is each interface once, with one set of arguments")
}

/// `from(...)` of every function, by the positions of its parameters and
/// the fields named after them (research.md R16). A name that is not a
/// parameter, or a field the parameter does not have, is `E0101`.
pub(super) fn resolve_froms(sigs: &mut Sigs, diags: &mut Diags) {
    for fid in 0..sigs.fns.len() {
        let Some(decl) = sigs.fns[fid].from_decl.clone() else {
            continue;
        };
        // An instance repeats its template's errors; they are told once.
        let quiet = sigs.fns[fid]
            .inst
            .is_some_and(|i| !sigs.instances[i].is_abstract);
        let mut local = Diags::default();
        let path = |sigs: &Sigs, p: &ast::FromPath, d: &mut Diags| -> Option<(usize, Vec<usize>)> {
            let f = &sigs.fns[fid];
            let Some(k) = f.params.iter().position(|x| x.name == p.parts[0]) else {
                d.push(
                    Diagnostic::new(
                        "E0101",
                        p.span,
                        format!("`{}` is not a parameter of `{}`", p.parts[0], f.name),
                    )
                    .label("`from` names the parameters"),
                );
                return None;
            };
            let mut ty = f.params[k].ty.clone();
            let mut fields = Vec::new();
            for name in &p.parts[1..] {
                let found = match &ty {
                    Ty::Struct(s) => sigs.structs[s.0]
                        .fields
                        .iter()
                        .position(|x| &x.name == name)
                        .map(|i| (i, sigs.structs[s.0].fields[i].ty.clone())),
                    _ => None,
                };
                let Some((i, t)) = found else {
                    d.push(
                        Diagnostic::new(
                            "E0101",
                            p.span,
                            format!("`{}` has no field `{name}`", sigs.type_name(&ty)),
                        )
                        .label("not a field of the parameter"),
                    );
                    return None;
                };
                fields.push(i);
                ty = t;
            }
            Some((k, fields))
        };
        let mut info = FromInfo {
            result: None,
            stores: Vec::new(),
        };
        if !decl.result.is_empty() {
            let mut list = Vec::new();
            for p in &decl.result {
                if let Some(x) = path(sigs, p, &mut local) {
                    list.push(x);
                }
            }
            info.result = Some(list);
        }
        for (dest, origin) in &decl.stores {
            if let (Some((d, _)), Some((o, _))) =
                (path(sigs, dest, &mut local), path(sigs, origin, &mut local))
            {
                info.stores.push((d, o));
            }
        }
        if !quiet {
            diags.extend(local);
        }
        sigs.fns[fid].from = Some(info);
    }
}
