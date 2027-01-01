//! Exhaustiveness and reachability of the patterns of a `switch` (Chapter
//! 10). A pure module: it reads the typed patterns and the signature table
//! and decides, with the usefulness algorithm of the ML family of compilers,
//! which cases can never run and which value no case handles.

use crate::sigs::Sigs;
use crate::tast::TPat;
use crate::types::{EnumId, Ty};

/// The outer shape of a value that a pattern can name.
#[derive(Debug, Clone, PartialEq)]
enum Ctor {
    Variant(EnumId, usize),
    Some,
    None,
    Int(i128),
    Str(Vec<u8>),
    Ok,
    Err,
}

/// A value that no row handles, built back from the algorithm.
#[derive(Debug, Clone)]
enum Witness {
    Any,
    Ctor(Ctor, Vec<Witness>),
}

/// What the check found for the rows of one `switch`, in order.
pub struct Report {
    /// The rows that no value reaches, because the rows above handle every
    /// value they would.
    pub unreachable: Vec<usize>,
    /// A value that no row handles, written as the book writes it, or
    /// `None` when every value is handled.
    pub missing: Option<String>,
}

/// Checks the rows of a `switch` over a value of type `ty`.
pub fn check(sigs: &Sigs, ty: &Ty, rows: &[&TPat]) -> Report {
    let tys = [ty.clone()];
    let mut seen: Vec<Vec<TPat>> = Vec::new();
    let mut unreachable = Vec::new();
    for (i, p) in rows.iter().enumerate() {
        let q = vec![(*p).clone()];
        if useful(sigs, &seen, &q, &tys).is_none() {
            unreachable.push(i);
        }
        seen.push(q);
    }
    let missing = useful(sigs, &seen, &[TPat::Wild], &tys).map(|w| show(sigs, &w[0]));
    Report {
        unreachable,
        missing,
    }
}

/// Whether every value `p` matches is already matched by `earlier`.
pub fn covers(sigs: &Sigs, ty: &Ty, earlier: &TPat, p: &TPat) -> bool {
    let tys = [ty.clone()];
    useful(
        sigs,
        &[vec![earlier.clone()]],
        std::slice::from_ref(p),
        &tys,
    )
    .is_none()
}

fn ctor_of(p: &TPat) -> Option<Ctor> {
    match p {
        TPat::Wild | TPat::Bind(_) => None,
        TPat::Int(v) => Some(Ctor::Int(*v)),
        TPat::Str(s) => Some(Ctor::Str(s.clone())),
        TPat::Variant(e, i, _) => Some(Ctor::Variant(*e, *i)),
        TPat::Some(_) => Some(Ctor::Some),
        TPat::None => Some(Ctor::None),
        TPat::Ok(_) => Some(Ctor::Ok),
        TPat::Err(_) => Some(Ctor::Err),
    }
}

/// The types of the parts a constructor holds.
fn parts(sigs: &Sigs, c: &Ctor, ty: &Ty) -> Vec<Ty> {
    match (c, ty) {
        (Ctor::Variant(e, i), _) => sigs.enums[e.0].variants[*i]
            .fields
            .iter()
            .map(|f| f.ty.clone())
            .collect(),
        (Ctor::Some, Ty::Opt(t)) => vec![(**t).clone()],
        (Ctor::Some, _) => vec![Ty::Error],
        (Ctor::Ok, Ty::Res(t, _)) => vec![(**t).clone()],
        (Ctor::Err, Ty::Res(_, e)) => vec![(**e).clone()],
        (Ctor::Ok | Ctor::Err, _) => vec![Ty::Error],
        _ => Vec::new(),
    }
}

/// Every constructor of a type that has a finite list of them.
fn all_ctors(sigs: &Sigs, ty: &Ty) -> Option<Vec<Ctor>> {
    match ty {
        Ty::Enum(e) => Some(
            (0..sigs.enums[e.0].variants.len())
                .map(|i| Ctor::Variant(*e, i))
                .collect(),
        ),
        Ty::Opt(_) => Some(vec![Ctor::Some, Ctor::None]),
        Ty::Res(..) => Some(vec![Ctor::Ok, Ctor::Err]),
        _ => None,
    }
}

/// The row with its first column replaced by the parts of `c`, or `None`
/// when the row cannot match a value built with `c`.
fn specialize(row: &[TPat], c: &Ctor, arity: usize) -> Option<Vec<TPat>> {
    let (head, tail) = row.split_first()?;
    let mut out: Vec<TPat> = match head {
        TPat::Wild | TPat::Bind(_) => vec![TPat::Wild; arity],
        p if ctor_of(p).as_ref() == Some(c) => match p {
            TPat::Variant(_, _, ps) => {
                let mut v = ps.clone();
                v.resize(arity, TPat::Wild);
                v
            }
            TPat::Some(p) | TPat::Ok(p) | TPat::Err(p) => vec![(**p).clone()],
            _ => Vec::new(),
        },
        _ => return None,
    };
    out.extend_from_slice(tail);
    Some(out)
}

/// Whether `q` matches some value that no row of `rows` matches. The answer
/// is that value, one witness per column.
fn useful(sigs: &Sigs, rows: &[Vec<TPat>], q: &[TPat], tys: &[Ty]) -> Option<Vec<Witness>> {
    let Some((head, q_tail)) = q.split_first() else {
        return if rows.is_empty() {
            Some(Vec::new())
        } else {
            None
        };
    };
    let ty = &tys[0];
    let rest_tys = &tys[1..];
    if let Some(c) = ctor_of(head) {
        return useful_ctor(sigs, rows, q, tys, &c);
    }
    let used: Vec<Ctor> = rows.iter().filter_map(|r| ctor_of(&r[0])).collect();
    if let Some(all) = all_ctors(sigs, ty) {
        if all.iter().all(|c| used.contains(c)) {
            for c in &all {
                let mut q2 = vec![TPat::Wild; parts(sigs, c, ty).len()];
                q2.extend_from_slice(q_tail);
                if let Some(w) = useful_ctor(sigs, rows, &q2_with_head(c, &q2, sigs, ty), tys, c) {
                    return Some(w);
                }
            }
            return None;
        }
    }
    // Some constructor is not named by any row: only the rows that match
    // anything in this column matter.
    let default: Vec<Vec<TPat>> = rows
        .iter()
        .filter(|r| ctor_of(&r[0]).is_none())
        .map(|r| r[1..].to_vec())
        .collect();
    let mut w = useful(sigs, &default, q_tail, rest_tys)?;
    let first = match all_ctors(sigs, ty) {
        Some(all) => match all.into_iter().find(|c| !used.contains(c)) {
            Some(c) => {
                let n = parts(sigs, &c, ty).len();
                Witness::Ctor(c, vec![Witness::Any; n])
            }
            None => Witness::Any,
        },
        None => Witness::Any,
    };
    w.insert(0, first);
    Some(w)
}

/// `q` with its first column made of `c` and wildcards.
fn q2_with_head(c: &Ctor, wilds_and_tail: &[TPat], sigs: &Sigs, ty: &Ty) -> Vec<TPat> {
    let n = parts(sigs, c, ty).len();
    let head = match c {
        Ctor::Variant(e, i) => TPat::Variant(*e, *i, wilds_and_tail[..n].to_vec()),
        Ctor::Some => TPat::Some(Box::new(wilds_and_tail[0].clone())),
        Ctor::None => TPat::None,
        Ctor::Int(v) => TPat::Int(*v),
        Ctor::Str(s) => TPat::Str(s.clone()),
        Ctor::Ok => TPat::Ok(Box::new(wilds_and_tail[0].clone())),
        Ctor::Err => TPat::Err(Box::new(wilds_and_tail[0].clone())),
    };
    let mut out = vec![head];
    out.extend_from_slice(&wilds_and_tail[n..]);
    out
}

/// `useful` when the first column of `q` is the constructor `c`.
fn useful_ctor(
    sigs: &Sigs,
    rows: &[Vec<TPat>],
    q: &[TPat],
    tys: &[Ty],
    c: &Ctor,
) -> Option<Vec<Witness>> {
    let ty = &tys[0];
    let sub = parts(sigs, c, ty);
    let n = sub.len();
    let rows2: Vec<Vec<TPat>> = rows.iter().filter_map(|r| specialize(r, c, n)).collect();
    let q2 = specialize(q, c, n)?;
    let mut tys2 = sub;
    tys2.extend_from_slice(&tys[1..]);
    let w = useful(sigs, &rows2, &q2, &tys2)?;
    let (inner, rest) = w.split_at(n);
    let mut out = vec![Witness::Ctor(c.clone(), inner.to_vec())];
    out.extend_from_slice(rest);
    Some(out)
}

/// A witness as the book writes a value: `Command.Toggle`,
/// `Command.Level(_)`, `some _`, `none`.
fn show(sigs: &Sigs, w: &Witness) -> String {
    match w {
        Witness::Any => "_".into(),
        Witness::Ctor(c, parts) => match c {
            Ctor::Variant(e, i) => {
                let info = &sigs.enums[e.0];
                let mut s = format!("{}.{}", info.name, info.variants[*i].name);
                if !parts.is_empty() {
                    let inner: Vec<String> = parts.iter().map(|p| show(sigs, p)).collect();
                    s += &format!("({})", inner.join(", "));
                }
                s
            }
            Ctor::Some => format!(
                "some {}",
                parts.first().map_or("_".into(), |p| show(sigs, p))
            ),
            Ctor::None => "none".into(),
            Ctor::Ok => format!("ok {}", parts.first().map_or("_".into(), |p| show(sigs, p))),
            Ctor::Err => format!(
                "err {}",
                parts.first().map_or("_".into(), |p| show(sigs, p))
            ),
            Ctor::Int(v) => v.to_string(),
            Ctor::Str(s) => format!("\"{}\"", String::from_utf8_lossy(s)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sigs::{EnumInfo, FieldInfo, VariantInfo};
    use crate::span::{FileId, Span};
    use crate::types::IntTy;
    use std::collections::HashMap;

    fn sigs() -> Sigs {
        let span = Span::new(FileId(0), 0, 0);
        let v = |name: &str, fields: Vec<Ty>| VariantInfo {
            name: name.into(),
            span,
            fields: fields
                .into_iter()
                .map(|ty| FieldInfo {
                    name: "x".into(),
                    ty,
                    is_pub: true,
                    span,
                    cell: false,
                    promise: None,
                    at: None,
                    align: None,
                    bits: None,
                    label: None,
                    skip: false,
                })
                .collect(),
            value: 0,
        };
        Sigs {
            own_chip: Default::default(),
            pool_file: None,
            pool_values: Vec::new(),
            chip: Default::default(),
            direct: Default::default(),
            wild: Default::default(),
            met: Default::default(),
            ifaces: Default::default(),
            iface_index: Default::default(),
            ifaces_known: Default::default(),
            param_fns: HashMap::new(),
            extends: Vec::new(),
            templates: Vec::new(),
            instances: Vec::new(),
            inst_index: HashMap::new(),
            inst_fns: Vec::new(),
            requests: Default::default(),
            missed: Default::default(),
            closures: Default::default(),
            const_closures: Vec::new(),
            asks: Default::default(),
            supervised: false,
            measured: Default::default(),
            answers: Default::default(),
            autos: Default::default(),
            options: Vec::new(),
            sides: Default::default(),
            left_out: Default::default(),
            copies: Default::default(),
            modules: Vec::new(),
            ranges: Vec::new(),
            structs: Default::default(),
            enums: vec![EnumInfo {
                module: 0,
                name: "Command".into(),
                is_pub: false,
                span,
                repr: None,
                variants: vec![
                    v("On", vec![]),
                    v("Off", vec![]),
                    v("Level", vec![Ty::Int(IntTy::U8)]),
                ],
                c_name: "Command".into(),
                fns: HashMap::new(),
            }],
            fns: Default::default(),
            consts: Vec::new(),
            entry: 0,
            main_fn: None,
            library: std::cell::Cell::new(false),
            trap_fn: None,
        }
    }

    const CMD: Ty = Ty::Enum(EnumId(0));

    fn var(i: usize, ps: Vec<TPat>) -> TPat {
        TPat::Variant(EnumId(0), i, ps)
    }

    #[test]
    fn a_missing_variant_is_named() {
        let s = sigs();
        let rows = [var(0, vec![]), var(2, vec![TPat::Wild])];
        let r = check(&s, &CMD, &rows.iter().collect::<Vec<_>>());
        assert_eq!(r.missing.as_deref(), Some("Command.Off"));
        assert!(r.unreachable.is_empty());
    }

    #[test]
    fn every_variant_is_exhaustive() {
        let s = sigs();
        let rows = [var(0, vec![]), var(1, vec![]), var(2, vec![TPat::Wild])];
        let r = check(&s, &CMD, &rows.iter().collect::<Vec<_>>());
        assert!(r.missing.is_none());
    }

    #[test]
    fn a_fixed_value_leaves_the_rest_of_the_variant() {
        let s = sigs();
        let rows = [var(0, vec![]), var(1, vec![]), var(2, vec![TPat::Int(0)])];
        let r = check(&s, &CMD, &rows.iter().collect::<Vec<_>>());
        assert_eq!(r.missing.as_deref(), Some("Command.Level(_)"));
    }

    #[test]
    fn a_case_after_a_general_one_is_never_reached() {
        let s = sigs();
        let rows = [
            var(2, vec![TPat::Wild]),
            var(2, vec![TPat::Int(0)]),
            TPat::Wild,
        ];
        let r = check(&s, &CMD, &rows.iter().collect::<Vec<_>>());
        assert_eq!(r.unreachable, vec![1]);
        assert!(r.missing.is_none());
    }

    #[test]
    fn integers_need_a_default() {
        let s = sigs();
        let int = Ty::Int(IntTy::I32);
        let rows = [TPat::Int(200), TPat::Int(404)];
        let r = check(&s, &int, &rows.iter().collect::<Vec<_>>());
        assert_eq!(r.missing.as_deref(), Some("_"));
        let rows = [TPat::Int(200), TPat::Wild, TPat::Int(404)];
        let r = check(&s, &int, &rows.iter().collect::<Vec<_>>());
        assert!(r.missing.is_none());
        assert_eq!(r.unreachable, vec![2]);
    }

    #[test]
    fn optionals_have_some_and_none() {
        let s = sigs();
        let opt = Ty::Opt(Box::new(CMD));
        let rows = [TPat::Some(Box::new(var(0, vec![]))), TPat::None];
        let r = check(&s, &opt, &rows.iter().collect::<Vec<_>>());
        assert_eq!(r.missing.as_deref(), Some("some Command.Off"));
    }
}
