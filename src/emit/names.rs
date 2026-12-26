//! The names and types of the program in C.

use super::*;

/// The identifiers and the numbers of a piece of C.
pub(super) fn c_words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty())
}

pub(super) fn int_c(it: IntTy) -> &'static str {
    match it {
        IntTy::I8 => "int8_t",
        IntTy::I16 => "int16_t",
        IntTy::I32 => "int32_t",
        IntTy::I64 => "int64_t",
        IntTy::U8 => "uint8_t",
        IntTy::U16 => "uint16_t",
        IntTy::U32 => "uint32_t",
        IntTy::U64 => "uint64_t",
        IntTy::Usize => "size_t",
    }
}

pub(super) fn uint_c(it: IntTy) -> &'static str {
    match it {
        IntTy::I8 | IntTy::U8 => "uint8_t",
        IntTy::I16 | IntTy::U16 => "uint16_t",
        IntTy::I32 | IntTy::U32 => "uint32_t",
        IntTy::I64 | IntTy::U64 => "uint64_t",
        IntTy::Usize => "size_t",
    }
}

pub(super) fn mangle(sigs: &Sigs, ty: &Ty) -> String {
    match ty {
        Ty::Int(i) => i.name().into(),
        Ty::Float(FloatTy::F32) => "f32".into(),
        Ty::Float(FloatTy::F64) => "f64".into(),
        Ty::Bool => "bool".into(),
        Ty::Rune => "rune".into(),
        Ty::Struct(s) => sigs.structs[s.0].c_name.clone(),
        Ty::Array(t, n) => format!("arr_{}_{n}", mangle(sigs, t)),
        Ty::Slice(t, _) => format!("sl_{}", mangle(sigs, t)),
        Ty::File => "file".into(),
        Ty::Enum(e) => sigs.enums[e.0].c_name.clone(),
        Ty::Ranged(r) => sigs.ranges[r.0].base.name().into(),
        Ty::Opt(t) => format!("opt_{}", mangle(sigs, t)),
        Ty::Ref(t, m) => format!("ref{}_{}", if *m { "" } else { "c" }, mangle(sigs, t)),
        Ty::Res(t, e) => format!("res_{}_{}", mangle(sigs, t), mangle(sigs, e)),
        Ty::Dyn(i, _) => format!("dyn_{}", sigs.iface_c(*i)),
        Ty::Fn(f) => {
            let mode = |m: &ParamMode| match m {
                ParamMode::Value => "",
                ParamMode::Ref => "r_",
                ParamMode::ConstRef => "c_",
            };
            let ps: String = f
                .params
                .iter()
                .map(|(m, t)| format!("_{}{}", mode(m), mangle(sigs, t)))
                .collect();
            format!("fn{}{ps}_{}", f.params.len(), mangle(sigs, &f.ret))
        }
        Ty::Void | Ty::Error | Ty::Param(..) => "void".into(),
    }
}

pub fn c_type(sigs: &Sigs, ty: &Ty) -> String {
    match ty {
        // Their own names, so a debugger shows them as numbers and not as
        // characters (research.md R6).
        Ty::Int(IntTy::U8) => "grz_u8".into(),
        Ty::Int(IntTy::I8) => "grz_i8".into(),
        Ty::Int(i) => int_c(*i).into(),
        Ty::Float(FloatTy::F32) => "float".into(),
        Ty::Float(FloatTy::F64) => "double".into(),
        Ty::Bool => "bool".into(),
        // A name of its own, so a debugger shows the letter.
        Ty::Rune => "grz_rune".into(),
        Ty::Struct(s) => sigs.structs[s.0].c_name.clone(),
        Ty::Array(..) | Ty::Slice(..) => format!("grz_{}", mangle(sigs, ty)),
        Ty::File => "grz_file".into(),
        Ty::Enum(e) => sigs.enums[e.0].c_name.clone(),
        Ty::Ranged(r) => int_c(sigs.ranges[r.0].base).into(),
        // `none` of a reference is the null address (FR-013).
        Ty::Opt(t) if t.is_slice() || matches!(**t, Ty::Ref(..)) => c_type(sigs, t),
        Ty::Ref(t, true) => format!("{} *", c_type(sigs, t)),
        Ty::Ref(t, false) => format!("const {} *", c_type(sigs, t)),
        Ty::Opt(t) => format!("grz_opt_{}", mangle(sigs, t)),
        Ty::Res(..) | Ty::Dyn(..) | Ty::Fn(_) => format!("grz_{}", mangle(sigs, ty)),
        Ty::Void | Ty::Error | Ty::Param(..) => "void".into(),
    }
}

/// Types whose zero value comes from a `grz_zero_` function.
pub(super) fn is_aggregate(ty: &Ty) -> bool {
    match ty {
        Ty::Struct(_) | Ty::Array(..) | Ty::Enum(_) | Ty::Res(..) => true,
        Ty::Opt(t) => !t.is_slice() && !matches!(**t, Ty::Ref(..)),
        _ => false,
    }
}

/// The C name of the union member of a variant.
pub(super) fn variant_c(name: &str) -> String {
    c_ident(name)
}

/// The C name of a module constant.
pub(super) fn const_c_name(sigs: &Sigs, c: usize) -> String {
    let info = &sigs.consts[c];
    format!("{}_{}", sigs.modules[info.module].c_prefix, info.name)
}

/// The C declaration of a parameter.
pub(super) fn param_c(sigs: &Sigs, p: &ParamInfo, name: &str) -> String {
    let t = c_type(sigs, &p.ty);
    if !p.by_pointer() {
        return format!("{t} {name}");
    }
    match p.mode {
        ParamMode::Ref => format!("{t} *restrict {name}"),
        _ => format!("const {t} *{name}"),
    }
}

/// The parameters of a function reached through a `fn`: what it captured,
/// then the ones of its type.
pub(super) fn fn_params(sigs: &Sigs, f: &FnTy) -> String {
    let mut ps = vec!["void *env".to_string()];
    for (k, (mode, ty)) in f.params.iter().enumerate() {
        ps.push(param_c(sigs, &value_param(*mode, ty), &format!("a{k}")));
    }
    ps.join(", ")
}

/// A parameter of a `fn` type, which has no name.
pub(super) fn value_param(mode: ParamMode, ty: &Ty) -> ParamInfo {
    ParamInfo {
        name: "_".into(),
        ty: ty.clone(),
        mode,
        span: Span::default(),
        mode_span: None,
        captured: false,
    }
}

/// The name of a type, for what only points to it. The type comes later.
pub(super) fn name_only(sigs: &Sigs, ty: &Ty, done: &mut HashSet<String>, out: &mut Defs) {
    match ty {
        Ty::Opt(t) if t.is_slice() || matches!(**t, Ty::Ref(..)) => {
            name_only(sigs, t, done, out);
        }
        Ty::Ref(t, _) => name_only(sigs, t, done, out),
        Ty::Enum(e) if !sigs.enums[e.0].has_data() => define(sigs, ty, done, out),
        // Every struct has its name from the start.
        Ty::Struct(_) => out.later.push(ty.clone()),
        Ty::Enum(_)
        | Ty::Array(..)
        | Ty::Slice(..)
        | Ty::Opt(_)
        | Ty::Res(..)
        | Ty::Fn(_)
        | Ty::Dyn(..) => {
            let name = c_type(sigs, ty);
            if name != "grz_sl_u8" && !done.contains(&name) {
                let _ = writeln!(out, "typedef struct {name} {name};");
            }
            out.later.push(ty.clone());
        }
        _ => {}
    }
}

/// A C text literal and its length in bytes.
pub(super) fn c_string(bytes: &[u8]) -> String {
    let mut s = String::from("\"");
    for &b in bytes {
        match b {
            b'"' => s += "\\\"",
            b'\\' => s += "\\\\",
            b'?' => s += "\\?",
            b'\n' => s += "\\n",
            b'\t' => s += "\\t",
            b'\r' => s += "\\r",
            0x20..=0x7e => s.push(b as char),
            _ => {
                let _ = write!(s, "\\{b:03o}");
            }
        }
    }
    s.push('"');
    s
}

pub(super) fn int_lit(it: IntTy, v: i128) -> String {
    let t = int_c(it);
    if v < 0 {
        if v == i64::MIN as i128 {
            format!("(({t})INT64_MIN)")
        } else {
            format!("(({t})-INT64_C({}))", -v)
        }
    } else if v <= i32::MAX as i128 {
        format!("(({t}){v})")
    } else {
        format!("(({t})UINT64_C({v}))")
    }
}

pub(super) fn float_lit(ft: FloatTy, v: f64) -> String {
    let mut s = format!("{v:?}");
    if !s.contains(['.', 'e', 'E']) {
        s += ".0";
    }
    match ft {
        FloatTy::F32 => format!("{s}f"),
        FloatTy::F64 => s,
    }
}

/// A text of the compiler as a Grizzly `str`, for `grz_panic`.
pub(super) fn c_text(text: &str) -> String {
    format!(
        "(grz_sl_u8){{ (uint8_t *){}, {} }}",
        c_string(text.as_bytes()),
        text.len()
    )
}
