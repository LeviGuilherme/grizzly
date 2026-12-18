//! Removes the bounds checks that cannot fail, in the three cases Chapter 6
//! promises (FR-052):
//!
//! - `for (x in a)` reads the elements without positions (nothing to do here);
//! - `data[i & 63]` on an array of 64 elements: the mask keeps the position in
//!   range when the length is a power of two;
//! - a position guarded by a condition, as in `if (i < a.len()) { a[i] }`, or
//!   the variable of `for (i in 0..a.len())`, while neither the position nor
//!   the slice changes.
//!
//! It also uses what Chapter 12 promises: a value of a type with a range is
//! inside it, and a parameter that is never assigned keeps what the contract
//! says about it. A position whose values are all inside the array needs no
//! check, and neither does `+`, `-` or `*` whose result always fits.
//!
//! Facts about a variable or a path of fields (`queue.count`) come from the
//! guards of `if` and `while`, from the negation of a condition after a branch
//! that leaves (`if (i >= xs.len()) { return; }`), from the value a variable
//! or field is given, and from `x != n` at an end of what is known of `x`. A
//! fact holds while no statement changes its subject: an assignment, `&` of
//! it or of a path that contains it, `take`, or, for a field, any call that
//! receives its variable. `e % n` of a value that is not negative is below
//! `n`, and `e % s.len()` is a position of `s`, since a length of zero traps
//! in the remainder first.

use crate::ast::{ArithMode, BinOp};
use crate::sigs::Sigs;
use crate::tast::*;
use crate::types::Ty;

pub fn prove(sigs: &Sigs, fns: &mut [TFn]) {
    for f in fns {
        let mut known: Vec<Option<(i128, i128)>> = vec![None; f.locals.len()];
        if let Some(c) = &f.contract {
            let changed = Changes::of(&f.body);
            let mut facts = Vec::new();
            contract_facts(c, &mut facts);
            for (id, lo, hi) in facts {
                if !f.params.contains(&id) || changed.hits(&Subject::local(id)) {
                    continue;
                }
                let Some(full) = type_range(sigs, &f.locals[id].ty) else {
                    continue;
                };
                let cur = known[id].unwrap_or(full);
                known[id] = Some((cur.0.max(lo), cur.1.min(hi)));
            }
        }
        let p = Prover { sigs, known };
        p.stmts(&mut f.body, &[]);
    }
}

/// The smallest and largest value of an integer type, or of a type with a
/// range.
fn type_range(sigs: &Sigs, ty: &Ty) -> Option<(i128, i128)> {
    match ty {
        Ty::Int(i) => Some((i.min(), i.max())),
        Ty::Ranged(r) => Some((sigs.ranges[r.0].lo, sigs.ranges[r.0].max)),
        _ => None,
    }
}

/// What a contract says about single parameters: `p <= 100`, `p > 0`,
/// `0 < p`, joined with `&&`. Each fact is a variable and the values it may
/// take, both ends included.
fn contract_facts(c: &TExpr, out: &mut Vec<(LocalId, i128, i128)>) {
    let TExprKind::Binary(op, a, b, _) = &c.kind else {
        return;
    };
    if *op == BinOp::And {
        contract_facts(a, out);
        contract_facts(b, out);
        return;
    }
    let (var, n, op) = match (&strip(a).kind, b.cval, &strip(b).kind, a.cval) {
        (TExprKind::Local(v), Some(n), _, _) => (*v, n, *op),
        (_, _, TExprKind::Local(v), Some(n)) => {
            // `n < p` is `p > n`.
            let flipped = match op {
                BinOp::Lt => BinOp::Gt,
                BinOp::Le => BinOp::Ge,
                BinOp::Gt => BinOp::Lt,
                BinOp::Ge => BinOp::Le,
                other => *other,
            };
            (*v, n, flipped)
        }
        _ => return,
    };
    let (lo, hi) = match op {
        BinOp::Lt => (i128::MIN, n - 1),
        BinOp::Le => (i128::MIN, n),
        BinOp::Gt => (n + 1, i128::MAX),
        BinOp::Ge => (n, i128::MAX),
        BinOp::Eq => (n, n),
        _ => return,
    };
    out.push((var, lo, hi));
}

/// A local variable, or a path of fields from one (`queue.count`).
#[derive(Debug, Clone, PartialEq)]
struct Subject {
    root: LocalId,
    path: Vec<usize>,
}

impl Subject {
    fn local(root: LocalId) -> Subject {
        Subject {
            root,
            path: Vec::new(),
        }
    }

    /// Whether a change to one may change the other: the same variable, and
    /// one path is a prefix of the other.
    fn overlaps(&self, other: &Subject) -> bool {
        let n = self.path.len().min(other.path.len());
        self.root == other.root && self.path[..n] == other.path[..n]
    }
}

/// The subject an expression reads, through fields only: an element of an
/// array is never a subject.
fn subject_of(e: &TExpr) -> Option<Subject> {
    match &strip(e).kind {
        TExprKind::Local(id) => Some(Subject::local(*id)),
        TExprKind::Field(b, i) => {
            let mut s = subject_of(b)?;
            s.path.push(*i);
            Some(s)
        }
        _ => None,
    }
}

/// What a guard, an early exit or a loop tells about an integer subject.
#[derive(Debug, Clone, PartialEq)]
enum Fact {
    /// `lo <= x <= hi`.
    Range(Subject, i128, i128),
    /// `x < s.len()`, the length of a slice variable.
    BelowLen(Subject, LocalId),
}

/// What a list of statements may change.
#[derive(Default)]
struct Changes {
    /// Assigned, lent to a `ref` parameter, taken or declared again.
    places: Vec<Subject>,
    /// Given to a call in any way. A field changes through a `const ref`
    /// only when it is a `@cell`, which never has a fact, but a fact about a
    /// field is dropped anyway.
    passed: Vec<LocalId>,
}

impl Changes {
    fn of(stmts: &[TStmt]) -> Changes {
        let mut c = Changes::default();
        c.stmts(stmts);
        c
    }

    fn hits(&self, s: &Subject) -> bool {
        self.places.iter().any(|p| p.overlaps(s))
            || (!s.path.is_empty() && self.passed.contains(&s.root))
    }

    fn kills(&self, f: &Fact) -> bool {
        match f {
            Fact::Range(s, ..) => self.hits(s),
            Fact::BelowLen(s, l) => self.hits(s) || self.hits(&Subject::local(*l)),
        }
    }

    /// A place written as a whole: its subject, or every variable in it.
    fn place(&mut self, p: &TExpr) {
        match subject_of(p) {
            Some(s) => self.places.push(s),
            None => locals_in(p, &mut |id| self.places.push(Subject::local(id))),
        }
    }

    /// The target of an assignment. A store into an element changes no
    /// subject, as subjects never go through a position.
    fn target(&mut self, p: &TExpr) {
        match &strip(p).kind {
            TExprKind::Index { .. } => {}
            TExprKind::Field(b, _) if subject_of(p).is_none() => self.target(b),
            _ => self.place(p),
        }
    }

    fn args(&mut self, a: &[TExpr]) {
        for x in a {
            locals_in(x, &mut |id| self.passed.push(id));
            self.expr(x);
        }
    }

    fn pat(&mut self, p: &TPat) {
        let mut binds = Vec::new();
        p.binds(&mut binds);
        self.places.extend(binds.into_iter().map(Subject::local));
    }

    fn expr(&mut self, e: &TExpr) {
        use TExprKind as K;
        match &e.kind {
            K::Borrow(b) | K::ToDyn(b) | K::Take(b) => {
                self.place(b);
                self.expr(b);
            }
            K::Call(_, a) | K::CallSwap(_, a) | K::Builtin(_, a) => self.args(a),
            K::DynCall(_, _, r, a) | K::BitMethod(_, r, a) => {
                self.args(std::slice::from_ref(r));
                self.args(a);
            }
            K::FormatInto(t, p, f) => {
                self.args(std::slice::from_ref(t));
                self.expr(p);
                self.expr(f);
            }
            K::InitArray(a) | K::EnumValue(_, _, a) => a.iter().for_each(|x| self.expr(x)),
            K::Field(b, _)
            | K::Len(b)
            | K::Unary(_, b, _)
            | K::Widen(b)
            | K::Shared(_, b)
            | K::ParseNum(b, None)
            | K::Convert(_, b)
            | K::EnumNumber(b)
            | K::EnumFrom(_, b)
            | K::WrapSome(b)
            | K::WrapOk(b)
            | K::WrapErr(b)
            | K::Try(b)
            | K::Unwrap(b, _)
            | K::Checked(b)
            | K::Panic(b) => self.expr(b),
            K::ParseNum(a, Some(b))
            | K::ParseRange(_, a, b)
            | K::Binary(_, a, b, _)
            | K::Within(a, b, _)
            | K::OrElse(a, b)
            | K::TryElse(a, b) => {
                self.expr(a);
                self.expr(b);
            }
            K::OrElseBlock(a, s) | K::TryElseBlock(a, s) => {
                self.expr(a);
                self.stmts(s);
            }
            K::Is(a, p) => {
                self.expr(a);
                self.pat(p);
            }
            K::Index { base, idx, .. } => {
                self.expr(base);
                self.expr(idx);
            }
            K::SliceOf { base, range, .. } => {
                self.expr(base);
                if let Some((l, h)) = range {
                    self.expr(l);
                    self.expr(h);
                }
            }
            K::InitStruct(_, f) => f.iter().for_each(|(_, x)| self.expr(x)),
            K::Print { parts, .. } => self.parts(parts),
            K::Assert { cond, msg, .. } => {
                self.expr(cond);
                self.parts(msg);
            }
            K::Int(_)
            | K::Float(_)
            | K::Bool(_)
            | K::Local(_)
            | K::Str(_)
            | K::Global(_)
            | K::SharedAgain(_)
            | K::Move(_)
            | K::Zero
            | K::Ask(..)
            | K::NoneValue
            | K::OkVoid
            | K::ValueParam(_)
            | K::Error => {}
        }
    }

    fn parts(&mut self, parts: &[FmtPart]) {
        for p in parts {
            if let FmtPart::Value(v) = p {
                self.expr(v);
            }
        }
    }

    fn stmts(&mut self, stmts: &[TStmt]) {
        for s in stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &TStmt) {
        match s {
            TStmt::Let(id, e, _) => {
                self.places.push(Subject::local(*id));
                self.expr(e);
            }
            TStmt::Expr(e, _) | TStmt::Discard(e, _) | TStmt::Return(Some(e), _) => self.expr(e),
            TStmt::Assign(p, _, v, _) => {
                self.target(p);
                self.expr(p);
                self.expr(v);
            }
            TStmt::If(c, t, e, _) => {
                self.expr(c);
                self.stmts(t);
                self.stmts(e);
            }
            TStmt::While(c, b, _) => {
                self.expr(c);
                self.stmts(b);
            }
            TStmt::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                self.places.push(Subject::local(*var));
                self.expr(start);
                self.expr(end);
                self.stmts(body);
            }
            TStmt::ForEach {
                var, iter, body, ..
            } => {
                self.places.push(Subject::local(*var));
                self.expr(iter);
                self.stmts(body);
            }
            TStmt::Defer(s, _) => self.stmt(s),
            TStmt::Block(b, _) => self.stmts(b),
            TStmt::Switch {
                scrutinee, cases, ..
            } => {
                self.expr(scrutinee);
                for c in cases {
                    c.pats.iter().for_each(|p| self.pat(p));
                    self.stmts(&c.body);
                }
            }
            TStmt::Break(_) | TStmt::Continue(_) | TStmt::Return(None, _) => {}
        }
    }
}

/// Every variable an expression names.
fn locals_in(e: &TExpr, f: &mut dyn FnMut(LocalId)) {
    match &e.kind {
        TExprKind::Local(id) | TExprKind::Move(id) => f(*id),
        TExprKind::Field(b, _)
        | TExprKind::Widen(b)
        | TExprKind::Borrow(b)
        | TExprKind::ToDyn(b) => locals_in(b, f),
        TExprKind::Index { base, .. } | TExprKind::SliceOf { base, .. } => locals_in(base, f),
        _ => {}
    }
}

/// Whether a list of statements never reaches its end.
fn exits(stmts: &[TStmt]) -> bool {
    match stmts.last() {
        Some(TStmt::Return(..) | TStmt::Break(_) | TStmt::Continue(_)) => true,
        Some(TStmt::Expr(e, _)) => matches!(e.kind, TExprKind::Panic(_)),
        Some(TStmt::Block(b, _)) => exits(b),
        Some(TStmt::If(_, t, e, _)) => exits(t) && exits(e),
        _ => false,
    }
}

struct Prover<'a> {
    sigs: &'a Sigs,
    /// The values each parameter may take, from the contract.
    known: Vec<Option<(i128, i128)>>,
}

impl Prover<'_> {
    fn stmts(&self, list: &mut [TStmt], facts: &[Fact]) {
        let mut facts = facts.to_vec();
        for s in list {
            // A fact holds in a statement that never changes its subject.
            facts = self.kept(std::slice::from_ref(s), &facts);
            self.stmt(s, &facts);
            // A variable or field given a value holds what the value may be.
            let given = match s {
                TStmt::Let(id, v, _) => Some((Subject::local(*id), &*v)),
                TStmt::Assign(p, None, v, _) => self.subject(p).map(|x| (x, &*v)),
                _ => None,
            };
            if let Some((x, v)) = given {
                if let Some((lo, hi)) = self.interval(v, &facts) {
                    facts.push(Fact::Range(x, lo, hi));
                }
            }
            // After `if (c) { return; }` the rest runs only when `c` is false,
            // and after `if (c) { ... } else { return; }` only when it is true.
            if let TStmt::If(c, t, e, _) = s {
                let more = match (exits(t), exits(e)) {
                    (true, false) => self.kept(e, &self.negated(c, &facts)),
                    (false, true) => self.kept(t, &self.guards(c, &facts)),
                    _ => Vec::new(),
                };
                facts.extend(more);
            }
        }
    }

    /// Facts that still hold inside `body`: the ones about subjects the body
    /// never changes.
    fn kept(&self, body: &[TStmt], facts: &[Fact]) -> Vec<Fact> {
        let changes = Changes::of(body);
        facts
            .iter()
            .filter(|f| !changes.kills(f))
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
                inner.extend(self.guards(c, facts));
                let inner = self.kept(t, &inner);
                self.stmts(t, &inner);
                let mut outer = facts.to_vec();
                outer.extend(self.negated(c, facts));
                let outer = self.kept(e, &outer);
                self.stmts(e, &outer);
            }
            TStmt::While(c, b, _) => {
                self.expr(c, facts);
                let mut inner = facts.to_vec();
                inner.extend(self.guards(c, facts));
                let inner = self.kept(b, &inner);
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
                let x = Subject::local(*var);
                if let Some((lo, _)) = self.interval(start, facts) {
                    match (&end.kind, end.cval) {
                        (_, Some(n)) => inner.push(Fact::Range(x, lo, n - 1)),
                        (TExprKind::Len(b), None) => {
                            if let TExprKind::Local(s) = b.kind {
                                inner.push(Fact::Range(x.clone(), lo, i128::MAX));
                                inner.push(Fact::BelowLen(x, s));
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
    fn guards(&self, c: &TExpr, facts: &[Fact]) -> Vec<Fact> {
        let mut out = Vec::new();
        self.when(c, true, facts, &mut out);
        self.after(c, out)
    }

    /// The facts a condition proves when it is false.
    fn negated(&self, c: &TExpr, facts: &[Fact]) -> Vec<Fact> {
        let mut out = Vec::new();
        self.when(c, false, facts, &mut out);
        self.after(c, out)
    }

    /// The facts of a condition that still hold once all of it ran: a later
    /// part of it may change what an earlier one compared (`i < 8 && f(&i)`).
    fn after(&self, c: &TExpr, facts: Vec<Fact>) -> Vec<Fact> {
        let mut changes = Changes::default();
        changes.expr(c);
        facts.into_iter().filter(|f| !changes.kills(f)).collect()
    }

    /// The subject an expression reads, if a fact may be kept about it: a
    /// `@cell` field changes through any `const ref` to its struct, held
    /// anywhere, so it never has one.
    fn subject(&self, e: &TExpr) -> Option<Subject> {
        let mut at = strip(e);
        while let TExprKind::Field(b, i) = &at.kind {
            if let Ty::Struct(s) = &b.ty {
                if self.sigs.structs[s.0].fields[*i].cell {
                    return None;
                }
            }
            at = strip(b);
        }
        subject_of(e)
    }

    /// The facts `c == holds` proves: `a && b` true, or `a || b` false, gives
    /// the facts of both sides.
    fn when(&self, c: &TExpr, holds: bool, facts: &[Fact], out: &mut Vec<Fact>) {
        let TExprKind::Binary(op, a, b, _) = &c.kind else {
            if let TExprKind::Unary(crate::ast::UnOp::Not, x, _) = &c.kind {
                self.when(x, !holds, facts, out);
            }
            return;
        };
        match (op, holds) {
            (BinOp::And, true) | (BinOp::Or, false) => {
                self.when(a, holds, facts, out);
                self.when(b, holds, facts, out);
                return;
            }
            (BinOp::And | BinOp::Or, _) => return,
            _ => {}
        }
        // The comparison that holds, with the subject on the left.
        let op = if holds { *op } else { negate(*op) };
        let (x, op, other) = match (self.subject(a), self.subject(b)) {
            (Some(x), _) if self.is_int(a) && (b.cval.is_some() || self.len_of(b).is_some()) => {
                (x, op, b)
            }
            (_, Some(x)) if self.is_int(b) && a.cval.is_some() => (x, flip(op), a),
            _ => return,
        };
        if let Some(n) = other.cval {
            let r = match op {
                BinOp::Lt => Some((i128::MIN, n - 1)),
                BinOp::Le => Some((i128::MIN, n)),
                BinOp::Gt => Some((n + 1, i128::MAX)),
                BinOp::Ge => Some((n, i128::MAX)),
                BinOp::Eq => Some((n, n)),
                // `x != n` cuts an end of what is known of `x`.
                BinOp::Ne => match self.range_of(&x, a_or_b(a, b, &x), facts) {
                    Some((lo, hi)) if hi == n => Some((lo, n - 1)),
                    Some((lo, hi)) if lo == n => Some((n + 1, hi)),
                    _ => None,
                },
                _ => None,
            };
            if let Some((lo, hi)) = r {
                out.push(Fact::Range(x, lo, hi));
            }
        } else if let (Some(s), BinOp::Lt) = (self.len_of(other), op) {
            out.push(Fact::BelowLen(x, s));
        }
    }

    fn is_int(&self, e: &TExpr) -> bool {
        type_range(self.sigs, &e.ty).is_some()
    }

    /// The slice variable whose length `e` is.
    fn len_of(&self, e: &TExpr) -> Option<LocalId> {
        match &strip(e).kind {
            TExprKind::Len(s) => match s.kind {
                TExprKind::Local(s) => Some(s),
                _ => None,
            },
            _ => None,
        }
    }

    /// What is known of a subject read by `e`.
    fn range_of(&self, x: &Subject, e: &TExpr, facts: &[Fact]) -> Option<(i128, i128)> {
        let (mut lo, mut hi) = type_range(self.sigs, &strip(e).ty)?;
        if x.path.is_empty() {
            if let Some((l, h)) = self.known.get(x.root).copied().flatten() {
                lo = lo.max(l);
                hi = hi.min(h);
            }
        }
        for f in facts {
            if let Fact::Range(s, l, h) = f {
                if s == x {
                    lo = lo.max(*l);
                    hi = hi.min(*h);
                }
            }
        }
        Some((lo, hi))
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
            TExprKind::Call(_, a)
            | TExprKind::CallSwap(_, a)
            | TExprKind::Builtin(_, a)
            | TExprKind::InitArray(a) => a.iter_mut().for_each(|x| self.expr(x, facts)),
            TExprKind::BitMethod(_, r, a) | TExprKind::DynCall(_, _, r, a) => {
                self.expr(r, facts);
                a.iter_mut().for_each(|x| self.expr(x, facts));
            }
            TExprKind::FormatInto(t, p, f) => {
                self.expr(t, facts);
                self.expr(p, facts);
                self.expr(f, facts);
            }
            TExprKind::Field(b, _)
            | TExprKind::Len(b)
            | TExprKind::Borrow(b)
            | TExprKind::ToDyn(b)
            | TExprKind::Unary(_, b, _)
            | TExprKind::Widen(b)
            | TExprKind::Shared(_, b)
            | TExprKind::ParseNum(b, _)
            | TExprKind::ParseRange(_, b, _)
            | TExprKind::Convert(_, b) => self.expr(b, facts),
            TExprKind::SliceOf { base, range, .. } => {
                self.expr(base, facts);
                if let Some((l, h)) = range {
                    self.expr(l, facts);
                    self.expr(h, facts);
                }
            }
            TExprKind::Binary(_, a, b, _) | TExprKind::Within(a, b, _) => {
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
        // An operation whose result always fits needs no overflow check.
        if let TExprKind::Binary(BinOp::Add | BinOp::Sub | BinOp::Mul, _, _, ArithMode::Checked) =
            &e.kind
        {
            if self.fits(e, facts) {
                if let TExprKind::Binary(_, _, _, mode) = &mut e.kind {
                    *mode = ArithMode::Wrap;
                }
            }
        }
    }

    /// Whether `+`, `-` or `*` always gives a value of its type.
    fn fits(&self, e: &TExpr, facts: &[Fact]) -> bool {
        let (TExprKind::Binary(op, a, b, _), Some(it)) = (&e.kind, e.ty.as_int()) else {
            return false;
        };
        let (Some((al, ah)), Some((bl, bh))) = (self.interval(a, facts), self.interval(b, facts))
        else {
            return false;
        };
        let ends = match op {
            BinOp::Add => [al.checked_add(bl), ah.checked_add(bh), None, None],
            BinOp::Sub => [al.checked_sub(bh), ah.checked_sub(bl), None, None],
            _ => [
                al.checked_mul(bl),
                al.checked_mul(bh),
                ah.checked_mul(bl),
                ah.checked_mul(bh),
            ],
        };
        let n = if *op == BinOp::Mul { 4 } else { 2 };
        ends[..n].iter().all(|v| v.is_some_and(|v| it.fits(v)))
    }

    /// The values an integer expression may take, both ends included.
    fn interval(&self, e: &TExpr, facts: &[Fact]) -> Option<(i128, i128)> {
        if let Some(v) = e.cval {
            return Some((v, v));
        }
        let full = type_range(self.sigs, &e.ty)?;
        let inner = match &e.kind {
            TExprKind::Widen(x) => self.interval(x, facts),
            TExprKind::Local(_) | TExprKind::Field(..) => {
                let x = self.subject(e)?;
                self.range_of(&x, e, facts)
            }
            // A checked result is in its type, or the program stopped.
            TExprKind::Binary(op @ (BinOp::Add | BinOp::Sub | BinOp::Mul), a, b, m)
                if *m != ArithMode::Wrap || self.fits(e, facts) =>
            {
                let ((al, ah), (bl, bh)) = (self.interval(a, facts)?, self.interval(b, facts)?);
                let ends: Vec<i128> = match op {
                    BinOp::Add => vec![al.saturating_add(bl), ah.saturating_add(bh)],
                    BinOp::Sub => vec![al.saturating_sub(bh), ah.saturating_sub(bl)],
                    _ => vec![
                        al.saturating_mul(bl),
                        al.saturating_mul(bh),
                        ah.saturating_mul(bl),
                        ah.saturating_mul(bh),
                    ],
                };
                let lo = ends.iter().copied().min()?;
                let hi = ends.iter().copied().max()?;
                Some((lo, hi))
            }
            // A remainder of a value that is not negative by one that is
            // positive is below the divisor.
            TExprKind::Binary(BinOp::Rem, a, b, _) => {
                let ((al, ah), (bl, bh)) = (self.interval(a, facts)?, self.interval(b, facts)?);
                (al >= 0 && bl > 0).then(|| (0, ah.min(bh - 1)))
            }
            _ => None,
        };
        Some(match inner {
            Some((lo, hi)) => (lo.max(full.0), hi.min(full.1)),
            None => full,
        })
    }

    fn in_range(&self, base: &TExpr, idx: &TExpr, len: Option<u64>, facts: &[Fact]) -> bool {
        // Every value the position may take is inside the array.
        let span = self.interval(idx, facts);
        if let (Some(n), Some((lo, hi))) = (len, span) {
            if lo >= 0 && hi < n as i128 {
                return true;
            }
        }
        let not_negative = span.is_some_and(|(lo, _)| lo >= 0);
        let idx = strip(idx);
        // `i & (n - 1)` on an array of `n` elements, `n` a power of two.
        if let (Some(n), TExprKind::Binary(BinOp::BitAnd, a, b, _)) = (len, &idx.kind) {
            let mask = a.cval.or(b.cval);
            let unsigned = matches!(idx.ty, Ty::Int(i) if !i.signed());
            if n.is_power_of_two() && mask == Some(n as i128 - 1) && unsigned {
                return true;
            }
        }
        let TExprKind::Local(b) = base.kind else {
            return false;
        };
        if len.is_some() || !not_negative {
            return false;
        }
        // `e % s.len()` on the slice `s`: a length of zero traps in the
        // remainder first.
        if let TExprKind::Binary(BinOp::Rem, a, d, _) = &idx.kind {
            let a_ok = self.interval(a, facts).is_some_and(|(lo, _)| lo >= 0);
            return a_ok && self.len_of(d) == Some(b);
        }
        let Some(x) = subject_of(idx) else {
            return false;
        };
        facts
            .iter()
            .any(|f| matches!(f, Fact::BelowLen(v, s) if *v == x && *s == b))
    }
}

/// `a op b` false is `a negate(op) b` true.
fn negate(op: BinOp) -> BinOp {
    match op {
        BinOp::Lt => BinOp::Ge,
        BinOp::Le => BinOp::Gt,
        BinOp::Gt => BinOp::Le,
        BinOp::Ge => BinOp::Lt,
        BinOp::Eq => BinOp::Ne,
        BinOp::Ne => BinOp::Eq,
        other => other,
    }
}

/// `a op b` is `b flip(op) a`.
fn flip(op: BinOp) -> BinOp {
    match op {
        BinOp::Lt => BinOp::Gt,
        BinOp::Le => BinOp::Ge,
        BinOp::Gt => BinOp::Lt,
        BinOp::Ge => BinOp::Le,
        other => other,
    }
}

/// Of the two sides of a comparison, the one that reads the subject.
fn a_or_b<'e>(a: &'e TExpr, b: &'e TExpr, x: &Subject) -> &'e TExpr {
    if subject_of(a).as_ref() == Some(x) {
        a
    } else {
        b
    }
}

/// An index widened to `usize` is still the same variable.
fn strip(e: &TExpr) -> &TExpr {
    match &e.kind {
        TExprKind::Widen(x) => strip(x),
        _ => e,
    }
}
