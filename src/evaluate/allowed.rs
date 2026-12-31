//! Whether a function may run while compiling, whatever its arguments are: a
//! contract calls no other (Chapter 12). The evaluation of a constant finds
//! out by running it; here every path counts.

use std::collections::HashSet;

use super::answers::{callee, reason, written};
use super::*;
use crate::diag::Diagnostic;
use crate::span::SourceMap;

/// What a call of the library does that the compiler cannot.
pub(super) fn outside(b: Builtin) -> Option<&'static str> {
    Some(match b {
        Builtin::ReadLine
        | Builtin::AskStr
        | Builtin::FsOpen
        | Builtin::FsCreate
        | Builtin::FsWrite
        | Builtin::FsReadLine
        | Builtin::FsRead
        | Builtin::ProgramFile => "reaches outside the program",
        Builtin::MemPad
        | Builtin::MemRenew
        | Builtin::MemDiscard
        | Builtin::SysAlloc
        | Builtin::SysGrow
        | Builtin::SysFree => "asks an allocator for memory",
        Builtin::MemPoolNumber | Builtin::PoolPlace | Builtin::PoolHeld => "uses a pool",
        Builtin::MemAt => "reaches the hardware",
        Builtin::MemAddress(_)
        | Builtin::MemPointerRead
        | Builtin::MemTextThere
        | Builtin::Exported(_)
        | Builtin::MemPointerWrite
        | Builtin::MemPointerAs => "uses the address of a value",
        Builtin::Task(TaskFn::Now | TaskFn::Sleep | TaskFn::Tick) => "depends on time",
        Builtin::Task(_) => "is about tasks",
        _ => return None,
    })
}

struct Walk<'a> {
    sigs: &'a Sigs,
    fns: HashMap<usize, &'a TFn>,
    /// The functions with nothing against them, or being looked at.
    seen: HashSet<usize>,
}

type Against = Option<(Span, &'static str)>;

impl Walk<'_> {
    fn expr(&mut self, e: &TExpr, locals: &[Local]) -> Against {
        let mut calls = None;
        let why = match &e.kind {
            TExprKind::Print { .. } => Some("writes to the screen"),
            TExprKind::Ask(..) => Some("asks a question on the screen"),
            TExprKind::Builtin(b, _) => outside(*b),
            TExprKind::DynCall(..) => Some("is of a `dyn`, which may be of any type"),
            TExprKind::Local(id) if locals.get(*id).is_some_and(|l| l.global || l.pool) => {
                Some("belongs to the module, and not to the function")
            }
            TExprKind::Global(c) if self.sigs.consts[*c].global => {
                Some("belongs to the module, and not to the function")
            }
            TExprKind::Call(f, _) | TExprKind::CallSwap(f, _) => {
                calls = Some(*f);
                self.sigs.fns[*f].is_unsafe.then_some("is `unsafe`")
            }
            _ => None,
        };
        if let Some(why) = why {
            return Some((e.span, why));
        }
        if let (None, Ty::Struct(s)) = (calls, &e.ty) {
            calls = self.sigs.structs[s.0].closure.as_ref().map(|c| c.f);
        }
        calls.and_then(|f| self.function(f))
    }

    fn function(&mut self, f: usize) -> Against {
        if !self.seen.insert(f) {
            return None;
        }
        let body = *self.fns.get(&f)?;
        let mut found = None;
        each_expr(&body.body, &mut |e| {
            if found.is_none() {
                found = self.expr(e, &body.locals);
            }
        });
        found
    }
}

/// The contracts that call what cannot run while compiling.
pub fn contracts(sigs: &Sigs, fns: &[TFn], sources: &SourceMap) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut with = fns.iter().filter(|f| f.contract.is_some()).peekable();
    if with.peek().is_none() {
        return out;
    }
    let mut walk = Walk {
        sigs,
        fns: fns.iter().map(|f| (f.id, f)).collect(),
        seen: HashSet::new(),
    };
    for f in with {
        let mut found = None;
        each_part(f.contract.as_ref().expect("filtered"), &mut |e| {
            if found.is_some() {
                return;
            }
            // Only who calls knows what a function given to this one does.
            let given = matches!(e.kind, TExprKind::Local(_)) && sigs.holds_calls(&e.ty);
            let against = match given {
                true => Some((e.span, "may be any function")),
                false => walk.expr(e, &f.locals),
            };
            if against.is_some() {
                walk.seen.clear();
            }
            found = against.map(|a| (e.span, a));
        });
        let Some((at, (place, why))) = found else {
            continue;
        };
        let name = callee(sources, at).or_else(|| written(sources, at));
        let msg = match name {
            Some(f) => format!("`{f}` cannot run during compilation"),
            None => "this contract cannot run during compilation".to_string(),
        };
        out.push(
            Diagnostic::new("E0901", at, msg)
                .label("used in a contract")
                .note(reason(sources, at, place, why))
                .help("a contract only calls functions that depend on nothing but their arguments"),
        );
    }
    out
}
