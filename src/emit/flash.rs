//! The constants that stay in the program memory of a chip whose slices
//! cannot say which memory they name (`specs/037-boards`, rule 19): the ones
//! the program reads only by position. The others are copied to the working
//! memory at the start.

use std::collections::{HashMap, HashSet};

use super::board::is_small;
use super::{const_in_memory, FnEmitter};
use crate::bounds::each_stmt;
use crate::sigs::Sigs;
use crate::tast::{each_expr, each_part, TExpr, TExprKind, TFn, TStmt};
use crate::types::Ty;

/// The constant a place is part of, and nothing else than fields and
/// positions of arrays on the way.
fn constant(e: &TExpr) -> Option<usize> {
    match &e.kind {
        TExprKind::Global(c) => Some(*c),
        TExprKind::Field(b, _) => constant(b),
        TExprKind::Index { base, len, .. } => len.and(constant(base)),
        _ => None,
    }
}

/// Whether C reads a value of the type with an instruction of its own, and
/// not as a copy of memory, which Clang does from the wrong one.
fn is_number(sigs: &Sigs, ty: &Ty) -> bool {
    match ty {
        Ty::Int(_) | Ty::Float(_) | Ty::Bool | Ty::Ranged(_) => true,
        Ty::Enum(e) => !sigs.enums[e.0].has_data(),
        _ => false,
    }
}

/// The value a statement copies whole into a variable, by the runtime.
fn copied(s: &TStmt) -> Option<&TExpr> {
    match s {
        TStmt::Let(_, e, _) => Some(e),
        TStmt::ForEach { iter, .. } => Some(iter),
        _ => None,
    }
}

/// The constants that stay in the program memory: each time one is named, it
/// is in a read this module knows. A use it does not know keeps the constant
/// in the working memory, where every use is right.
pub(super) fn in_flash(sigs: &Sigs, fns: &[TFn]) -> HashSet<usize> {
    if !is_small(crate::target::current()) {
        return HashSet::new();
    }
    let mut left: HashMap<usize, isize> = HashMap::new();
    let mut count = |c: Option<usize>, by: isize| {
        if let Some(c) = c {
            *left.entry(c).or_default() += by;
        }
    };
    let mut part = |e: &TExpr| {
        if let TExprKind::Global(c) = e.kind {
            count(Some(c), 1);
        }
        if is_number(sigs, &e.ty) {
            count(constant(e), -1);
        }
        match &e.kind {
            // The address of a place, and not its value.
            TExprKind::Borrow(b) | TExprKind::ToDyn(b) if is_number(sigs, &b.ty) => {
                count(constant(b), 1);
            }
            _ => {}
        }
    };
    let mut copies = Vec::new();
    for f in fns {
        if let Some(c) = &f.contract {
            each_part(c, &mut |e| part(e));
        }
        each_expr(&f.body, &mut |e| part(e));
        each_stmt(&f.body, &mut |s| {
            if let Some(e) = copied(s).filter(|e| !is_number(sigs, &e.ty)) {
                copies.extend(constant(e));
            }
        });
    }
    copies.into_iter().for_each(|c| count(Some(c), -1));
    left.into_iter()
        .filter(|(c, n)| *n == 0 && const_in_memory(sigs, *c) && !sigs.consts[*c].global)
        .map(|(c, _)| c)
        .collect()
}

impl FnEmitter<'_> {
    /// Whether values of `ty` read from this place are copied by the runtime
    /// from the program memory.
    pub(super) fn is_in_flash(&self, e: &TExpr, ty: &Ty) -> bool {
        !is_number(self.sigs, ty) && constant(e).is_some_and(|c| self.sites.flash.contains(&c))
    }

    /// Declares `name` with the value of a place of the program memory.
    pub(super) fn copy_flash(&mut self, ty: &str, name: &str, place: &str) {
        self.line(&format!("{ty} {name};"));
        self.line(&format!(
            "grz_flash_copy(&{name}, &{place}, sizeof {name});"
        ));
    }
}
