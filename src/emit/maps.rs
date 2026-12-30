//! The constants that hold a `Map<K, V, N>`. The compiler finds the places of
//! their keys with a secret of its own, and a program of the computer draws
//! another when it starts, so it finds them again before anything else
//! (ADR-0069).

use super::*;

/// The function of `std.map` that finds the places of the keys again, for a
/// map with its capacity in the type.
fn again(sigs: &Sigs, ty: &Ty) -> Option<usize> {
    let Ty::Struct(s) = ty else {
        return None;
    };
    let info = &sigs.structs[s.0];
    let of_library = sigs.modules[info.module].key == "std.map";
    info.fns.get("rehash").copied().filter(|_| of_library)
}

/// Every map in a value, with the way to it in C.
fn each(sigs: &Sigs, ty: &Ty, v: &ConstVal, at: &str, out: &mut Vec<(usize, String)>) {
    if *v == ConstVal::Zero {
        return;
    }
    if let Some(f) = again(sigs, ty) {
        out.push((f, at.to_string()));
        return;
    }
    match (v, ty) {
        (ConstVal::Struct(vals), Ty::Struct(s)) => {
            for (f, v) in sigs.structs[s.0].fields.iter().zip(vals) {
                if let Some(v) = v {
                    each(sigs, &f.ty, v, &format!("{at}.{}", c_ident(&f.name)), out);
                }
            }
        }
        (ConstVal::Array(vals), Ty::Array(t, _)) => {
            for (i, v) in vals.iter().enumerate() {
                each(sigs, t, v, &format!("{at}.data[{i}]"), out);
            }
        }
        (ConstVal::Enum(i, vals), Ty::Enum(e)) => {
            let variant = &sigs.enums[e.0].variants[*i];
            for (f, v) in variant.fields.iter().zip(vals) {
                let at = format!("{at}.as.{}.{}", variant_c(&variant.name), c_ident(&f.name));
                each(sigs, &f.ty, v, &at, out);
            }
        }
        (ConstVal::Some(v), Ty::Opt(t)) => each(sigs, t, v, &opt_value(ty, at), out),
        (ConstVal::Ok(Some(v)), Ty::Res(t, _)) => each(sigs, t, v, &format!("{at}.as.ok"), out),
        (ConstVal::Err(v), Ty::Res(_, e)) => each(sigs, e, v, &format!("{at}.as.err"), out),
        _ => {}
    }
}

fn of(sigs: &Sigs, c: usize) -> Vec<(usize, String)> {
    let info = &sigs.consts[c];
    let mut out = Vec::new();
    if !crate::target::current().is_board() && !info.global && const_in_memory(sigs, c) {
        let name = const_c_name(sigs, c);
        each(sigs, &info.ty, &info.value, &name, &mut out);
    }
    out
}

/// Whether the program writes a constant when it starts.
pub(super) fn written(sigs: &Sigs, c: usize) -> bool {
    !of(sigs, c).is_empty()
}

/// The function that does it, or nothing when no constant holds a map.
pub(super) fn start(sigs: &Sigs) -> String {
    let stays = |c: &usize| !sigs.left_out.contains(&sigs.consts[*c].module);
    let all = (0..sigs.consts.len()).filter(stays);
    let calls: String = all
        .flat_map(|c| of(sigs, c))
        .map(|(f, at)| format!("    {}(&{at});\n", sigs.fns[f].c_name))
        .collect();
    match calls.is_empty() {
        true => String::new(),
        false => format!("static inline void {START}(void) {{\n{calls}}}\n"),
    }
}

pub(super) const START: &str = "grz_maps_start";
