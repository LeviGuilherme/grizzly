//! `assert(condition);` outside the functions (Chapter 32): what has to be
//! true while compiling, and why it is not (`E0903`).

use super::answers::{told, written};
use super::*;
use crate::ast::BinOp;
use crate::diag::Diagnostic;
use crate::sigs::ConstVal;
use crate::span::SourceMap;

/// Computes each one, and says which are false or have no value.
pub fn check(
    sigs: &Sigs,
    fns: &[TFn],
    asserts: &[Question],
    limit: u64,
    sources: &SourceMap,
) -> Vec<Diagnostic> {
    let bodies = Bodies::with(fns, asserts, limit);
    let mut out = Vec::new();
    for (i, q) in asserts.iter().enumerate() {
        match bodies.ask(sigs, i) {
            Ok(ConstVal::Bool(true)) => {}
            Ok(_) => out.push(broken(sigs, fns, q, limit, sources)),
            // What it needs has an error of its own.
            Err(s) if s.why == Why::Unknown => {}
            Err(s) => out.push(told(sigs, sources, (q, "assertion"), &s, limit)),
        }
    }
    out
}

/// A part of the condition of `q`, as a question.
fn part(q: &Question, e: &TExpr) -> Question {
    let mut held = Vec::new();
    if let Some(TStmt::Hold(h, _)) = q.body.body.first() {
        held.clone_from(h);
    }
    Question {
        body: TFn::giving(e.clone(), q.body.locals.clone(), held),
        ..q.clone()
    }
}

fn broken(sigs: &Sigs, fns: &[TFn], q: &Question, limit: u64, sources: &SourceMap) -> Diagnostic {
    let value = |e: &TExpr| {
        let part = [part(q, e)];
        Bodies::with(fns, &part, limit).ask(sigs, 0).ok()
    };
    let at = q.key.0;
    let mut e = match q.body.body.last() {
        Some(TStmt::Return(Some(e), _)) => e,
        _ => return Diagnostic::new("E0903", at, "this assertion is false"),
    };
    // Of `a && b`, the side that is false.
    while let TExprKind::Binary(BinOp::And, a, b, _) = &e.kind {
        e = match value(a) {
            Some(ConstVal::Bool(false)) => a,
            _ => b,
        };
    }
    let mut sides = Vec::new();
    if let TExprKind::Binary(op, a, b, _) = &e.kind {
        if op.is_comparison() {
            for x in [a, b] {
                let shown = value(x).and_then(|v| shown(sigs, &x.ty, &v));
                // As written, before it took the type of the other side.
                let mut own = x;
                while let TExprKind::Widen(x) = &own.kind {
                    own = x;
                }
                if let (Some(text), Some(v)) = (written(sources, own.span), shown) {
                    if text != v {
                        sides.push(format!("`{text}` is {v}"));
                    }
                }
            }
        }
    }
    let label = match sides.is_empty() {
        true => "false".to_string(),
        false => sides.join(" and "),
    };
    let mut d = Diagnostic::new("E0903", e.span, "this assertion is false").label(label);
    let notes = empty(sigs, e.span, sources);
    let packs = !notes.is_empty();
    for n in notes {
        d = d.note(n);
    }
    match packs {
        true => d.help("mark the struct `@packed` if the format has no gaps"),
        false => d,
    }
}

/// A value as the program writes it, when it is one that a line shows.
fn shown(sigs: &Sigs, ty: &Ty, v: &ConstVal) -> Option<String> {
    Some(match (v, ty) {
        (ConstVal::Int(v), Ty::Rune) => format!("'{}'", char::from_u32(u32::try_from(*v).ok()?)?),
        (ConstVal::Int(v), _) => v.to_string(),
        (ConstVal::Bool(v), _) => v.to_string(),
        (ConstVal::Float(v), _) => numbers::float(*v),
        (ConstVal::Str(s), _) if s.len() <= 40 => {
            format!("\"{}\"", std::str::from_utf8(s).ok()?.escape_debug())
        }
        (ConstVal::Enum(i, data), Ty::Enum(e)) if data.is_empty() => {
            let info = &sigs.enums[e.0];
            format!("{}.{}", info.name, info.variants[*i].name)
        }
        _ => return None,
    })
}

/// Where the empty bytes are, in each struct whose size the condition uses.
fn empty(sigs: &Sigs, at: Span, sources: &SourceMap) -> Vec<String> {
    let mut out = Vec::new();
    for (ty, used) in sigs.measured.borrow().iter() {
        let within = used.file == at.file && at.lo <= used.lo && used.hi <= at.hi;
        let text = &sources.file(used.file).text;
        let size = text[..used.hi as usize].ends_with("size");
        let Ty::Struct(s) = ty else {
            continue;
        };
        if !within || !size {
            continue;
        }
        let info = &sigs.structs[s.0];
        for g in sigs.gaps(info) {
            let name = |i: usize| &info.fields[i].name;
            let what = g.after.map_or(&info.name, name);
            let bytes = if g.bytes == 1 { "byte" } else { "bytes" };
            let line = format!(
                "`{what}` is aligned to {} bytes, which leaves {} empty {bytes} after `{}`",
                g.align,
                g.bytes,
                name(g.before)
            );
            if !out.contains(&line) {
                out.push(line);
            }
        }
    }
    out
}
