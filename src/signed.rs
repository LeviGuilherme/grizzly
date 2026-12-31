//! `unsafe` (Chapters 29 and 30): what the compiler cannot check, the
//! program signs. The word turns no check off, so nothing before this knows
//! about it: here each call of an `unsafe` function is matched with the word
//! before it (`E0801`), and an address asked for twice is refused (`E0501`).

use std::collections::BTreeSet;

use crate::absent::Left;
use crate::ast::Unsafes;
use crate::diag::{Diagnostic, Diags};
use crate::lexer::{self, Tok};
use crate::modules::{Program, STD};
use crate::sigs::Sigs;
use crate::span::{SourceMap, Span};
use crate::tast::{TExpr, TExprKind, TFn};
use crate::types::Ty;

/// A call of an `unsafe` function in the program.
struct Signed {
    f: usize,
    span: Span,
    /// The type of the reference it gives, as the program calls it.
    gives: Option<String>,
    /// The address, for `hardware.at` with one known now.
    address: Option<i128>,
}

/// Whether the package may have the word: the number of the package, in the
/// order of the build.
pub type Allows<'a> = &'a dyn Fn(usize) -> bool;

/// The errors of a program with no other error, except in `diags`. In what
/// is left out of the program, a word that signs nothing is no error.
pub fn check(
    sigs: &Sigs,
    program: &Program,
    fns: &[TFn],
    sources: &SourceMap,
    allows: Allows,
    others: bool,
    left: &Left,
) -> Diags {
    let mut diags = Diags::default();
    if !others {
        undeclared(program, allows, &mut diags);
    }
    // What calls a function of C from its description is signed there.
    let own = |m: usize| {
        let m = &program.modules[m];
        m.package != STD && m.c.is_none()
    };
    called_by_no_one(sigs, &own, &mut diags);
    let mut calls: Vec<Signed> = Vec::new();
    for f in fns.iter().filter(|f| own(sigs.fns[f.id].module)) {
        let mut see = |e: &TExpr| {
            let (TExprKind::Call(g, args) | TExprKind::CallSwap(g, args)) = &e.kind else {
                return;
            };
            let info = &sigs.fns[*g];
            if !info.is_unsafe || calls.iter().any(|c| c.span == e.span) {
                return;
            }
            let hardware = sigs.modules[info.module].key == "std.hardware";
            calls.push(Signed {
                f: *g,
                span: e.span,
                gives: match &info.ret {
                    Ty::Ref(t, _) if hardware => Some(sigs.type_name(t)),
                    _ => None,
                },
                address: args.first().filter(|_| hardware).and_then(|a| a.cval),
            });
        };
        crate::tast::each_expr(&f.body, &mut see);
    }
    calls.sort_by_key(|c| (c.span.file.0, c.span.lo, std::cmp::Reverse(c.span.hi)));
    let mut used: BTreeSet<(usize, usize)> = BTreeSet::new();
    for c in &calls {
        let Some(m) = program.modules.iter().position(|m| m.file == c.span.file) else {
            continue;
        };
        match signature(&program.modules[m].ast.unsafes, c.span) {
            Some(k) => {
                used.insert((m, k));
            }
            None => diags.push(unsigned(sigs, sources, c)),
        }
    }
    twice(sources, &calls, &mut diags);
    if !others && diags.is_empty() {
        for (mi, m) in program.modules.iter().enumerate().filter(|(i, _)| own(*i)) {
            for (k, (word, _)) in m.ast.unsafes.signed.iter().enumerate() {
                if !used.contains(&(mi, k)) && !left.modules.contains(&mi) && !left.has(*word) {
                    diags.push(
                        Diagnostic::new("E0801", *word, "there is nothing to sign here")
                            .label("the compiler checks all of this expression")
                            .help("remove `unsafe`"),
                    );
                }
            }
        }
    }
    diags
}

/// The innermost `unsafe` that reaches the call: around it, with no closure
/// between them.
fn signature(unsafes: &Unsafes, call: Span) -> Option<usize> {
    let inside = |a: Span, b: Span| b.lo <= a.lo && a.hi <= b.hi;
    unsafes
        .signed
        .iter()
        .enumerate()
        .filter(|(_, (_, e))| inside(call, *e))
        .filter(|(_, (_, e))| {
            !unsafes
                .closures
                .iter()
                .any(|c| inside(*c, *e) && inside(call, *c) && call != *c)
        })
        .min_by_key(|(_, (_, e))| e.hi - e.lo)
        .map(|(k, _)| k)
}

fn unsigned(sigs: &Sigs, sources: &SourceMap, c: &Signed) -> Diagnostic {
    let at = callee(sources, c.span);
    let text = |s: Span| &sources.file(s.file).text[s.lo as usize..s.hi as usize];
    let name = text(at);
    let of_c = sigs.fns[c.f].c.is_some();
    let kind = if of_c { "a C" } else { "an unsafe" };
    let msg = format!("`{name}` is {kind} function, and this call is not marked");
    let (label, help) = match &c.gives {
        Some(ty) => (
            format!("the compiler cannot check that a `{ty}` lives at this address"),
            "after checking the address in the chip's manual".to_string(),
        ),
        None if of_c => (
            "the compiler cannot check what a C function does with its arguments".to_string(),
            "after reading what the function requires".to_string(),
        ),
        None => (
            "the compiler cannot check what this function asks for".to_string(),
            format!(
                "after checking what `{}` asks for",
                crate::modules::plain_name(&sigs.fns[c.f].name)
            ),
        ),
    };
    let call = text(c.span);
    let help = match call.contains('\n') {
        true => format!("write `unsafe` before it, {help}"),
        false => format!("write `unsafe {call}`, {help}"),
    };
    Diagnostic::new("E0801", at, msg).label(label).help(help)
}

/// The part of a call before its last `(`.
fn callee(sources: &SourceMap, call: Span) -> Span {
    let text = &sources.file(call.file).text[call.lo as usize..call.hi as usize];
    let mut depth = 0;
    for t in lexer::lex(call.file, text, &mut Diags::default())
        .iter()
        .rev()
    {
        match t.tok {
            Tok::RParen => depth += 1,
            Tok::LParen => {
                depth -= 1;
                if depth == 0 {
                    let written = text[..t.span.lo as usize].trim_end();
                    return Span::new(
                        call.file,
                        call.lo as usize,
                        call.lo as usize + written.len(),
                    );
                }
            }
            _ => {}
        }
    }
    call
}

/// `E0501`: two references to one address, when the numbers are known.
fn twice(sources: &SourceMap, calls: &[Signed], diags: &mut Diags) {
    for (i, c) in calls.iter().enumerate() {
        let Some(address) = c.address else { continue };
        let Some(first) = calls[..i].iter().find(|o| o.address == Some(address)) else {
            continue;
        };
        let (file, line) = (
            &sources.file(first.span.file).display,
            sources.line_col(first.span.file, first.span.lo).0,
        );
        let msg = format!("the program already has a reference to {address:#X}");
        diags.push(
            Diagnostic::new("E0501", c.span, msg.replace("0X", "0x"))
                .label("asked for a second time")
                .note(format!("the first one is in {file}, on line {line}"))
                .help("give the reference to who needs it"),
        );
    }
}

/// `E0801` for an `unsafe` function that is not called by its name: `main`, a
/// test, or the function an interface requires. Nobody would sign the call.
fn called_by_no_one(sigs: &Sigs, own: &dyn Fn(usize) -> bool, diags: &mut Diags) {
    for (id, f) in sigs.fns.all().filter(|(_, f)| f.is_unsafe) {
        if !own(f.module) || f.inst.is_some_and(|i| !sigs.instances[i].is_abstract) {
            continue;
        }
        let ifaces = match &f.owner {
            Some(Ty::Struct(s)) => sigs.structs[s.0].ifaces.as_slice(),
            _ => &[],
        };
        let required = ifaces
            .iter()
            .any(|d| sigs.iface_fns(d.iface).iter().any(|r| r.name == f.name));
        let extends = sigs
            .extends
            .iter()
            .any(|x| x.fns.values().any(|g| *g == id));
        let why = if required || extends {
            "an interface requires it, and who calls it by the interface does not sign"
        } else if f.test.is_some() {
            "`grizzly test` calls it, and does not sign"
        } else if f.owner.is_none() && f.name == "main" {
            "the system calls it, and does not sign"
        } else {
            continue;
        };
        diags.push(
            Diagnostic::new("E0801", f.span, format!("`{}` cannot be `unsafe`", f.name)).label(why),
        );
    }
}

/// `E0801` for the first `unsafe` of each package whose project file does
/// not declare it.
fn undeclared(program: &Program, allows: Allows, diags: &mut Diags) {
    let mut told = BTreeSet::new();
    for m in program.modules.iter().filter(|m| m.package != STD) {
        let unsafes = &m.ast.unsafes;
        let words: Vec<Span> = match m.c {
            Some(_) => m.signed.clone(),
            None => {
                let all = unsafes.signed.iter().chain(&unsafes.fns);
                all.map(|(w, _)| *w).collect()
            }
        };
        let words = words.into_iter();
        let Some(first) = words.min_by_key(|w| w.lo) else {
            continue;
        };
        if allows(m.package) || !told.insert(m.package) {
            continue;
        }
        diags.push(
            Diagnostic::new("E0801", first, "this package does not declare its `unsafe`")
                .label("the first one")
                .help("write `unsafe = true` in the `[package]` section of its grizzly.toml"),
        );
    }
}

/// An `unsafe` of the program, for `grizzly check --unsafe`.
pub struct Mark {
    pub package: usize,
    pub at: Span,
    /// The word and what it signs, in one line.
    pub text: String,
    /// Before a function, and not an expression.
    pub is_fn: bool,
}

/// Every `unsafe` outside the standard library, in the order of the files.
pub fn marks(program: &Program, sources: &SourceMap) -> Vec<Mark> {
    let mut out = Vec::new();
    for m in program.modules.iter().filter(|m| m.package != STD) {
        let line = |word: Span, to: Span| {
            let text = &sources.file(m.file).text[word.lo as usize..to.hi as usize];
            text.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .replace("( ", "(")
                .replace(" )", ")")
        };
        if m.c.is_some() {
            out.extend(m.signed.iter().map(|at| {
                let text = &sources.file(at.file).text;
                let end = text[at.lo as usize..].find('\n');
                let text =
                    &text[at.lo as usize..][..end.unwrap_or(at.hi as usize - at.lo as usize)];
                Mark {
                    package: m.package,
                    at: *at,
                    text: text.split('#').next().unwrap_or(text).trim().to_string(),
                    is_fn: false,
                }
            }));
            continue;
        }
        let u = &m.ast.unsafes;
        let signed = u.signed.iter().map(|x| (x, false));
        for ((word, to), is_fn) in signed.chain(u.fns.iter().map(|x| (x, true))) {
            out.push(Mark {
                package: m.package,
                at: *word,
                text: line(*word, *to),
                is_fn,
            });
        }
    }
    out.sort_by(|a, b| {
        let file = |m: &Mark| sources.file(m.at.file).display.clone();
        (a.package, file(a), a.at.lo).cmp(&(b.package, file(b), b.at.lo))
    });
    out
}
