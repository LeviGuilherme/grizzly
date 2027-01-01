//! Templates: their bounds and their instances.

use super::*;

/// The names, arguments and bounds a body of template `t` sees.
pub fn template_env(tinfo: &TemplateInfo, t: usize, args: &[GenArg]) -> Env {
    Env {
        template: Some(t),
        names: tinfo.params.iter().map(|p| p.name.clone()).collect(),
        args: args.to_vec(),
        val_tys: tinfo.params.iter().map(|p| p.val_ty.clone()).collect(),
        bounds: tinfo.params.iter().map(|p| p.bounds.clone()).collect(),
    }
}

/// The parameters of template `t` as its own arguments.
pub fn abstract_args(tinfo: &TemplateInfo, t: usize) -> Vec<GenArg> {
    let arg = |(i, p): (usize, &TParam)| match p.val_ty {
        Some(_) => GenArg::Val(None),
        None => GenArg::Ty(Ty::Param(t, i)),
    };
    tinfo.params.iter().enumerate().map(arg).collect()
}

/// The functions each interface of the program requires, with `Self`.
pub(super) fn iface_signatures(sigs: &mut Sigs, prog: &Program, diags: &mut Diags) {
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            let ast::Item::Interface(decl) = item else {
                continue;
            };
            let Some(ItemRef::Iface(id)) = sigs.lookup(mi, &decl.name) else {
                continue;
            };
            if sigs.ifaces[id].span != decl.name_span {
                continue;
            }
            let me = Ty::Param(crate::ifaces::SELF_T, id);
            let env = match sigs.ifaces[id].template {
                Some(t) => {
                    let info = &sigs.templates[t];
                    template_env(info, t, &abstract_args(info, t))
                }
                None => Env::default(),
            };
            let mut fns: Vec<crate::ifaces::IfaceFn> = Vec::new();
            for (k, (f, required)) in decl.fns.iter().zip(&decl.required).enumerate() {
                if *required && !f.generics.is_empty() {
                    diags.push(
                        Diagnostic::new(
                            "E0201",
                            f.name_span,
                            "a function that every type writes has no parameters of its own",
                        )
                        .label("give it a body, or bound the interface"),
                    );
                    continue;
                }
                if decl.fns[..k].iter().any(|x| x.name == f.name) {
                    diags.error(
                        "E0102",
                        f.name_span,
                        format!("`{}` is declared twice in `{}`", f.name, decl.name),
                    );
                    continue;
                }
                // One with a body is a template, checked on its own.
                if !required {
                    for a in &f.attrs {
                        diags.push(
                            Diagnostic::new(
                                "E0217",
                                a.span,
                                format!("`@{}` is not allowed here", a.name),
                            )
                            .label("only a function that each type writes makes a promise"),
                        );
                    }
                    continue;
                }
                let (params, ret) = fn_signature(sigs, mi, Some(&me), &env, f, diags);
                no_traps_attr(&f.attrs, diags);
                let promise = f
                    .attrs
                    .iter()
                    .filter(|a| a.name != "no_traps")
                    .fold(None, |p, a| promise(sigs, mi, a, p.is_some(), diags).or(p));
                fns.push(crate::ifaces::IfaceFn {
                    name: f.name.clone(),
                    params,
                    ret,
                    given: None,
                    promise,
                    no_traps: never_traps(&f.attrs),
                });
            }
            sigs.ifaces[id].fns = fns;
        }
    }
}

/// The interfaces each parameter of a template is bound by, from `T: I` in
/// the list and `where T: I` on the template; the `where` of each function
/// of a struct template; and, for every bound, the functions of the
/// interface on the parameter, which the template's body calls.
pub(super) fn template_bounds(sigs: &mut Sigs, prog: &Program, diags: &mut Diags) {
    for t in 0..sigs.templates.len() {
        let (mi, ii) = (sigs.templates[t].module, sigs.templates[t].item);
        let (generics, wheres, methods): (&[ast::GenericParam], &[ast::Bound], Vec<&[ast::Bound]>) =
            match &prog.modules[mi].ast.items[ii] {
                ast::Item::Fn(f) => (&f.generics, &f.bounds, Vec::new()),
                ast::Item::Struct(sd) => (
                    &sd.generics,
                    &sd.bounds,
                    sd.fns.iter().map(|f| f.bounds.as_slice()).collect(),
                ),
                ast::Item::Interface(i) => (&i.generics, &[], Vec::new()),
                _ => continue,
            };
        let env = template_env(&sigs.templates[t], t, &abstract_args(&sigs.templates[t], t));
        let iface = |b: &ast::BoundTy, diags: &mut Diags| {
            let named = Named {
                name: &b.name,
                args: &b.args,
                span: b.span,
            };
            named_iface(sigs, mi, None, &env, &named, diags)
        };
        let param_of = |name: &str| generics.iter().position(|g| g.name == name);
        let mut all: Vec<(usize, usize)> = Vec::new();
        for (pi, g) in generics.iter().enumerate() {
            for b in g.bounds.iter().filter(|b| b.func.is_none()) {
                if let Some(i) = iface(b, diags) {
                    all.push((pi, i));
                }
            }
        }
        let bound = |b: &ast::Bound, diags: &mut Diags| -> Vec<(usize, usize)> {
            let Some(p) = param_of(&b.param) else {
                diags.push(
                    Diagnostic::new(
                        "E0101",
                        b.span,
                        format!("`{}` is not a parameter here", b.param),
                    )
                    .label("not a type parameter of this template"),
                );
                return Vec::new();
            };
            b.ifaces
                .iter()
                .filter(|x| x.func.is_none())
                .filter_map(|x| iface(x, diags))
                .map(|i| (p, i))
                .collect()
        };
        for b in wheres {
            let got = bound(b, diags);
            all.extend(got);
        }
        let mut per_method = Vec::new();
        for m in &methods {
            let mut mine = Vec::new();
            for b in m.iter() {
                mine.extend(bound(b, diags));
            }
            per_method.push(mine);
        }
        // `struct Pair<T> : Show if T: Show`: the functions the interface
        // requires exist only where the condition holds.
        if let ast::Item::Struct(sd) = &prog.modules[mi].ast.items[ii] {
            for d in sd.ifaces.iter().filter(|d| !d.cond.is_empty()) {
                let name = match &d.module {
                    Some(m) => format!("{m}.{}", d.name),
                    None => d.name.clone(),
                };
                let quiet = &mut Diags::default();
                let Some(declared) = resolve_iface(sigs, mi, &name, d.span, quiet) else {
                    continue;
                };
                let mut cond = Vec::new();
                for b in &d.cond {
                    if let Some(p) = param_of(&b.param) {
                        for x in &b.ifaces {
                            if let Some(i) = iface(x, &mut Diags::default()) {
                                cond.push((p, i));
                            }
                        }
                    }
                }
                for (fi, f) in sd.fns.iter().enumerate() {
                    let fns = &sigs.ifaces[declared].fns;
                    if fns.iter().any(|x| x.name == f.name) {
                        per_method[fi].extend(cond.iter().copied());
                    }
                }
            }
        }
        // The functions a parameter must be, as in `F: bool fn(T)`.
        let mut funcs: Vec<(usize, &ast::TypeExpr)> = Vec::new();
        for (pi, g) in generics.iter().enumerate() {
            funcs.extend(
                g.bounds
                    .iter()
                    .filter_map(|b| Some((pi, b.func.as_deref()?))),
            );
        }
        for b in wheres {
            if let Some(p) = param_of(&b.param) {
                funcs.extend(
                    b.ifaces
                        .iter()
                        .filter_map(|x| Some((p, x.func.as_deref()?))),
                );
            }
        }
        for b in methods.iter().flat_map(|m| m.iter()) {
            if let Some(x) = b.ifaces.iter().find(|x| x.func.is_some()) {
                diags.push(
                    Diagnostic::new(
                        "E0201",
                        x.span,
                        "a function type bounds a parameter where the parameter is declared",
                    )
                    .label("not in the `where` of one function"),
                );
            }
        }
        if !funcs.is_empty() {
            let args: Vec<GenArg> = abstract_args(&sigs.templates[t], t);
            let env = template_env(&sigs.templates[t], t, &args);
            for (p, te) in funcs {
                let ty = resolve_type(sigs, mi, None, &env, te, false, diags);
                if let Ty::Fn(f) = ty {
                    sigs.templates[t].params[p].func = Some(*f);
                }
            }
        }
        for &(p, i) in &all {
            if !sigs.templates[t].params[p].bounds.contains(&i) {
                sigs.templates[t].params[p].bounds.push(i);
            }
        }
        // The functions of every interface a parameter may be bound by in
        // some body of the template.
        let mut every = all.clone();
        every.extend(per_method.iter().flatten().copied());
        sigs.templates[t].method_bounds = per_method;
        for (p, i) in every {
            let key = (t, p);
            for f in sigs.iface_fns(i).to_vec() {
                if sigs
                    .param_fns
                    .get(&key)
                    .is_some_and(|m| m.contains_key(&f.name))
                {
                    continue;
                }
                let me = Ty::Param(t, p);
                sigs.fns.push(FnInfo {
                    module: mi,
                    name: f.name.clone(),
                    is_pub: true,
                    span: sigs.templates[t].params[p].span,
                    decl: Span::default(),
                    params: f
                        .params
                        .iter()
                        .map(|x| ParamInfo {
                            ty: crate::ifaces::subst_self(&x.ty, i, &me),
                            ..x.clone()
                        })
                        .collect(),
                    ret: crate::ifaces::subst_self(&f.ret, i, &me),
                    c_name: String::new(),
                    owner: Some(me),
                    contract: Vec::new(),
                    test: None,
                    c: None,
                    export: None,
                    is_unsafe: false,
                    inline: false,
                    no_traps: false,
                    inst: None,
                    iface: Some(i),
                    unmet: None,
                    from_decl: None,
                    from: None,
                });
                let fid = sigs.fns.len() - 1;
                sigs.param_fns
                    .entry(key)
                    .or_default()
                    .insert(f.name.clone(), fid);
            }
        }
    }
}

/// A place for each function of the `extend`s, by module and item.
pub(super) fn reserve_extends(
    sigs: &mut Sigs,
    prog: &Program,
) -> HashMap<(usize, usize), Vec<usize>> {
    let mut out = HashMap::new();
    for (mi, m) in prog.modules.iter().enumerate() {
        for (ii, item) in m.ast.items.iter().enumerate() {
            let ast::Item::Extend(decl) = item else {
                continue;
            };
            let ids = decl.fns.iter().map(|f| {
                sigs.fns.push(FnInfo {
                    module: mi,
                    name: f.name.clone(),
                    is_pub: true,
                    span: f.name_span,
                    decl: f.ret.span,
                    params: Vec::new(),
                    ret: Ty::Error,
                    c_name: String::new(),
                    owner: None,
                    contract: Vec::new(),
                    test: None,
                    c: None,
                    export: None,
                    is_unsafe: f.is_unsafe,
                    inline: in_caller(&f.attrs, &prog.modules[mi].key),
                    no_traps: never_traps(&f.attrs),
                    inst: None,
                    iface: None,
                    unmet: None,
                    from_decl: None,
                    from: None,
                });
                sigs.fns.len() - 1
            });
            out.insert((mi, ii), ids.collect());
        }
    }
    out
}

/// The interface `base`, with its arguments, that the struct of `ty` declares
/// itself.
pub(super) fn declares(sigs: &Sigs, prog: &Program, ty: &Ty, base: usize) -> Option<usize> {
    let Ty::Struct(s) = ty else { return None };
    let info = &sigs.structs[s.0];
    let env = info.inst.map(|i| {
        let inst = &sigs.instances[i];
        template_env(&sigs.templates[inst.template], inst.template, &inst.args)
    });
    let items = &prog.modules.get(info.module)?.ast.items;
    let sd = items.iter().find_map(|i| match i {
        ast::Item::Struct(sd) if sd.name_span == info.span => Some(sd),
        _ => None,
    })?;
    let env = env.unwrap_or_default();
    let all = decl_ifaces(sigs, info.module, &env, sd, &mut Diags::default());
    all.into_iter()
        .map(|d| d.iface)
        .find(|&i| sigs.iface_parts(i).0 == base)
}

/// The bounds of the parameters in the bodies of the instances, now that
/// they are known: those of the template, and of the `where` of the method.
pub(super) fn instance_bounds(sigs: &mut Sigs) {
    for k in 0..sigs.inst_fns.len() {
        let f = &sigs.inst_fns[k];
        let Some(t) = f.env.template else { continue };
        let info = &sigs.templates[t];
        let mut bounds: Vec<Vec<usize>> = info.params.iter().map(|p| p.bounds.clone()).collect();
        let own = f.method.and_then(|m| info.method_bounds.get(m));
        for &(p, need) in own.into_iter().flatten() {
            if let Some(b) = bounds.get_mut(p) {
                b.push(need);
            }
        }
        sigs.inst_fns[k].env.bounds = bounds;
    }
}

/// The `extend` declarations: in the module of the interface or of the type
/// (E0706), once per type and interface, with a function for each of theirs.
pub(super) fn collect_extends(
    sigs: &mut Sigs,
    prog: &Program,
    reserved: &HashMap<(usize, usize), Vec<usize>>,
    diags: &mut Diags,
) {
    for (mi, m) in prog.modules.iter().enumerate() {
        for (ii, item) in m.ast.items.iter().enumerate() {
            let ast::Item::Extend(decl) = item else {
                continue;
            };
            let ids = &reserved[&(mi, ii)];
            let ty = resolve_type(sigs, mi, None, &Env::default(), &decl.ty, false, diags);
            let name = match &decl.iface.module {
                Some(md) => format!("{md}.{}", decl.iface.name),
                None => decl.iface.name.clone(),
            };
            let named = Named {
                name: &name,
                args: &decl.iface.args,
                span: decl.iface.span,
            };
            let env = Env::default();
            let Some(iface) = named_iface(sigs, mi, Some(&ty), &env, &named, diags) else {
                continue;
            };
            if ty.is_error() {
                continue;
            }
            // Whether a value is a resource is read where the type is.
            use crate::ifaces::Core;
            if matches!(sigs.ifaces[iface].core, Some(Core::Drop | Core::Linear)) {
                let iname = sigs.iface_name(iface);
                diags.push(
                    Diagnostic::new(
                        "E0704",
                        decl.iface.span,
                        format!("an `extend` cannot give `{iname}` to a type"),
                    )
                    .label(format!("`{iname}` changes what a value of the type is"))
                    .help(format!("declare it on the struct: `struct Name : {iname}`")),
                );
                continue;
            }
            let own_iface = sigs.ifaces[iface].module == Some(mi);
            let own_type = sigs.module_of(&ty) == Some(mi);
            if !own_iface && !own_type {
                diags.push(
                    Diagnostic::new(
                        "E0706",
                        decl.span,
                        format!(
                            "`extend {} : {}` is outside the module of `{}` and of `{}`",
                            sigs.type_name(&ty),
                            sigs.iface_name(iface),
                            sigs.type_name(&ty),
                            sigs.iface_name(iface)
                        ),
                    )
                    .label("a third module cannot give a type an interface")
                    .help("write it next to the interface or next to the type"),
                );
                continue;
            }
            let base = sigs.iface_parts(iface).0;
            let mut before = sigs.extends.iter().filter(|x| x.ty == ty).map(|x| x.iface);
            let first = before
                .find(|&i| sigs.iface_parts(i).0 == base)
                .or_else(|| declares(sigs, prog, &ty, base));
            if let Some(first) = first.filter(|&i| i != iface) {
                diags.push(already_is(sigs, &ty, first, decl.iface.span));
                continue;
            }
            if first.is_some() {
                diags.push(
                    Diagnostic::new(
                        "E0102",
                        decl.iface.span,
                        format!(
                            "`{}` is already a `{}`",
                            sigs.type_name(&ty),
                            sigs.iface_name(iface)
                        ),
                    )
                    .label("a second implementation")
                    .help("a type is an interface in one way only (Chapter 18)"),
                );
                continue;
            }
            let base: String = sigs
                .type_name(&ty)
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            let mut fns = HashMap::new();
            for (f, &id) in decl.fns.iter().zip(ids) {
                if fns.contains_key(&f.name) {
                    diags.error(
                        "E0102",
                        f.name_span,
                        format!("`{}` is declared twice here", f.name),
                    );
                    continue;
                }
                sigs.fns[id] = FnInfo {
                    module: mi,
                    name: f.name.clone(),
                    is_pub: true,
                    span: f.name_span,
                    decl: f.ret.span,
                    params: Vec::new(),
                    ret: Ty::Void,
                    c_name: format!(
                        "{}_x{}_{base}_{}_{}",
                        m.c_prefix,
                        sigs.extends.len(),
                        sigs.ifaces[iface].name,
                        f.name
                    ),
                    owner: Some(ty.clone()),
                    contract: f.contract.iter().map(|c| c.span).collect(),
                    test: None,
                    c: None,
                    export: None,
                    is_unsafe: f.is_unsafe,
                    inline: in_caller(&f.attrs, &prog.modules[mi].key),
                    no_traps: never_traps(&f.attrs),
                    inst: None,
                    iface: None,
                    unmet: None,
                    from_decl: None,
                    from: None,
                };
                fns.insert(f.name.clone(), id);
            }
            sigs.extends.push(crate::ifaces::ExtendInfo {
                module: mi,
                item: ii,
                ty,
                iface,
                span: decl.iface.span,
                fns,
            });
        }
    }
}

pub(super) fn make_instance(
    sigs: &mut Sigs,
    prog: &Program,
    t: usize,
    args: Vec<GenArg>,
    is_abstract: bool,
) {
    let tinfo = sigs.templates[t].clone();
    let inst = sigs.instances.len();
    let env = template_env(&tinfo, t, &args);
    let shown = format!("{}<{}>", plain_name(&tinfo.name), args_text(sigs, &args));
    let c_name = if is_abstract {
        format!("{}_T", tinfo.c_base)
    } else {
        format!("{}_{}", tinfo.c_base, mangle_args(sigs, &args))
    };
    // A name the program already uses, as a struct `Pair_u8_u8` next to
    // `Pair<u8, u8>`, gets the number of the instance until it is free.
    let taken = |name: &str| {
        let method = |f: &FnInfo| {
            f.c_name.len() > name.len()
                && f.c_name.starts_with(name)
                && f.c_name.as_bytes()[name.len()] == b'_'
        };
        sigs.structs.iter().any(|x| x.c_name == name)
            || sigs.enums.iter().any(|x| x.c_name == name)
            || sigs
                .fns
                .iter()
                .any(|f| f.c_name == name || (f.inst.is_none() && method(f)))
    };
    let mut c_name = c_name;
    while taken(&c_name) {
        c_name = format!("{c_name}_{inst}");
    }
    let mut instance = Instance {
        template: t,
        args: args.clone(),
        sid: None,
        fid: None,
        is_abstract,
        asked: None,
        dependent: args.iter().any(|a| match a {
            GenArg::Ty(t) => depends(sigs, t),
            GenArg::Val(v) => v.is_none(),
        }),
    };
    match &prog.modules[tinfo.module].ast.items[tinfo.item] {
        ast::Item::Struct(sd) => {
            let sid = StructId(sigs.structs.len());
            let mut fns = HashMap::new();
            for (fi, f) in sd.fns.iter().enumerate() {
                if fns.contains_key(&f.name) {
                    continue;
                }
                sigs.fns.push(FnInfo {
                    module: tinfo.module,
                    name: f.name.clone(),
                    is_pub: f.is_pub,
                    span: f.name_span,
                    decl: f.ret.span,
                    params: Vec::new(),
                    ret: Ty::Void,
                    c_name: format!("{c_name}_{}", f.name),
                    owner: Some(Ty::Struct(sid)),
                    contract: f.contract.iter().map(|c| c.span).collect(),
                    test: None,
                    c: None,
                    export: None,
                    is_unsafe: f.is_unsafe,
                    inline: in_caller(&f.attrs, &prog.modules[tinfo.module].key),
                    no_traps: never_traps(&f.attrs),
                    inst: Some(inst),
                    iface: None,
                    unmet: None,
                    from_decl: None,
                    from: None,
                });
                let fid = sigs.fns.len() - 1;
                fns.insert(f.name.clone(), fid);
                sigs.inst_fns.push(InstFn {
                    fn_id: fid,
                    module: tinfo.module,
                    item: tinfo.item,
                    method: Some(fi),
                    env: env.clone(),
                    is_abstract,
                });
            }
            sigs.structs.push(StructInfo {
                module: tinfo.module,
                name: shown,
                is_pub: sd.is_pub,
                span: sd.name_span,
                fields: Vec::new(),
                c_name,
                fns,
                zero: names(sd, "Zero"),
                drops: names(sd, "Drop"),
                linear: names(sd, "Linear"),
                is_ref: sd.is_ref,
                inst: Some(inst),
                ifaces: Vec::new(),
                sequence: None,
                text: false,
                walk_only: false,
                holes: None,
                lanes: false,
                release: None,
                closure: None,
                kept: sigs.kept_args(t, &args),
                pool: false,
                handle: sigs.pointer_template(t).is_some(),
                inner: false,
                lender: None,
                own_blocks: false,
                form: Form::of(sd),
                c: None,
            });
            instance.sid = Some(sid);
        }
        ast::Item::Fn(f) => {
            sigs.fns.push(FnInfo {
                module: tinfo.module,
                name: plain_name(&f.name).to_string(),
                is_pub: f.is_pub,
                span: f.name_span,
                decl: f.ret.span,
                params: Vec::new(),
                ret: Ty::Void,
                c_name,
                owner: None,
                contract: f.contract.iter().map(|c| c.span).collect(),
                test: None,
                c: None,
                export: None,
                is_unsafe: f.is_unsafe,
                inline: in_caller(&f.attrs, &prog.modules[tinfo.module].key),
                no_traps: never_traps(&f.attrs),
                inst: Some(inst),
                iface: None,
                unmet: None,
                from_decl: None,
                from: None,
            });
            let fid = sigs.fns.len() - 1;
            sigs.inst_fns.push(InstFn {
                fn_id: fid,
                module: tinfo.module,
                item: tinfo.item,
                method: None,
                env,
                is_abstract,
            });
            instance.fid = Some(fid);
        }
        _ => return,
    }
    sigs.inst_index.insert((t, args), inst);
    sigs.instances.push(instance);
}

/// The fields of the struct instances and the signatures of the functions of
/// every instance, with the template's parameters replaced by its arguments.
pub(super) fn instance_signatures(
    sigs: &mut Sigs,
    prog: &Program,
    known: &Known,
    diags: &mut Diags,
) {
    for i in 0..sigs.instances.len() {
        let inst = sigs.instances[i].clone();
        let tinfo = sigs.templates[inst.template].clone();
        let env = template_env(&tinfo, inst.template, &inst.args);
        // Only the instance that checks the template on its own reports the
        // errors of its declarations; the others would repeat them.
        let mut scratch = Diags::default();
        let d: &mut Diags = if inst.is_abstract {
            diags
        } else {
            &mut scratch
        };
        instance_signature(sigs, prog, &inst, &tinfo, &env, d);
        if !inst.is_abstract {
            // What only a concrete instance shows, as a length that does
            // not fit, names the instance.
            let name = sigs.instance_name(i);
            // Of a type of the library, the place is where it was written,
            // as `Text<0>`.
            let library = sigs.modules[tinfo.module].key.starts_with("std.");
            let asked = known.asked.get(&(inst.template, inst.args.clone()));
            for mut e in scratch.list {
                if let (true, Some(at)) = (library, asked) {
                    e.span = *at;
                }
                diags.push(e.note(format!("in the instance `{name}`")));
            }
        }
    }
}

pub(super) fn instance_signature(
    sigs: &mut Sigs,
    prog: &Program,
    inst: &Instance,
    tinfo: &TemplateInfo,
    env: &Env,
    d: &mut Diags,
) {
    {
        let mi = tinfo.module;
        let env = env.clone();
        match &prog.modules[mi].ast.items[tinfo.item] {
            ast::Item::Struct(sd) => {
                let Some(sid) = inst.sid else { return };
                let owner = Ty::Struct(sid);
                let mut fields: Vec<FieldInfo> = Vec::new();
                for f in &sd.fields {
                    let info = field_info(sigs, mi, Some(&owner), &env, f, d);
                    if fields.iter().any(|x| x.name == f.name) {
                        d.error(
                            "E0102",
                            f.span,
                            format!("field `{}` is declared twice", f.name),
                        );
                    }
                    fields.push(info);
                }
                let attrs = struct_attrs(sigs, mi, sd, &fields, d);
                attrs.keep_in(&mut sigs.structs[sid.0]);
                sigs.structs[sid.0].fields = fields;
                for f in &sd.fns {
                    let Some(&fid) = sigs.structs[sid.0].fns.get(&f.name) else {
                        continue;
                    };
                    if sigs.fns[fid].span != f.name_span {
                        continue;
                    }
                    let (params, ret) = fn_signature(sigs, mi, Some(&owner), &env, f, d);
                    sigs.fns[fid].params = params;
                    sigs.fns[fid].from_decl = f.from.clone();
                    sigs.fns[fid].ret = ret;
                }
            }
            ast::Item::Fn(f) => {
                let Some(fid) = inst.fid else { return };
                let owner = owner_type(sigs, tinfo, &inst.args);
                let (params, ret) = fn_signature(sigs, mi, owner.as_ref(), &env, f, d);
                sigs.fns[fid].owner = owner;
                sigs.fns[fid].params = params;
                sigs.fns[fid].from_decl = f.from.clone();
                sigs.fns[fid].ret = ret;
            }
            _ => {}
        }
    }
}

/// What `Self` is in a function written in an interface or a struct that is
/// a template of its own, for these arguments.
pub(super) fn owner_type(sigs: &Sigs, tinfo: &TemplateInfo, args: &[GenArg]) -> Option<Ty> {
    match tinfo.owner.as_ref()? {
        ast::Owner::Given(_) => match args.first()? {
            GenArg::Ty(t) => Some(t.clone()),
            GenArg::Val(_) => None,
        },
        ast::Owner::Method(name, n) => match sigs.modules[tinfo.module].items.get(name)? {
            ItemRef::Struct(s) => Some(Ty::Struct(*s)),
            ItemRef::Enum(e) => Some(Ty::Enum(*e)),
            ItemRef::Template(t) => {
                let i = sigs.instance(*t, args.get(..*n)?, tinfo.span)?;
                Some(Ty::Struct(sigs.instances[i].sid?))
            }
            _ => None,
        },
    }
}

/// The arguments of an instance as the book writes them: `u8, 4`.
pub fn args_text(sigs: &Sigs, args: &[GenArg]) -> String {
    args.iter()
        .map(|a| match a {
            GenArg::Ty(t) => sigs.type_name(t),
            GenArg::Val(Some(v)) => v.to_string(),
            GenArg::Val(None) => "?".into(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The arguments of an instance in a C name: `u8_4`.
pub(super) fn mangle_args(sigs: &Sigs, args: &[GenArg]) -> String {
    fn ty(sigs: &Sigs, t: &Ty) -> String {
        match t {
            Ty::Int(i) => i.name().into(),
            Ty::Float(crate::types::FloatTy::F32) => "f32".into(),
            Ty::Float(crate::types::FloatTy::F64) => "f64".into(),
            Ty::Bool => "bool".into(),
            Ty::Rune => "rune".into(),
            Ty::Void => "void".into(),
            Ty::Struct(s) => sigs.structs[s.0].c_name.clone(),
            Ty::Enum(e) => sigs.enums[e.0].c_name.clone(),
            Ty::Ranged(r) => sigs.ranges[r.0].name.clone(),
            Ty::File => "File".into(),
            Ty::Array(t, n) => format!("A{n}{}", ty(sigs, t)),
            Ty::Slice(_, View::Text) => "str".into(),
            Ty::Slice(t, v) => {
                let m = if *v == View::Mut { "m" } else { "" };
                format!("S{m}{}", ty(sigs, t))
            }
            Ty::Opt(t) => format!("O{}", ty(sigs, t)),
            Ty::Ref(t, m) => format!("F{}{}", if *m { "m" } else { "" }, ty(sigs, t)),
            Ty::Res(t, e) => format!("R{}E{}", ty(sigs, t), ty(sigs, e)),
            Ty::Param(_, i) => format!("P{i}"),
            Ty::Dyn(i, m) => format!("D{}{}", if *m { "m" } else { "" }, sigs.iface_c(*i)),
            Ty::Fn(f) => {
                let ps: String = f
                    .params
                    .iter()
                    .map(|(m, t)| {
                        let m = match m {
                            ParamMode::Value => "",
                            ParamMode::Ref => "r",
                            ParamMode::ConstRef => "c",
                        };
                        format!("_{m}{}", ty(sigs, t))
                    })
                    .collect();
                format!("fn{}{ps}_{}", f.params.len(), ty(sigs, &f.ret))
            }
            Ty::Error => "err".into(),
        }
    }
    args.iter()
        .map(|a| match a {
            GenArg::Ty(t) => ty(sigs, t),
            GenArg::Val(Some(v)) if *v < 0 => format!("m{}", -v),
            GenArg::Val(Some(v)) => v.to_string(),
            GenArg::Val(None) => "V".into(),
        })
        .collect::<Vec<_>>()
        .join("_")
}
