//! Calls through an address: the tables of `dyn` and the functions held as values.

use super::*;

/// The parameters of a function of an interface as reached through a table:
/// the value as `void *`, then the others as written.
pub(super) fn thunk_params(sigs: &Sigs, g: &crate::ifaces::IfaceFn) -> String {
    let first = if g.params[0].mode == ParamMode::Ref {
        "void *self"
    } else {
        "const void *self"
    };
    let mut ps = vec![first.to_string()];
    ps.extend(
        g.params[1..]
            .iter()
            .map(|p| param_c(sigs, p, &c_ident(&p.name))),
    );
    ps.join(", ")
}

/// The table of the functions of interface `i` for type `ty`.
pub(super) fn vtable_name(sigs: &Sigs, ty: &Ty, i: usize) -> String {
    format!("grz_vt_{}__{}", sigs.iface_c(i), mangle(sigs, ty))
}

/// One table per (type, interface) a program turns into a `dyn`, each entry
/// a small function that gives the value its own type back.
pub(super) fn vtables(sigs: &Sigs, fns: &[TFn]) -> String {
    let mut seen: Vec<(Ty, usize)> = Vec::new();
    for f in fns {
        for u in &f.dyn_uses {
            if !seen.contains(u) {
                seen.push(u.clone());
            }
        }
    }
    let mut out = String::new();
    for (ty, i) in &seen {
        let ct = c_type(sigs, ty);
        let table = vtable_name(sigs, ty, *i);
        let mut entries = Vec::new();
        for g in sigs.table_fns(*i) {
            let thunk = format!(
                "grz_th_{}__{}_{}",
                sigs.iface_c(*i),
                mangle(sigs, ty),
                g.name
            );
            let konst = if g.params[0].mode == ParamMode::Ref {
                ""
            } else {
                "const "
            };
            let me = format!("(({konst}{ct} *)self)");
            let rest: Vec<String> = g.params[1..].iter().map(|p| c_ident(&p.name)).collect();
            let body = match sigs.table_fn(ty, *i, g) {
                Some(m) => {
                    let mine = &sigs.fns[m].params[0];
                    let mut args = vec![if mine.by_pointer() {
                        me
                    } else {
                        format!("(*{me})")
                    }];
                    args.extend(rest);
                    let call = format!("{}({})", sigs.fns[m].c_name, args.join(", "));
                    if g.ret == Ty::Void {
                        format!("{call};")
                    } else {
                        format!("return {call};")
                    }
                }
                // `Show` on a value the language writes by itself.
                None => format!("(void)out; {}", print_call(sigs, ty, &format!("(*{me})"))),
            };
            let _ = writeln!(
                out,
                "static inline {} {thunk}({}) {{ {body} }}",
                c_type(sigs, &g.ret),
                thunk_params(sigs, g)
            );
            entries.push(thunk);
        }
        // An allocator of the library gives blocks the collections can
        // trust; the blocks of one the program writes are checked (R11).
        if sigs.is_mem_allocator(*i) {
            let std = matches!(ty, Ty::Struct(s)
                if crate::modules::is_std(&sigs.modules[sigs.structs[s.0].module].key));
            entries.push(if std { "true" } else { "false" }.to_string());
        }
        let _ = writeln!(
            out,
            "static const struct grz_vt_{} {table} = {{ {} }};",
            sigs.iface_c(*i),
            entries.join(", ")
        );
    }
    out
}

/// The function a `fn` calls for the closure `id`.
pub(super) fn fn_thunk(sigs: &Sigs, id: usize) -> String {
    format!("{}_call", sigs.structs[id].c_name)
}

/// What a closure passes its function for each thing it captured, from the
/// closure itself.
pub(super) fn captures(sigs: &Sigs, id: usize, me: &str) -> Vec<String> {
    let arg = |f: &crate::sigs::FieldInfo| {
        let n = c_ident(&f.name);
        match f.ty {
            Ty::Ref(..) => format!("{me}.{n}"),
            _ => format!("&{me}.{n}"),
        }
    };
    sigs.structs[id].fields.iter().map(arg).collect()
}

/// One function per closure, or function given by its name, that a program
/// turns into a `fn`.
pub(super) fn fn_thunks(sigs: &Sigs, fns: &[TFn]) -> String {
    fn constant(v: &ConstVal, out: &mut Vec<usize>) {
        match v {
            ConstVal::Fn(id) => out.push(*id),
            ConstVal::Array(items) => items.iter().for_each(|x| constant(x, out)),
            ConstVal::Struct(items) => items.iter().flatten().for_each(|x| constant(x, out)),
            _ => {}
        }
    }
    let mut ids: Vec<usize> = Vec::new();
    for f in fns {
        for u in &f.fn_uses {
            if let Ty::Struct(s) = u {
                ids.push(s.0);
            }
        }
    }
    sigs.consts
        .iter()
        .for_each(|c| constant(&c.value, &mut ids));
    ids.sort_unstable();
    ids.dedup();
    let mut out = String::new();
    for id in ids {
        let info = &sigs.structs[id];
        let Some(c) = &info.closure else { continue };
        let me = format!("(*({} *)env)", info.c_name);
        let mut args = captures(sigs, id, &me);
        args.extend((0..c.sig.params.len()).map(|k| format!("a{k}")));
        let call = format!("{}({})", sigs.fns[c.f].c_name, args.join(", "));
        let body = match (&c.sig.ret, info.fields.is_empty()) {
            (Ty::Void, true) => format!("(void)env; {call};"),
            (Ty::Void, false) => format!("{call};"),
            (_, true) => format!("(void)env; return {call};"),
            (_, false) => format!("return {call};"),
        };
        let _ = writeln!(
            out,
            "static inline {} {}({}) {{ {body} }}",
            c_type(sigs, &c.sig.ret),
            fn_thunk(sigs, id),
            fn_params(sigs, &c.sig)
        );
        // For a `Closure<F, N>`, which does not know what it carries.
        if sigs.is_resource(&Ty::Struct(crate::types::StructId(id))) {
            let _ = writeln!(
                out,
                "static inline void {0}_end(void *env) {{ grz_drop_{0}(({0} *)env); }}",
                info.c_name
            );
        }
    }
    out
}
