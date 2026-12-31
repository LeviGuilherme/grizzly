//! What a program with raw pointers may change with no name for it
//! (Chapter 30): a write through a `Ptr`, and all that may run one. After
//! such a step `bounds` keeps only what it knows of variables whose address
//! nothing took, so no check is left out for a value that a pointer changed.
//! A program without raw pointers has none of it.

use std::collections::{HashMap, HashSet};

use crate::ast::BinOp;
use crate::changes::{runs, Found, Runs};
use crate::sigs::{Sigs, Wild};
use crate::tast::*;
use crate::types::{ParamMode, StructId, Ty};

impl Wild {
    pub fn find(sigs: &Sigs, fns: &[TFn]) -> Wild {
        let mut out = Wild::default();
        let made = sigs.instances.iter();
        out.any = made
            .map(|i| i.template)
            .any(|t| sigs.pointer_template(t).is_some());
        if !out.any {
            return out;
        }
        // A function of C may write in every place whose address it has.
        let of_c = sigs.fns.all().filter(|(_, f)| f.c.is_some());
        let mut work: Vec<usize> = of_c.map(|(id, _)| id).collect();
        let mut callers: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut ended = Vec::new();
        for f in fns {
            let mut found = Found::default();
            found.function(sigs, f);
            let mut wild = found.end_unknown;
            each_expr(&f.body, &mut |e| wild |= itself(sigs, e));
            if wild {
                work.push(f.id);
            }
            if found.end_unknown {
                out.ends.insert(f.id);
            }
            for g in found.calls {
                callers.entry(g).or_default().push(f.id);
            }
            ended.push((f.id, found.ended));
        }
        while let Some(g) = work.pop() {
            if out.fns.insert(g) {
                work.extend(callers.get(&g).into_iter().flatten());
            }
        }
        for (f, drops) in ended {
            if drops.iter().any(|g| out.fns.contains(g)) {
                out.ends.insert(f);
            }
        }
        out
    }

    /// Whether an expression, without its parts, may write through a pointer.
    pub fn of(&self, sigs: &Sigs, e: &TExpr) -> bool {
        self.any
            && match runs(sigs, e) {
                Runs::Fn(f) => self.fns.contains(&f),
                _ => itself(sigs, e),
            }
    }

    /// Whether a value that ends inside a function may do it.
    pub fn of_ends(&self, f: usize) -> bool {
        self.ends.contains(&f)
    }

    /// The variables of a function that a pointer may reach: the ones whose
    /// address was taken in any way, and the names of a place of another
    /// function.
    pub fn reached(&self, sigs: &Sigs, f: &TFn) -> HashSet<LocalId> {
        let mut out = HashSet::new();
        if !self.any {
            return out;
        }
        for (id, l) in f.locals.iter().enumerate() {
            let elsewhere = !matches!(l.ty, Ty::Slice(..)) && sigs.holds_refs(&l.ty);
            if l.by_ref || l.pool || elsewhere {
                out.insert(id);
            }
        }
        each_expr(&f.body, &mut |e| match &e.kind {
            TExprKind::Borrow(b)
            | TExprKind::ToDyn(b)
            | TExprKind::Take(b)
            | TExprKind::FormatInto(b, ..)
            | TExprKind::SliceOf { base: b, .. } => {
                // The elements of a slice are not in the variable.
                if !matches!(b.ty, Ty::Slice(..)) || !matches!(e.kind, TExprKind::SliceOf { .. }) {
                    named_in(b, &mut |id| {
                        out.insert(id);
                    });
                }
            }
            TExprKind::Builtin(Builtin::MemAddress(_), args) => {
                args.iter().for_each(|a| {
                    named_in(a, &mut |id| {
                        out.insert(id);
                    })
                });
            }
            TExprKind::Call(g, args) | TExprKind::CallSwap(g, args) => {
                for (a, p) in args.iter().zip(&sigs.fns[*g].params) {
                    if p.mode != ParamMode::Value {
                        named_in(a, &mut |id| {
                            out.insert(id);
                        });
                    }
                }
            }
            _ => {}
        });
        out
    }

    /// The structs that a pointer may read or write whole, whose private
    /// fields may then have any value.
    pub fn structs(&self, sigs: &Sigs) -> HashSet<usize> {
        let mut out = HashSet::new();
        if !self.any {
            return out;
        }
        for s in 0..sigs.structs.len() {
            let Some((ty, _)) = sigs.pointer(&Ty::Struct(StructId(s))) else {
                continue;
            };
            out.extend(sigs.owned_parts(ty).iter().filter_map(|t| match t {
                Ty::Struct(s) => Some(s.0),
                _ => None,
            }));
        }
        out
    }

    /// Whether the statements may do it, or may run a function that does.
    pub fn in_any(&self, sigs: &Sigs, stmts: &[TStmt]) -> bool {
        let mut found = false;
        if self.any {
            each_expr(stmts, &mut |e| found |= self.of(sigs, e));
        }
        found
    }
}

/// Whether the expression may write through a pointer by what it is, for
/// all but a call of a known function. Who waits lets the other tasks run.
fn itself(sigs: &Sigs, e: &TExpr) -> bool {
    let of_the_program = |ty: &Ty| {
        let part = |t: &Ty| matches!(t, Ty::Struct(_) | Ty::Enum(_) | Ty::Param(..));
        sigs.owned_parts(ty).iter().any(part)
    };
    match &e.kind {
        TExprKind::DynCall(..) => true,
        TExprKind::CallFn(..) => !matches!(runs(sigs, e), Runs::Fn(_)),
        TExprKind::Builtin(b, args) => match b {
            Builtin::MemPointerWrite | Builtin::Task(_) => true,
            Builtin::Hash | Builtin::MemDropEach | Builtin::MemClearEach | Builtin::MemDiscard => {
                args.iter().any(|a| match &a.ty {
                    Ty::Slice(t, _) => of_the_program(t),
                    t => of_the_program(t),
                })
            }
            // The allocator is a `dyn`.
            Builtin::MemRenew => true,
            _ => false,
        },
        TExprKind::Binary(BinOp::Eq | BinOp::Ne, a, ..) => of_the_program(&a.ty),
        TExprKind::Print { parts, .. } => parts.iter().any(|p| match p {
            FmtPart::Value(v, _) => of_the_program(&v.ty),
            _ => false,
        }),
        TExprKind::FormatInto(..) => true,
        _ => false,
    }
}
