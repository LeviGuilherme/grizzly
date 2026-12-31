//! The functions that C calls (`@export`, Chapter 30): each one has an entry
//! with the name and the types of C, which holds what C gives to what the
//! function of Grizzly receives.

use super::*;

/// What says to the runtime that C calls functions of the program.
pub(super) const EXPORTS: &str = "#define GRZ_EXPORTS 1\n";

/// The name of the entry in the C of the program. The one that C calls is a
/// symbol of the object file, so it never meets a name of the program.
pub(super) fn entry(sigs: &Sigs, f: usize) -> String {
    format!("grz_entry_{}", sigs.fns[f].c_name)
}

/// A type as C sees it.
fn seen(sigs: &Sigs, t: &Ty) -> String {
    let inside = match t {
        Ty::Opt(t) => t,
        t => t,
    };
    match sigs.pointer(inside) {
        Some((_, true)) => "void *".into(),
        Some((_, false)) => "const void *".into(),
        None => c_type(sigs, t),
    }
}

fn head(sigs: &Sigs, f: usize) -> String {
    let info = &sigs.fns[f];
    let one = |(n, p): (usize, &ParamInfo)| format!("{} a{n}", seen(sigs, &p.ty));
    let params: Vec<String> = info.params.iter().enumerate().map(one).collect();
    let params = match params.is_empty() {
        true => "void".into(),
        false => params.join(", "),
    };
    format!("{} {}({params})", seen(sigs, &info.ret), entry(sigs, f))
}

/// The declarations of the entries, for the header of the program.
pub(super) fn prototypes(sigs: &Sigs) -> String {
    let mut out = String::new();
    for f in sigs.exported() {
        let name = sigs.fns[f].export.as_deref().unwrap_or_default();
        let _ = writeln!(out, "extern {} GRZ_EXPORT(\"{name}\");", head(sigs, f));
    }
    out
}

/// The entry of a function, after it.
pub(super) fn body(sigs: &Sigs, f: usize, sources: &SourceMap) -> String {
    let info = &sigs.fns[f];
    let place = place(sources, info.span);
    let mut out = format!("\n{} {{\n    GRZ_ENTER({place});\n", head(sigs, f));
    let mut args = Vec::new();
    for (n, p) in info.params.iter().enumerate() {
        let t = c_type(sigs, &p.ty);
        let value = match (&p.ty, sigs.pointer(&p.ty)) {
            (Ty::Opt(_), _) => format!("({t}){{{{(size_t)a{n}}}}}"),
            (_, Some(_)) => format!("({t}){{(size_t)a{n}}}"),
            _ => format!("a{n}"),
        };
        let _ = writeln!(out, "    {t} v{n} = {value};");
        out += &nulls(sigs, &p.ty, &format!("v{n}"), 0, &place);
        args.push(format!("v{n}"));
    }
    let args = args.join(", ");
    if !info.contract.is_empty() {
        let _ = writeln!(
            out,
            "    if (__builtin_expect(!{}_where({args}), 0)) grz_trap(\"contract\", {place});",
            info.c_name
        );
    }
    let call = format!("{}({args})", info.c_name);
    let back = match (&info.ret, sigs.pointer(&info.ret)) {
        (Ty::Void, _) => {
            let _ = writeln!(out, "    {call};\n    GRZ_LEAVE();\n}}");
            return out;
        }
        (Ty::Opt(_), _) => "(void *)r.value.number",
        (_, Some(_)) => "(void *)r.number",
        _ => "r",
    };
    let t = c_type(sigs, &info.ret);
    let _ = writeln!(
        out,
        "    {t} r = {call};\n    GRZ_LEAVE();\n    return {back};\n}}"
    );
    out
}

fn place(sources: &SourceMap, at: Span) -> String {
    let file = c_string(sources.file(at.file).display.as_bytes());
    format!("{file}, {}", sources.line_col(at.file, at.lo).0)
}

/// The trap `contract` for each `Ptr<T>` that C left null.
fn nulls(sigs: &Sigs, t: &Ty, at: &str, depth: usize, place: &str) -> String {
    if sigs.pointer(t).is_some() {
        return format!(
            "    if (__builtin_expect(!{at}.number, 0)) grz_trap(\"contract\", {place});\n"
        );
    }
    match t {
        Ty::Struct(s) => {
            let all = sigs.structs[s.0].fields.iter();
            all.map(|f| {
                let at = format!("{at}.{}", c_ident(&f.name));
                nulls(sigs, &f.ty, &at, depth, place)
            })
            .collect()
        }
        Ty::Array(e, n) => {
            let i = format!("i{depth}");
            let one = nulls(sigs, e, &format!("{at}.v[{i}]"), depth + 1, place);
            match one.is_empty() {
                true => one,
                false => format!("    for (size_t {i} = 0; {i} < {n}; {i}++) {{\n{one}    }}\n"),
            }
        }
        _ => String::new(),
    }
}
