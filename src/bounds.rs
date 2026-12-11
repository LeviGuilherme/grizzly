//! Removes the bounds checks that cannot fail, in the three cases Chapter 6
//! promises (FR-052):
//!
//! - `for (x in a)` reads the elements without positions (nothing to do here);
//! - `data[i & 63]` on an array of 64 elements: the mask keeps the position in
//!   range when the length is a power of two;
//! - a position guarded by a condition, as in `if (i < a.len()) { a[i] }`, or
//!   the variable of `for (i in 0..a.len())`, while neither the position nor
//!   the slice changes.

use crate::ast::BinOp;
use crate::tast::*;
use crate::types::Ty;

pub fn prove(fns: &mut [TFn]) {
    for f in fns {
        let unsigned: Vec<bool> = f
            .locals
            .iter()
            .map(|l| matches!(l.ty, Ty::Int(i) if !i.signed()))
            .collect();
        let p = Prover { unsigned };
        p.stmts(&mut f.body, &[]);
    }
}

/// What a guard tells about a variable used as a position.
#[derive(Debug, Clone, PartialEq)]
enum Fact {
    /// `i < n`, a number.
    Below(LocalId, i128),
    /// `i < s.len()`, the length of a slice variable.
    BelowLen(LocalId, LocalId),
}

impl Fact {
    fn var(&self) -> LocalId {
        match self {
            Fact::Below(i, _) | Fact::BelowLen(i, _) => *i,
        }
    }
}

struct Prover {
    unsigned: Vec<bool>,
}

impl Prover {
    fn stmts(&self, list: &mut [TStmt], facts: &[Fact]) {
        for s in list {
            self.stmt(s, facts);
        }
    }

    /// Facts that still hold inside `body`: the ones about variables the
    /// body never changes.
    fn kept(&self, body: &[TStmt], facts: &[Fact]) -> Vec<Fact> {
        let mut changed = Vec::new();
        assigned(body, &mut changed);
        facts
            .iter()
            .filter(|f| {
                !changed.contains(&f.var())
                    && match f {
                        Fact::BelowLen(_, s) => !changed.contains(s),
                        Fact::Below(..) => true,
                    }
            })
            .cloned()
            .collect()
    }

    fn stmt(&self, s: &mut TStmt, facts: &[Fact]) {
        match s {
            TStmt::Let(_, e, _) | TStmt::Expr(e, _) | TStmt::Discard(e, _) => self.expr(e, facts),
            TStmt::Return(Some(e), _) => self.expr(e, facts),
            TStmt::Assign(p, _, v, _) => {
                self.expr(p, facts);
                self.expr(v, facts);
            }
            TStmt::If(c, t, e, _) => {
                self.expr(c, facts);
                let mut inner = facts.to_vec();
                self.guards(c, &mut inner);
                let inner = self.kept(t, &inner);
                self.stmts(t, &inner);
                let outer = self.kept(e, facts);
                self.stmts(e, &outer);
            }
            TStmt::While(c, b, _) => {
                self.expr(c, facts);
                let inner = self.kept(b, facts);
                self.stmts(b, &inner);
            }
            TStmt::For {
                var,
                rev: _,
                start,
                end,
                body,
                ..
            } => {
                self.expr(start, facts);
                self.expr(end, facts);
                let mut inner = facts.to_vec();
                let from_zero = start.cval.is_some_and(|v| v >= 0) || self.unsigned[*var];
                if from_zero {
                    match (&end.kind, end.cval) {
                        (_, Some(n)) => inner.push(Fact::Below(*var, n)),
                        (TExprKind::Len(b), None) => {
                            if let TExprKind::Local(s) = b.kind {
                                inner.push(Fact::BelowLen(*var, s));
                            }
                        }
                        _ => {}
                    }
                }
                let inner = self.kept(body, &inner);
                self.stmts(body, &inner);
            }
            TStmt::ForEach { iter, body, .. } => {
                self.expr(iter, facts);
                let inner = self.kept(body, facts);
                self.stmts(body, &inner);
            }
            TStmt::Block(b, _) => {
                let inner = self.kept(b, facts);
                self.stmts(b, &inner);
            }
            _ => {}
        }
    }

    /// The facts a condition proves when it is true.
    fn guards(&self, c: &TExpr, out: &mut Vec<Fact>) {
        match &c.kind {
            TExprKind::Binary(BinOp::And, a, b, _) => {
                self.guards(a, out);
                self.guards(b, out);
            }
            TExprKind::Binary(op @ (BinOp::Lt | BinOp::Gt), a, b, _) => {
                let (small, big) = if *op == BinOp::Lt { (a, b) } else { (b, a) };
                let TExprKind::Local(i) = strip(small).kind else {
                    return;
                };
                if !self.unsigned[i] {
                    return;
                }
                match (&big.kind, big.cval) {
                    (_, Some(n)) => out.push(Fact::Below(i, n)),
                    (TExprKind::Len(s), None) => {
                        if let TExprKind::Local(s) = s.kind {
                            out.push(Fact::BelowLen(i, s));
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn expr(&self, e: &mut TExpr, facts: &[Fact]) {
        match &mut e.kind {
            TExprKind::Index {
                base,
                idx,
                len,
                proven,
            } => {
                self.expr(base, facts);
                self.expr(idx, facts);
                *proven = self.in_range(base, idx, *len, facts);
            }
            TExprKind::Call(_, a) | TExprKind::Builtin(_, a) | TExprKind::InitArray(a) => {
                a.iter_mut().for_each(|x| self.expr(x, facts))
            }
            TExprKind::BitMethod(_, r, a) => {
                self.expr(r, facts);
                a.iter_mut().for_each(|x| self.expr(x, facts));
            }
            TExprKind::Field(b, _)
            | TExprKind::Len(b)
            | TExprKind::Borrow(b)
            | TExprKind::Unary(_, b, _)
            | TExprKind::Widen(b)
            | TExprKind::Convert(_, b) => self.expr(b, facts),
            TExprKind::SliceOf { base, range, .. } => {
                self.expr(base, facts);
                if let Some((l, h)) = range {
                    self.expr(l, facts);
                    self.expr(h, facts);
                }
            }
            TExprKind::Binary(_, a, b, _) => {
                self.expr(a, facts);
                self.expr(b, facts);
            }
            TExprKind::InitStruct(_, f) => f.iter_mut().for_each(|(_, x)| self.expr(x, facts)),
            TExprKind::Print { parts, .. } => {
                for p in parts {
                    if let FmtPart::Value(v) = p {
                        self.expr(v, facts);
                    }
                }
            }
            _ => {}
        }
    }

    fn in_range(&self, base: &TExpr, idx: &TExpr, len: Option<u64>, facts: &[Fact]) -> bool {
        let idx = strip(idx);
        // `i & (n - 1)` on an array of `n` elements, `n` a power of two.
        if let (Some(n), TExprKind::Binary(BinOp::BitAnd, a, b, _)) = (len, &idx.kind) {
            let mask = a.cval.or(b.cval);
            let unsigned = matches!(idx.ty, Ty::Int(i) if !i.signed());
            if n.is_power_of_two() && mask == Some(n as i128 - 1) && unsigned {
                return true;
            }
        }
        let TExprKind::Local(i) = idx.kind else {
            return false;
        };
        facts.iter().any(|f| match (f, len) {
            (Fact::Below(v, m), Some(n)) => *v == i && *m <= n as i128,
            (Fact::BelowLen(v, s), None) => {
                *v == i && matches!(base.kind, TExprKind::Local(b) if b == *s)
            }
            (Fact::BelowLen(v, s), Some(_)) => {
                // `a.len()` of an array is a number, so this is a slice.
                let _ = (v, s);
                false
            }
            _ => false,
        })
    }
}

/// An index widened to `usize` is still the same variable.
fn strip(e: &TExpr) -> &TExpr {
    match &e.kind {
        TExprKind::Widen(x) => strip(x),
        _ => e,
    }
}

/// The variables a list of statements may change: assigned, or lent to a
/// `ref` parameter.
fn assigned(stmts: &[TStmt], out: &mut Vec<LocalId>) {
    fn expr(e: &TExpr, out: &mut Vec<LocalId>) {
        match &e.kind {
            TExprKind::Borrow(b) => {
                if let TExprKind::Local(id) = b.kind {
                    out.push(id);
                }
                expr(b, out);
            }
            TExprKind::Call(_, a) | TExprKind::Builtin(_, a) | TExprKind::InitArray(a) => {
                a.iter().for_each(|x| expr(x, out))
            }
            TExprKind::BitMethod(_, r, a) => {
                expr(r, out);
                a.iter().for_each(|x| expr(x, out));
            }
            TExprKind::Field(b, _)
            | TExprKind::Len(b)
            | TExprKind::Unary(_, b, _)
            | TExprKind::Widen(b)
            | TExprKind::Convert(_, b) => expr(b, out),
            TExprKind::Index { base, idx, .. } => {
                expr(base, out);
                expr(idx, out);
            }
            TExprKind::SliceOf { base, range, .. } => {
                expr(base, out);
                if let Some((l, h)) = range {
                    expr(l, out);
                    expr(h, out);
                }
            }
            TExprKind::Binary(_, a, b, _) => {
                expr(a, out);
                expr(b, out);
            }
            TExprKind::InitStruct(_, f) => f.iter().for_each(|(_, x)| expr(x, out)),
            TExprKind::Print { parts, .. } => {
                for p in parts {
                    if let FmtPart::Value(v) = p {
                        expr(v, out);
                    }
                }
            }
            _ => {}
        }
    }
    for s in stmts {
        match s {
            TStmt::Let(_, e, _) | TStmt::Expr(e, _) | TStmt::Discard(e, _) => expr(e, out),
            TStmt::Return(Some(e), _) => expr(e, out),
            TStmt::Assign(p, _, v, _) => {
                if let TExprKind::Local(id) = p.kind {
                    out.push(id);
                }
                expr(p, out);
                expr(v, out);
            }
            TStmt::If(c, t, e, _) => {
                expr(c, out);
                assigned(t, out);
                assigned(e, out);
            }
            TStmt::While(c, b, _) => {
                expr(c, out);
                assigned(b, out);
            }
            TStmt::For {
                start, end, body, ..
            } => {
                expr(start, out);
                expr(end, out);
                assigned(body, out);
            }
            TStmt::ForEach { iter, body, .. } => {
                expr(iter, out);
                assigned(body, out);
            }
            TStmt::Block(b, _) => assigned(b, out),
            _ => {}
        }
    }
}
