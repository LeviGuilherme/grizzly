//! The values of each type: zeros, constants, optionals, patterns, equality and hash.

use super::*;

/// The statements that turn the all-zero bytes at `lv` into the zero value
/// of the type, when the two differ: an enum whose first variant is not 0.
pub(super) fn zero_fix(sigs: &Sigs, ty: &Ty, lv: &str, out: &mut Vec<String>) {
    match ty {
        Ty::Enum(e) => {
            let info = &sigs.enums[e.0];
            let first = info.variants.first().map_or(0, |v| v.value);
            if first != 0 {
                let tag = int_lit(info.tag_ty(), first);
                if info.has_data() {
                    out.push(format!("{lv}.tag = {tag};"));
                } else {
                    out.push(format!("{lv} = {tag};"));
                }
            }
        }
        Ty::Struct(s) => {
            for f in &sigs.structs[s.0].fields {
                zero_fix(sigs, &f.ty, &format!("{lv}.{}", c_ident(&f.name)), out);
            }
        }
        Ty::Array(elem, n) => {
            let mut inner = Vec::new();
            zero_fix(sigs, elem, &format!("{lv}.data[i]"), &mut inner);
            if !inner.is_empty() {
                out.push(format!(
                    "for (size_t i = 0; i < {n}; i++) {{ {} }}",
                    inner.join(" ")
                ));
            }
        }
        _ => {}
    }
}

/// Whether a type is the handle of a pool. No handle is made of zeros, since
/// the uses of a place are counted from one, so its optional is the handle
/// itself, with zeros for `none`.
pub(super) fn is_handle(sigs: &Sigs, ty: &Ty) -> bool {
    matches!(ty, Ty::Struct(s) if sigs.structs[s.0].handle)
}

/// The C name of the field of a handle with its place and its use.
pub(super) fn handle_bits(sigs: &Sigs, ty: &Ty) -> String {
    let Ty::Struct(s) = ty else {
        unreachable!("a handle is a struct")
    };
    c_ident(&sigs.structs[s.0].fields[0].name)
}

/// The C of an optional with a value.
pub(super) fn some_value(sigs: &Sigs, inner: &Ty, opt: &str, v: &str) -> String {
    match is_handle(sigs, inner) {
        true => format!("(({opt}){{ .value = {v} }})"),
        false => format!("(({opt}){{ .some = true, .value = {v} }})"),
    }
}

/// Pure C tests and accesses for the patterns of the optionals.
pub(super) fn opt_test(sigs: &Sigs, ty: &Ty, v: &str, some: bool) -> String {
    match ty {
        // `none` of a reference to one value is the null address.
        Ty::Opt(t) if matches!(**t, Ty::Ref(..)) => {
            if some {
                format!("{v} != NULL")
            } else {
                format!("{v} == NULL")
            }
        }
        Ty::Opt(t) if t.is_slice() => {
            if some {
                format!("{v}.ptr != NULL")
            } else {
                format!("{v}.ptr == NULL")
            }
        }
        Ty::Opt(t) if is_handle(sigs, t) => {
            let sign = if some { "!=" } else { "==" };
            format!("{v}.value.{} {sign} 0", handle_bits(sigs, t))
        }
        _ => {
            if some {
                format!("{v}.some")
            } else {
                format!("!{v}.some")
            }
        }
    }
}

pub(super) fn opt_value(ty: &Ty, v: &str) -> String {
    match ty {
        Ty::Opt(t) if t.is_slice() || matches!(**t, Ty::Ref(..)) => v.to_string(),
        _ => format!("{v}.value"),
    }
}

/// A pure C condition that is true when the value at `v` matches `p`.
pub(super) fn pat_test(sigs: &Sigs, ty: &Ty, p: &TPat, v: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    match p {
        TPat::Wild | TPat::Bind(_) => {}
        TPat::Int(n) => {
            let lit = match ty {
                Ty::Int(it) => int_lit(*it, *n),
                _ => n.to_string(),
            };
            parts.push(format!("{v} == {lit}"));
        }
        TPat::Str(bytes) => parts.push(format!(
            "grz_eq_grz_sl_u8({v}, ((grz_sl_u8){{ (uint8_t *){}, {} }}))",
            c_string(bytes),
            bytes.len()
        )),
        TPat::Variant(e, i, subs) => {
            let info = &sigs.enums[e.0];
            let tag = int_lit(info.tag_ty(), info.variants[*i].value);
            if info.has_data() {
                parts.push(format!("{v}.tag == {tag}"));
                let vn = variant_c(&info.variants[*i].name);
                for (f, sp) in info.variants[*i].fields.iter().zip(subs) {
                    let t = pat_test(
                        sigs,
                        &f.ty,
                        sp,
                        &format!("{v}.as.{vn}.{}", c_ident(&f.name)),
                    );
                    if t != "1" {
                        parts.push(t);
                    }
                }
            } else {
                parts.push(format!("{v} == {tag}"));
            }
        }
        TPat::Some(inner) => {
            parts.push(opt_test(sigs, ty, v, true));
            if let Ty::Opt(t) = ty {
                let t = pat_test(sigs, t, inner, &opt_value(ty, v));
                if t != "1" {
                    parts.push(t);
                }
            }
        }
        TPat::None => parts.push(opt_test(sigs, ty, v, false)),
        TPat::Ok(inner) => {
            parts.push(format!("!{v}.is_err"));
            if let Ty::Res(t, _) = ty {
                if **t != Ty::Void {
                    let t = pat_test(sigs, t, inner, &format!("{v}.as.ok"));
                    if t != "1" {
                        parts.push(t);
                    }
                }
            }
        }
        TPat::Err(inner) => {
            parts.push(format!("{v}.is_err"));
            if let Ty::Res(_, e) = ty {
                let t = pat_test(sigs, e, inner, &format!("{v}.as.err"));
                if t != "1" {
                    parts.push(t);
                }
            }
        }
    }
    match parts.len() {
        0 => "1".into(),
        1 => parts.pop().unwrap_or_default(),
        _ => parts
            .iter()
            .map(|p| format!("({p})"))
            .collect::<Vec<_>>()
            .join(" && "),
    }
}

/// The variables a pattern declares, with the C expression of the part of
/// `v` each one takes.
pub(super) fn pat_binds(sigs: &Sigs, ty: &Ty, p: &TPat, v: &str, out: &mut Vec<(LocalId, String)>) {
    match p {
        TPat::Bind(id) => out.push((*id, v.to_string())),
        TPat::Variant(e, i, subs) => {
            let info = &sigs.enums[e.0];
            let vn = variant_c(&info.variants[*i].name);
            for (f, sp) in info.variants[*i].fields.iter().zip(subs) {
                pat_binds(
                    sigs,
                    &f.ty,
                    sp,
                    &format!("{v}.as.{vn}.{}", c_ident(&f.name)),
                    out,
                );
            }
        }
        TPat::Some(inner) => {
            if let Ty::Opt(t) = ty {
                pat_binds(sigs, t, inner, &opt_value(ty, v), out);
            }
        }
        TPat::Ok(inner) => {
            if let Ty::Res(t, _) = ty {
                pat_binds(sigs, t, inner, &format!("{v}.as.ok"), out);
            }
        }
        TPat::Err(inner) => {
            if let Ty::Res(_, e) = ty {
                pat_binds(sigs, e, inner, &format!("{v}.as.err"), out);
            }
        }
        _ => {}
    }
}

/// Whether a module constant is kept in memory (a struct, an array or a
/// `str`) rather than written where it is used.
pub(super) fn const_in_memory(sigs: &Sigs, c: usize) -> bool {
    sigs.consts[c].value.in_memory()
}

/// What goes before the C type of a module constant: in which memory it is.
pub(super) fn kept(global: bool, flash: bool) -> &'static str {
    match (global, flash) {
        (true, _) => "",
        (_, true) => "const GRZ_FLASH ",
        _ => "const ",
    }
}

/// The C initializer of a constant value of type `ty`.
pub(super) fn const_init(sigs: &Sigs, ty: &Ty, v: &ConstVal) -> String {
    match (v, ty) {
        (ConstVal::Int(i), Ty::Int(it)) => int_lit(*it, *i),
        (ConstVal::Int(i), _) => format!("{i}"),
        (ConstVal::Float(f), Ty::Float(ft)) => float_lit(*ft, *f),
        (ConstVal::Float(f), _) => format!("{f:?}"),
        (ConstVal::Bool(b), _) => (if *b { "true" } else { "false" }).into(),
        (ConstVal::Str(bytes), _) => {
            format!("{{ (uint8_t *){}, {} }}", c_string(bytes), bytes.len())
        }
        (ConstVal::Fn(id), _) => format!("{{ {}, NULL }}", fn_thunk(sigs, *id)),
        (ConstVal::Struct(fields), Ty::Struct(s)) => {
            let info = &sigs.structs[s.0];
            // What is not written is zero, but for an enum that starts at
            // another number.
            let parts: Vec<String> = info
                .fields
                .iter()
                .zip(fields)
                .filter_map(|(f, v)| {
                    let value = match v {
                        Some(ConstVal::Zero) | None => zero_const(sigs, &f.ty)?,
                        Some(v) => const_init(sigs, &f.ty, v),
                    };
                    Some(format!(".{} = {value}", c_ident(&f.name)))
                })
                .collect();
            match parts.is_empty() {
                true => "{0}".into(),
                false => format!("{{ {} }}", parts.join(", ")),
            }
        }
        (ConstVal::Array(items), Ty::Array(elem, _)) => {
            let parts: Vec<String> = items.iter().map(|v| const_init(sigs, elem, v)).collect();
            format!("{{ {{ {} }} }}", parts.join(", "))
        }
        (ConstVal::Slice(items), Ty::Slice(elem, _)) => {
            let mut parts: Vec<String> = items.iter().map(|v| const_init(sigs, elem, v)).collect();
            // The address of a slice that is there is never null.
            if parts.is_empty() {
                parts.push(zero_const(sigs, elem).unwrap_or_else(|| "{0}".into()));
            }
            let (t, n) = (c_type(sigs, elem), items.len());
            format!("{{ ({t}[]){{ {} }}, {n} }}", parts.join(", "))
        }
        (ConstVal::Enum(i, data), Ty::Enum(e)) => {
            let info = &sigs.enums[e.0];
            let of = &info.variants[*i];
            let tag = int_lit(info.tag_ty(), of.value);
            if !info.has_data() {
                return tag;
            }
            let parts: Vec<String> = of
                .fields
                .iter()
                .zip(data)
                .map(|(f, v)| format!(".{} = {}", c_ident(&f.name), const_init(sigs, &f.ty, v)))
                .collect();
            match parts.is_empty() {
                true => format!("{{ .tag = {tag} }}"),
                false => format!(
                    "{{ .tag = {tag}, .as.{} = {{ {} }} }}",
                    variant_c(&of.name),
                    parts.join(", ")
                ),
            }
        }
        (ConstVal::Some(v), Ty::Opt(t)) => {
            let value = const_init(sigs, t, v);
            match t.is_slice() {
                true => value,
                false if is_handle(sigs, t) => format!("{{ .value = {value} }}"),
                false => format!("{{ .some = true, .value = {value} }}"),
            }
        }
        (ConstVal::Ok(Some(v)), Ty::Res(t, _)) => {
            format!("{{ .as.ok = {} }}", const_init(sigs, t, v))
        }
        (ConstVal::Err(v), Ty::Res(_, e)) => {
            format!("{{ .is_err = true, .as.err = {} }}", const_init(sigs, e, v))
        }
        (ConstVal::Ok(None) | ConstVal::None, _) => "{0}".into(),
        _ => zero_const(sigs, ty).unwrap_or_else(|| zero_init(ty)),
    }
}

/// The initializer of `{}` for a type with an enum whose first variant is not
/// zero. `None` when every byte is zero.
pub(super) fn zero_const(sigs: &Sigs, ty: &Ty) -> Option<String> {
    match ty {
        Ty::Enum(e) => {
            let info = &sigs.enums[e.0];
            let first = info.variants.first().map_or(0, |v| v.value);
            let tag = int_lit(info.tag_ty(), first);
            (first != 0).then(|| match info.has_data() {
                true => format!("{{ .tag = {tag} }}"),
                false => tag,
            })
        }
        Ty::Struct(s) => {
            let fields = sigs.structs[s.0].fields.iter();
            let one = |f: &FieldInfo| {
                let value = zero_const(sigs, &f.ty)?;
                Some(format!(".{} = {value}", c_ident(&f.name)))
            };
            let parts: Vec<String> = fields.filter_map(one).collect();
            (!parts.is_empty()).then(|| format!("{{ {} }}", parts.join(", ")))
        }
        Ty::Array(t, n) => {
            let one = zero_const(sigs, t)?;
            let all = vec![one; *n as usize];
            Some(format!("{{ {{ {} }} }}", all.join(", ")))
        }
        _ => None,
    }
}

pub(super) fn zero_init(ty: &Ty) -> String {
    match ty {
        Ty::Struct(_)
        | Ty::Array(..)
        | Ty::Slice(..)
        | Ty::File
        | Ty::Opt(_)
        | Ty::Fn(_)
        | Ty::Dyn(..) => "{0}".into(),
        Ty::Bool => "false".into(),
        _ => "0".into(),
    }
}

/// The C expression that compares two values of the type (FR-038).
pub(super) fn eq_expr(sigs: &Sigs, ty: &Ty, a: &str, b: &str) -> String {
    match ty {
        Ty::Enum(e) if !sigs.enums[e.0].has_data() => format!("({a} == {b})"),
        Ty::Opt(t) if t.is_slice() => format!(
            "(({a}.ptr == NULL) == ({b}.ptr == NULL) && {})",
            eq_expr(sigs, t, a, b)
        ),
        // Two references to the same value.
        Ty::Dyn(..) => format!("({a}.self == {b}.self)"),
        Ty::Struct(_) | Ty::Array(..) | Ty::Slice(..) | Ty::Enum(_) | Ty::Opt(_) => {
            format!("grz_eq_{}({a}, {b})", c_type(sigs, ty))
        }
        _ => format!("({a} == {b})"),
    }
}

/// Whether `grz_eq_<type>` is written for the type: never for a resource,
/// nor for a value that holds a view of resources, which no program can
/// compare either.
pub(super) fn has_c_eq(sigs: &Sigs, ty: &Ty) -> bool {
    fn walk(sigs: &Sigs, ty: &Ty, seen: &mut Vec<Ty>) -> bool {
        if sigs.is_resource(ty) {
            return false;
        }
        match ty {
            Ty::Fn(_) | Ty::Res(..) => false,
            Ty::Slice(t, _) | Ty::Array(t, _) | Ty::Opt(t) => walk(sigs, t, seen),
            // A type inside itself, through a slice, is looked at once.
            Ty::Struct(_) | Ty::Enum(_) if seen.contains(ty) => true,
            Ty::Struct(s) => {
                seen.push(ty.clone());
                let mut fields = sigs.structs[s.0].fields.iter();
                sigs.own_eq(ty).is_some() || fields.all(|f| walk(sigs, &f.ty, seen))
            }
            Ty::Enum(e) => {
                seen.push(ty.clone());
                let mut fields = sigs.enums[e.0].variants.iter().flat_map(|v| &v.fields);
                fields.all(|f| walk(sigs, &f.ty, seen))
            }
            _ => true,
        }
    }
    walk(sigs, ty, &mut Vec::new())
}

/// The bytes and the count of the text `v`, as C places, when `ty` is one of
/// the two forms of `Text`.
pub(super) fn text_parts(sigs: &Sigs, ty: &Ty, v: &str) -> Option<(String, String)> {
    let Ty::Struct(s) = ty else { return None };
    let info = &sigs.structs[s.0];
    let (d, c) = info.sequence.filter(|_| info.text)?;
    let bytes = match info.fields[d].ty {
        Ty::Array(..) => "data",
        _ => "ptr",
    };
    let (d, c) = (c_ident(&info.fields[d].name), c_ident(&info.fields[c].name));
    Some((format!("{v}.{d}.{bytes}"), format!("{v}.{c}")))
}

/// The hash of the value `v` of type `ty`, as a C expression.
pub(super) fn hash_expr(sigs: &Sigs, ty: &Ty, v: &str) -> String {
    if let Some(f) = sigs.method_of(ty, "hash") {
        let ct = c_type(sigs, ty);
        return format!("{}(&(({ct}[1]){{{v}}})[0])", sigs.fns[f].c_name);
    }
    match ty {
        Ty::Slice(..) => format!("grz_hash_bytes({v}.ptr, {v}.len * sizeof *{v}.ptr)"),
        Ty::Struct(_) | Ty::Array(..) | Ty::Opt(_) => {
            format!("grz_hash_{}({v})", c_type(sigs, ty))
        }
        Ty::Enum(e) if sigs.enums[e.0].has_data() => format!("grz_hash_{}({v})", c_type(sigs, ty)),
        Ty::Int(_) | Ty::Ranged(_) | Ty::Bool | Ty::Rune | Ty::Enum(_) => {
            format!("grz_hash_int((uint64_t)({v}))")
        }
        _ => {
            let ct = c_type(sigs, ty);
            format!("grz_hash_bytes(&(({ct}[1]){{{v}}})[0], sizeof({ct}))")
        }
    }
}

/// The hash functions of the structs, arrays and optionals whose `hash`
/// the program asks, each after those of its parts.
pub(super) fn hash_fns(sigs: &Sigs, fns: &[TFn]) -> String {
    fn one(sigs: &Sigs, ty: &Ty, done: &mut HashSet<String>, out: &mut String) {
        if sigs.method_of(ty, "hash").is_some() {
            return;
        }
        let name = c_type(sigs, ty);
        let parts: Vec<(Ty, String)> = match ty {
            Ty::Struct(s) => sigs.structs[s.0]
                .fields
                .iter()
                .map(|f| (f.ty.clone(), format!("v.{}", c_ident(&f.name))))
                .collect(),
            Ty::Array(t, _) => vec![((**t).clone(), String::new())],
            Ty::Opt(t) => vec![((**t).clone(), String::new())],
            // The tag, then the fields of the variant it names.
            Ty::Enum(e) if sigs.enums[e.0].has_data() => sigs.enums[e.0]
                .variants
                .iter()
                .flat_map(|v| {
                    v.fields.iter().map(|f| {
                        (
                            f.ty.clone(),
                            format!("v.as.{}.{}", variant_c(&v.name), c_ident(&f.name)),
                        )
                    })
                })
                .collect(),
            _ => return,
        };
        if !done.insert(name.clone()) {
            return;
        }
        for (t, _) in &parts {
            one(sigs, t, done, out);
        }
        let body = match ty {
            _ if text_parts(sigs, ty, "v").is_some() => {
                let (p, n) = text_parts(sigs, ty, "v").unwrap_or_default();
                format!("h = grz_hash_bytes({p}, {n});")
            }
            Ty::Struct(_) => parts
                .iter()
                .map(|(t, v)| format!("h = grz_hash_mix(h, {});", hash_expr(sigs, t, v)))
                .collect::<Vec<_>>()
                .join(" "),
            Ty::Array(t, n) => format!(
                "for (size_t i = 0; i < {n}; i++) h = grz_hash_mix(h, {});",
                hash_expr(sigs, t, "v.data[i]")
            ),
            Ty::Enum(e) => {
                let info = &sigs.enums[e.0];
                let mut cases = String::new();
                for v in &info.variants {
                    let body: Vec<String> = v
                        .fields
                        .iter()
                        .map(|f| {
                            let place = format!("v.as.{}.{}", variant_c(&v.name), c_ident(&f.name));
                            format!("h = grz_hash_mix(h, {});", hash_expr(sigs, &f.ty, &place))
                        })
                        .collect();
                    if !body.is_empty() {
                        cases += &format!(
                            "case {}: {} break; ",
                            int_lit(info.tag_ty(), v.value),
                            body.join(" ")
                        );
                    }
                }
                format!(
                    "h = grz_hash_mix(h, (uint64_t)v.tag); switch (v.tag) {{ {cases}default: break; }}"
                )
            }
            Ty::Opt(t) => format!(
                "h = grz_hash_mix(h, {}); if ({}) h = grz_hash_mix(h, {});",
                opt_test(sigs, ty, "v", true),
                opt_test(sigs, ty, "v", true),
                hash_expr(sigs, t, &opt_value(ty, "v"))
            ),
            _ => String::new(),
        };
        let _ = writeln!(
            out,
            "static inline uint64_t grz_hash_{name}({name} v) {{ uint64_t h = GRZ_HASH0; (void)v; {body} return h; }}"
        );
    }
    let mut done = HashSet::new();
    let mut out = String::new();
    for f in fns {
        for t in &f.hashed {
            one(sigs, t, &mut done, &mut out);
        }
    }
    out
}
