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
//!
//! A field read through a variable is also inside the range `fields` proved
//! for it; in its two other modes this pass finds the candidates for those
//! ranges and checks the writes against them. `x op= v` whose result always
//! fits loses its overflow check, and a position `check` built already checked
//! (`list[i]`, checked against the count) stays so.
//!
//! An element of a local array of integers is inside the range of everything
//! the function writes to it (IMP-103): when the array is only read and
//! written by position there, never lent, passed or assigned whole, a first
//! walk joins the value it starts with and what each `a[i] = v` may store,
//! taking every element read as anything of its type, and a second walk
//! gives that range to `a[i]`. A position read from such an array, as in
//! `values[order[i]]`, then needs no check.
//!
//! A position has room in a slice that is a field (`list.data[list.count]`)
//! after a guard, `if (list.count < list.data.len())`, and after a call of a
//! function of the library that says so when it returns (`@after`, IMP-110):
//! `try list.grow(list.count + 1)` leaves `list.count + 1 <= list.data.len()`
//! when `grow` cannot change `list.count`. The room both ways of an `if`
//! leave is there after it.
//!
//! A handle that came from `ids()` in this turn of the loop, or that `has`
//! found good, is good while the variable and who is in the pool do not
//! change (Chapter 24): `Tasks[id]` then compares nothing. What a call does
//! to the pools comes from `changes`.

use crate::ast::{ArithMode, BinOp, UnOp};
use crate::changes::{Changes as Pools, Level, Set};
use crate::fields::{FieldKey, FieldRanges};
use crate::sigs::{ConstVal, Met, Sigs, Wild};
use crate::tast::*;
use crate::types::{IntTy, ParamMode, StructId, Ty};
use std::cell::RefCell;

/// Marks the checks that cannot fail, knowing the proven ranges of fields.
pub fn prove(sigs: &Sigs, fns: &mut [TFn], fields: &FieldRanges) {
    let pools = Pools::find(sigs, fns);
    sigs.wild.replace(Wild::find(sigs, fns));
    run(sigs, fns, fields, &pools, None);
}

/// The ranges fields may have: for each private field compared with a
/// constant or given a remainder, from zero to the largest constant.
pub fn candidates(sigs: &Sigs, fns: &[TFn]) -> FieldRanges {
    let wild = Wild::find(sigs, fns);
    let reached = wild.structs(sigs);
    sigs.wild.replace(wild);
    let audit = RefCell::new(Audit {
        collecting: true,
        ..Audit::default()
    });
    run(
        sigs,
        &mut fns.to_vec(),
        &FieldRanges::new(),
        &Pools::default(),
        Some(&audit),
    );
    audit
        .into_inner()
        .seen
        .into_iter()
        // A range must hold zero, the value every field starts from.
        .filter(|&(k, hi)| hi >= 0 && !reached.contains(&k.0))
        .map(|(k, hi)| (k, (0, hi)))
        .collect()
}

/// The fields of `ranges` some write may leave outside their range, when
/// every field is assumed inside its range wherever it is read.
pub fn audit(sigs: &Sigs, fns: &[TFn], ranges: &FieldRanges) -> Vec<FieldKey> {
    let audit = RefCell::new(Audit::default());
    let pools = Pools::default();
    run(sigs, &mut fns.to_vec(), ranges, &pools, Some(&audit));
    let mut failed = audit.into_inner().failed;
    // A module constant is a value made without a write in any function.
    for c in &sigs.consts {
        const_fields(sigs, &c.ty, &c.value, ranges, &mut failed);
    }
    failed.sort_unstable();
    failed.dedup();
    failed
}

/// The fields of `ranges` a constant value gives a number outside the range.
fn const_fields(
    sigs: &Sigs,
    ty: &Ty,
    value: &ConstVal,
    ranges: &FieldRanges,
    failed: &mut Vec<FieldKey>,
) {
    match (ty, value) {
        (Ty::Struct(s), ConstVal::Struct(fields)) => {
            for (i, v) in fields.iter().enumerate() {
                let Some(v) = v else { continue };
                let key = (s.0, i);
                match (ranges.get(&key), v) {
                    (Some(&(lo, hi)), ConstVal::Int(n)) if *n >= lo && *n <= hi => {}
                    (Some(_), ConstVal::Zero) if ranges[&key].0 <= 0 => {}
                    (Some(_), _) => failed.push(key),
                    (None, v) => {
                        let fty = &sigs.structs[s.0].fields[i].ty;
                        const_fields(sigs, fty, v, ranges, failed);
                    }
                }
            }
        }
        _ => value.each_with(sigs, ty, &mut |t, v| {
            const_fields(sigs, t, v, ranges, failed);
        }),
    }
}

/// What a pass over the program notes about fields.
#[derive(Default)]
struct Audit {
    /// Looking for candidates, rather than checking them.
    collecting: bool,
    /// The largest value each candidate field is compared with, or below
    /// a remainder it is given.
    seen: std::collections::HashMap<FieldKey, i128>,
    /// The fields written with a value that may be outside their range.
    failed: Vec<FieldKey>,
}

fn run(
    sigs: &Sigs,
    fns: &mut [TFn],
    fields: &FieldRanges,
    pools: &Pools,
    audit: Option<&RefCell<Audit>>,
) {
    let promises = promises(sigs, pools, fns);
    let contracts: Contracts = (fns.iter())
        .filter_map(|f| Some((f.id, (f.contract.clone()?, f.params.clone()))))
        .collect();
    sigs.met.borrow_mut().clear();
    for f in fns {
        let mut known: Vec<Option<(i128, i128)>> = vec![None; f.locals.len()];
        if let Some(c) = &f.contract {
            let changed = Changes::of(sigs, pools, &f.body);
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
        let stores = RefCell::new(Stores::default());
        let mut p = Prover {
            sigs,
            known,
            fields,
            pools,
            ended: pools.of_ends(f.id),
            of_pool: sigs.of_pool(f.id),
            audit,
            elems: Default::default(),
            stores: None,
            promises: &promises,
            reached: sigs.wild.borrow().reached(sigs, f),
            wild_ends: sigs.wild.borrow().of_ends(f.id),
            joined: RefCell::new(Vec::new()),
            entry: RefCell::new(Vec::new()),
            f: f.id,
            contracts: &contracts,
            slices: (f.locals.iter())
                .map(|l| matches!(l.ty, Ty::Slice(..)).then(|| l.ty.clone()))
                .collect(),
        };
        // What the contract says holds when the body starts.
        let mut start = Vec::new();
        if let Some(c) = f.contract.as_ref().filter(|_| !p.collecting()) {
            p.when(c, true, &[], &mut start);
        }
        let arrays = local_arrays(sigs, pools, f);
        if !arrays.is_empty() {
            // The first walk: what each store may write, with nothing known
            // of what the arrays hold.
            p.stores = Some(&stores);
            p.stmts(&mut f.body, &start);
            p.stores = None;
            p.elems = element_ranges(&p, f, &arrays, &stores.borrow());
        }
        p.stmts(&mut f.body, &start);
    }
}

/// What the first walk saw written to the elements of local arrays.
#[derive(Default)]
struct Stores {
    /// The statements that store into an element, by their address.
    seen: std::collections::HashSet<usize>,
    /// The join of what was stored into each array; `None` once a store may
    /// write anything.
    range: std::collections::HashMap<LocalId, Option<(i128, i128)>>,
}

/// The array a statement stores an element into: `a[i] = v` or `a[i] op= v`.
fn stored_array(s: &TStmt) -> Option<LocalId> {
    let TStmt::Assign(p, ..) = s else {
        return None;
    };
    let TExprKind::Index { base, .. } = &strip(p).kind else {
        return None;
    };
    // Whatever the base is written as, the variable it is in.
    let mut found = None;
    named_in(base, &mut |a| found = found.or(Some(a)));
    found
}

/// Every statement of a list, with those inside its statements; the blocks
/// of its expressions are not entered.
pub fn each_stmt(stmts: &[TStmt], out: &mut dyn FnMut(&TStmt)) {
    for s in stmts {
        out(s);
        match s {
            TStmt::If(_, t, e, _) => {
                each_stmt(t, out);
                each_stmt(e, out);
            }
            TStmt::While(_, b, _)
            | TStmt::For { body: b, .. }
            | TStmt::ForEach { body: b, .. }
            | TStmt::Block(b, _) => each_stmt(b, out),
            TStmt::Defer(d, _) => each_stmt(std::slice::from_ref(&**d), out),
            TStmt::Switch { cases, .. } => cases.iter().for_each(|c| each_stmt(&c.body, out)),
            _ => {}
        }
    }
}

/// The local arrays of integers the function only reads and writes by
/// position: declared in it, never lent, taken, passed or assigned whole.
fn local_arrays(sigs: &Sigs, pools: &Pools, f: &TFn) -> Vec<LocalId> {
    let mut out = Vec::new();
    for (id, l) in f.locals.iter().enumerate() {
        let Ty::Array(t, _) = &l.ty else {
            continue;
        };
        if !matches!(**t, Ty::Int(_)) || f.params.contains(&id) || l.by_ref {
            continue;
        }
        out.push(id);
    }
    if out.is_empty() {
        return out;
    }
    let changed = Changes::of(sigs, pools, &f.body);
    // Its declaration is the one change an array may have: the walk that
    // finds its range asks for exactly one.
    out.retain(|a| {
        changed.places.iter().filter(|p| p.root == *a).count() == 1 && !changed.passed.contains(a)
    });
    out
}

/// The range of the elements of each array of `arrays`, tighter than its
/// type: the value it starts with joined with every store the first walk
/// saw. An array with a store the walk did not see, or with no value of
/// its own at its declaration, has none.
fn element_ranges(
    p: &Prover,
    f: &TFn,
    arrays: &[LocalId],
    stores: &Stores,
) -> std::collections::HashMap<LocalId, (i128, i128)> {
    let mut start: std::collections::HashMap<LocalId, Option<(i128, i128)>> = Default::default();
    let mut lets: std::collections::HashMap<LocalId, usize> = Default::default();
    let mut unseen: Vec<LocalId> = Vec::new();
    let mut visit = |s: &TStmt| {
        if let Some(a) = stored_array(s) {
            if !stores.seen.contains(&(s as *const TStmt as usize)) {
                unseen.push(a);
            }
        }
        let TStmt::Let(id, v, _) = s else {
            return;
        };
        if !arrays.contains(id) {
            return;
        }
        *lets.entry(*id).or_default() += 1;
        let first = match &v.kind {
            TExprKind::Zero => Some((0, 0)),
            // Elements not listed are zero.
            TExprKind::InitArray(items) => items.iter().try_fold((0, 0), |(lo, hi), x| {
                let (l, h) = p.interval(x, &[])?;
                Some((lo.min(l), hi.max(h)))
            }),
            _ => None,
        };
        start.insert(*id, first);
    };
    each_stmt(&f.body, &mut visit);
    // The statements of the blocks of expressions (`else` of `try` and `or`).
    each_expr(&f.body, &mut |e| {
        if let TExprKind::OrElseBlock(_, b) | TExprKind::TryElseBlock(_, b) = &e.kind {
            each_stmt(b, &mut visit);
        }
    });
    let mut out = std::collections::HashMap::new();
    for a in arrays {
        if unseen.contains(a) || lets.get(a) != Some(&1) {
            continue;
        }
        let Some(Some((mut lo, mut hi))) = start.get(a).copied() else {
            continue;
        };
        match stores.range.get(a) {
            Some(Some((l, h))) => {
                lo = lo.min(*l);
                hi = hi.max(*h);
            }
            Some(None) => continue,
            None => {}
        }
        let Ty::Array(t, _) = &f.locals[*a].ty else {
            continue;
        };
        if type_range(p.sigs, t).is_some_and(|(l, h)| lo > l || hi < h) {
            out.insert(*a, (lo, hi));
        }
    }
    out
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
    /// `x < xs.len()` for a collection of the library: the field that counts
    /// its elements.
    BelowCount(Subject, Subject),
    /// The handle is of a value that is in the pool.
    Holds(Subject, StructId),
    /// `x + c <= s.len()` for a slice: from a guard, or, for a field,
    /// from a call of a function of the library that says so (`@after`).
    Room(Subject, Subject, i128),
    /// `lo <= s.len() <= hi`, for a slice variable.
    Len(LocalId, i128, i128),
    /// `a.len() == b.len()`, for two slice variables.
    SameLen(LocalId, LocalId),
}

/// What a function of the library says holds when it returns (`@after`), in
/// the one shape a caller uses: `need <= root.path.len()`, for two of its
/// parameters.
struct Promise {
    need: usize,
    root: usize,
    path: Vec<usize>,
    /// The fields of `root` the function may change, when all it does with
    /// the parameter is read and assign fields; `None` when it lends it,
    /// passes it on or assigns it whole, and anything may have changed.
    written: Option<Vec<Vec<usize>>>,
}

type Promises = std::collections::HashMap<usize, Promise>;

/// The promises of the functions that have one a caller can use.
fn promises(sigs: &Sigs, pools: &Pools, fns: &[TFn]) -> Promises {
    let mut out = Promises::new();
    for f in fns {
        let Some(TExprKind::Binary(BinOp::Le, a, b, _)) = f.after.as_ref().map(|c| &c.kind) else {
            continue;
        };
        let (TExprKind::Local(n), TExprKind::Len(s)) = (&strip(a).kind, &strip(b).kind) else {
            continue;
        };
        let Some(slice) = subject_of(s).filter(|s| !s.path.is_empty()) else {
            continue;
        };
        let at = |l: LocalId| f.params.iter().position(|p| *p == l);
        let (Some(need), Some(root)) = (at(*n), at(slice.root)) else {
            continue;
        };
        let changed = Changes::of(sigs, pools, &f.body);
        // The value tested at the return is the one the caller gave.
        if changed.places.iter().any(|p| p.root == *n) {
            continue;
        }
        // Every use of the parameter is the start of a path of fields.
        let (mut uses, mut paths) = (0, 0);
        each_expr(&f.body, &mut |e| match &e.kind {
            TExprKind::Local(l) if *l == slice.root => uses += 1,
            TExprKind::Field(b, _) if matches!(strip(b).kind, TExprKind::Local(l) if l == slice.root) => {
                paths += 1
            }
            _ => {}
        });
        let mine = || changed.places.iter().filter(|p| p.root == slice.root);
        let whole = mine().any(|p| p.path.is_empty());
        let written = (uses == paths && !whole).then(|| mine().map(|p| p.path.clone()).collect());
        out.insert(
            f.id,
            Promise {
                need,
                root,
                path: slice.path,
                written,
            },
        );
    }
    out
}

/// What a list of statements may change.
struct Changes<'a> {
    sigs: &'a Sigs,
    pools: &'a Pools,
    /// The pools that lost or received values.
    moved: Vec<StructId>,
    /// Assigned, lent to a `ref` parameter, taken or declared again.
    places: Vec<Subject>,
    /// Given to a call in any way. A field changes through a `const ref`
    /// only when it is a `@cell`, which never has a fact, but a fact about a
    /// field is dropped anyway.
    passed: Vec<LocalId>,
    /// Whether the variables of a pattern count as changed.
    bound: bool,
    /// Whether something may have been written through a raw pointer.
    wild: bool,
}

impl<'a> Changes<'a> {
    fn none(sigs: &'a Sigs, pools: &'a Pools) -> Changes<'a> {
        Changes {
            sigs,
            pools,
            moved: Vec::new(),
            places: Vec::new(),
            passed: Vec::new(),
            bound: true,
            wild: false,
        }
    }

    fn of(sigs: &'a Sigs, pools: &'a Pools, stmts: &[TStmt]) -> Changes<'a> {
        let mut c = Changes::none(sigs, pools);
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
            // A call that only reads the collection does not change its
            // count, which is never a `@cell`.
            Fact::BelowCount(s, n) => self.hits(s) || self.places.iter().any(|p| p.overlaps(n)),
            Fact::Holds(s, pool) => self.hits(s) || self.moved.contains(pool),
            Fact::Room(s, x, _) => self.hits(s) || self.hits(x),
            Fact::Len(s, ..) => self.hits(&Subject::local(*s)),
            Fact::SameLen(a, b) => self.hits(&Subject::local(*a)) || self.hits(&Subject::local(*b)),
        }
    }

    /// A place written as a whole: its subject, or every variable in it.
    fn place(&mut self, p: &TExpr) {
        match subject_of(p) {
            Some(s) => self.places.push(s),
            None => named_in(p, &mut |id| self.places.push(Subject::local(id))),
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
            // A slice of a field lends that field, and no other.
            let part = match &x.kind {
                TExprKind::SliceOf { base, .. } => subject_of(base).filter(|s| !s.path.is_empty()),
                _ => None,
            };
            match part {
                Some(s) => self.places.push(s),
                None => named_in(x, &mut |id| self.passed.push(id)),
            }
            self.expr(x);
        }
    }

    fn pat(&mut self, p: &TPat) {
        let mut binds = Vec::new();
        p.binds(&mut binds);
        self.places.extend(binds.into_iter().map(Subject::local));
    }

    /// The pools a call adds to or removes from: what the function does, and
    /// a pool lent to one of its own functions.
    fn call(&mut self, e: &TExpr) {
        if self.pools.none() {
            return;
        }
        let set = self.pools.of_call(self.sigs, e);
        self.moved.extend(moved_in(&set));
        if let TExprKind::Call(f, args) = &e.kind {
            for (x, p) in args.iter().zip(&self.sigs.fns[*f].params) {
                if p.mode == ParamMode::Ref {
                    self.moved.extend(pool_of(self.sigs, x));
                }
            }
        }
    }

    fn expr(&mut self, e: &TExpr) {
        use TExprKind as K;
        self.call(e);
        self.wild = self.wild || self.sigs.wild.borrow().of(self.sigs, e);
        match &e.kind {
            K::Borrow(b) | K::ToDyn(b) | K::Take(b) => {
                self.place(b);
                self.expr(b);
            }
            K::Stored(id, b) => {
                self.places.push(Subject::local(*id));
                self.expr(b);
            }
            K::Deref(b) | K::ToFn(b) | K::Keep(b) => self.expr(b),
            K::Call(f, a) => {
                let params = &self.sigs.fns[*f].params;
                for (i, x) in a.iter().enumerate() {
                    // What a function takes by `const ref` it only reads.
                    let read = params.get(i).is_some_and(|p| p.mode == ParamMode::ConstRef);
                    match &x.kind {
                        K::Borrow(b) if read => self.args(std::slice::from_ref(b)),
                        _ => self.args(std::slice::from_ref(x)),
                    }
                }
            }
            K::CallSwap(_, a) | K::Builtin(_, a) => self.args(a),
            K::DynCall(_, _, r, a) | K::BitMethod(_, r, a) | K::CallFn(r, a) => {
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
                if self.bound {
                    self.pat(p);
                }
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
            if let FmtPart::Value(v, _) = p {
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
            TStmt::Break(_) | TStmt::Continue(_) | TStmt::Return(None, _) | TStmt::Hold(..) => {}
        }
    }
}

/// The pools of a set whose values are not the same ones after it.
fn moved_in(set: &Set) -> impl Iterator<Item = StructId> + '_ {
    set.iter()
        .filter(|(_, level)| **level == Level::Changes)
        .map(|(pool, _)| *pool)
}

/// The pool an argument lends, when it is a whole one.
fn pool_of(sigs: &Sigs, e: &TExpr) -> Option<StructId> {
    let e = match &e.kind {
        TExprKind::Borrow(b) => b,
        _ => e,
    };
    match (&e.kind, &e.ty) {
        (TExprKind::Local(_), Ty::Struct(s)) if sigs.structs[s.0].pool => Some(*s),
        _ => None,
    }
}

/// How many turns of a loop run with no overflow check on its sums, once
/// there is room for all of them.
pub const TURNS: i128 = 4096;

/// The turns up to which the check of the room costs more than it saves.
pub const FEW: i128 = 16;

/// A variable that a loop only adds to, and the most that one turn adds.
pub struct Sum {
    pub var: LocalId,
    pub most: i128,
}

/// The sums of the body of a loop (specs/026-performance, R2): integer
/// variables that it changes only by adding a value, at most once per turn
/// at each place, whose type leaves room for `TURNS` turns. None when the
/// body has a loop or is long, as it is written twice.
pub fn sums(sigs: &Sigs, body: &[TStmt]) -> Vec<Sum> {
    let mut adds = Vec::new();
    let mut size = 0;
    if !find_adds(sigs, body, &mut adds, &mut size) || size > LONGEST {
        return Vec::new();
    }
    if sigs.wild.borrow().in_any(sigs, body) {
        return Vec::new();
    }
    let pools = Pools::default();
    let places = Changes::of(sigs, &pools, body).places;
    let mut out: Vec<Sum> = Vec::new();
    for (var, _, ty) in &adds {
        if out.iter().any(|s| s.var == *var) {
            continue;
        }
        let of_var = |id: LocalId| id == *var;
        let most = adds.iter().filter(|a| of_var(a.0)).map(|a| a.1).sum();
        let once = adds.iter().filter(|a| of_var(a.0)).count();
        // Every change is one of the sums.
        let changes = places.iter().filter(|p| of_var(p.root)).count();
        if changes == once && most * TURNS <= ty.max() / 2 {
            out.push(Sum { var: *var, most });
        }
    }
    out
}

/// The count of turns left that a body with sums tests first, as the loop over
/// a chain with `limit` does: `if (!(left > 0)) { break; }`, where the only
/// change of `left` in the body takes one from it. A block of at most `left`
/// turns needs the test once.
pub fn left<'a>(sigs: &Sigs, body: &'a [TStmt]) -> Option<&'a TExpr> {
    let (first, rest) = body.split_first()?;
    if sigs.wild.borrow().in_any(sigs, body) {
        return None;
    }
    let TStmt::If(test, then, els, _) = first else {
        return None;
    };
    let TExprKind::Unary(UnOp::Not, test, _) = &test.kind else {
        return None;
    };
    let TExprKind::Binary(BinOp::Gt, left, zero, _) = &test.kind else {
        return None;
    };
    let leaves = matches!(then[..], [TStmt::Break(_)]) && els.is_empty();
    if !leaves || zero.cval != Some(0) || left.ty != Ty::Int(IntTy::Usize) || has_cell(sigs, left) {
        return None;
    }
    let subject = subject_of(left)?;
    let pools = Pools::default();
    let changes = Changes::of(sigs, &pools, rest).places;
    let once = changes.iter().filter(|p| p.overlaps(&subject)).count() == 1;
    (once && takes_one(rest, &subject)).then_some(left)
}

/// Whether a field on the way to a place is a `@cell`.
fn has_cell(sigs: &Sigs, e: &TExpr) -> bool {
    match &strip(e).kind {
        TExprKind::Field(b, i) => {
            matches!(&b.ty, Ty::Struct(s) if sigs.structs[s.0].fields[*i].cell) || has_cell(sigs, b)
        }
        _ => false,
    }
}

/// Whether some statement of a body is `x = wrap(x - 1);`.
fn takes_one(body: &[TStmt], x: &Subject) -> bool {
    body.iter().any(|s| match s {
        TStmt::If(_, t, e, _) => takes_one(t, x) || takes_one(e, x),
        TStmt::Block(b, _) => takes_one(b, x),
        TStmt::Assign(p, None, v, _) if subject_of(p).as_ref() == Some(x) => {
            matches!(&strip(v).kind, TExprKind::Binary(BinOp::Sub, a, b, _)
                if subject_of(a).as_ref() == Some(x) && b.cval == Some(1))
        }
        _ => false,
    })
}

/// The most statements of a body that `sums` looks at.
const LONGEST: usize = 12;

/// The checked additions of a body with no loop, and how many statements it
/// has. False when there is a loop.
fn find_adds(
    sigs: &Sigs,
    body: &[TStmt],
    adds: &mut Vec<(LocalId, i128, IntTy)>,
    size: &mut usize,
) -> bool {
    body.iter().all(|s| {
        *size += 1;
        match s {
            TStmt::For { .. } | TStmt::ForEach { .. } | TStmt::While(..) => false,
            TStmt::If(_, t, e, _) => {
                find_adds(sigs, t, adds, size) && find_adds(sigs, e, adds, size)
            }
            TStmt::Block(b, _) => find_adds(sigs, b, adds, size),
            TStmt::Switch { cases, .. } => {
                cases.iter().all(|c| find_adds(sigs, &c.body, adds, size))
            }
            TStmt::Assign(p, Some((op, ArithMode::Checked)), v, _) => {
                if let (TExprKind::Local(id), Ty::Int(ty)) = (&p.kind, &p.ty) {
                    let adds_up = *op == BinOp::Add || (*op == BinOp::Sub && ty.signed());
                    let v = strip(v);
                    let range = v.cval.map(|n| (n, n)).or_else(|| type_range(sigs, &v.ty));
                    if let (true, Some((lo, hi))) = (adds_up, range) {
                        adds.push((*id, lo.abs().max(hi.abs()), *ty));
                    }
                }
                true
            }
            _ => true,
        }
    })
}

/// The variable a fact is about.
fn fact_root(f: &Fact) -> LocalId {
    match f {
        Fact::Range(s, ..)
        | Fact::BelowLen(s, _)
        | Fact::BelowCount(s, _)
        | Fact::Holds(s, _)
        | Fact::Room(s, ..) => s.root,
        Fact::Len(s, ..) | Fact::SameLen(s, _) => *s,
    }
}

/// Whether a list of statements never reaches its end.
fn exits(stmts: &[TStmt]) -> bool {
    match stmts.last() {
        Some(TStmt::Return(..) | TStmt::Break(_) | TStmt::Continue(_)) => true,
        Some(TStmt::Expr(e, _)) => e.ends_program(),
        Some(TStmt::Block(b, _)) => exits(b),
        Some(TStmt::If(_, t, e, _)) => exits(t) && exits(e),
        _ => false,
    }
}

struct Prover<'a> {
    sigs: &'a Sigs,
    /// The values each parameter may take, from the contract.
    known: Vec<Option<(i128, i128)>>,
    /// The range of each field, proven or assumed.
    fields: &'a FieldRanges,
    pools: &'a Pools,
    /// What the values that end in the function do to the pools, wherever
    /// that is: nothing is known of who is in a pool they change.
    ended: Set,
    /// A function of the text of a pool, whose places are all in the pool:
    /// they come from its handles, which only `add` makes, and its list.
    of_pool: bool,
    /// Set when the pass looks for candidates or checks the writes of fields.
    audit: Option<&'a RefCell<Audit>>,
    /// The range of the elements of the local arrays that have one.
    elems: std::collections::HashMap<LocalId, (i128, i128)>,
    /// Set in the walk that finds what is stored into the local arrays.
    stores: Option<&'a RefCell<Stores>>,
    /// What the functions of the library say holds when they return.
    promises: &'a Promises,
    /// The variables that a raw pointer may reach, and whether the end of a
    /// value of the function may write through one.
    reached: std::collections::HashSet<LocalId>,
    wild_ends: bool,
    /// The room both branches of the last `if` leave, for what follows it.
    joined: RefCell<Vec<Fact>>,
    /// What held before the loop that is looked at now.
    entry: RefCell<Vec<Fact>>,
    /// The function of this walk.
    f: usize,
    contracts: &'a Contracts,
    /// The types of its slice variables.
    slices: Vec<Option<Ty>>,
}

/// The contract of each function that has one, with its parameters.
type Contracts = std::collections::HashMap<usize, (TExpr, Vec<LocalId>)>;

impl Prover<'_> {
    fn stmts(&self, list: &mut [TStmt], facts: &[Fact]) -> Vec<Fact> {
        let mut facts = facts.to_vec();
        for s in list {
            // The parts of a statement run before it changes anything, except
            // what they change themselves; a fact holds after a statement
            // that never changes its subject.
            let pre = match s {
                TStmt::Let(_, e, _) => self.kept_in(&[&*e], &facts),
                TStmt::Assign(p, _, v, _) => self.kept_in(&[&*p, &*v], &facts),
                // What a branch changes is dropped inside it, where it does.
                TStmt::If(c, ..) => self.kept_in(&[&*c], &facts),
                TStmt::Switch { scrutinee, .. } => self.kept_in(&[&*scrutinee], &facts),
                TStmt::Block(..) => facts.clone(),
                _ => self.kept(std::slice::from_ref(s), &facts),
            };
            // What holds before the first turn of a loop, and its body may
            // change.
            match s {
                TStmt::While(..) => drop(self.entry.replace(facts.clone())),
                TStmt::For { start, end, .. } => {
                    drop(self.entry.replace(self.kept_in(&[&*start, &*end], &facts)));
                }
                TStmt::ForEach { iter, .. } => {
                    drop(self.entry.replace(self.kept_in(&[&*iter], &facts)));
                }
                _ => {}
            }
            self.stmt(s, &pre);
            // A variable or field given a value holds what the value may be.
            let given = match s {
                TStmt::Let(id, v, _) => self.interval(v, &pre).map(|r| (Subject::local(*id), r)),
                TStmt::Assign(p, op, v, _) => self.subject(p).zip(self.assigned(p, *op, v, &pre)),
                _ => None,
            };
            let promised = self.promised(s);
            facts = self.kept(std::slice::from_ref(s), &facts);
            facts.extend(promised);
            facts.extend(self.joined.take());
            if let Some((x, (lo, hi))) = given {
                facts.push(Fact::Range(x, lo, hi));
            }
            if let TStmt::Let(id, v, _) = s {
                // A copy of a good handle is one too.
                let same = self.subject(v);
                let good = facts.iter().find_map(|f| match f {
                    Fact::Holds(h, pool) if Some(h) == same.as_ref() => Some(*pool),
                    _ => None,
                });
                facts.extend(good.map(|pool| Fact::Holds(Subject::local(*id), pool)));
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
        facts
    }

    /// The room a call leaves: `try list.grow(x + c)` of a function that
    /// says `need <= list.data.len()` when it returns gives
    /// `x + c <= list.data.len()`, when the function cannot change `x`.
    fn promised(&self, s: &TStmt) -> Option<Fact> {
        let (TStmt::Expr(e, _) | TStmt::Discard(e, _)) = s else {
            return None;
        };
        // A `try` goes on only when the call returned without an error.
        let mut call = e;
        while let TExprKind::Try(c) | TExprKind::Unwrap(c, _) = &call.kind {
            call = c;
        }
        let TExprKind::Call(f, args) = &call.kind else {
            return None;
        };
        let p = self.promises.get(f)?;
        let root = match &args.get(p.root)?.kind {
            TExprKind::Borrow(b) => b,
            _ => &args[p.root],
        };
        let root = self.subject(root)?;
        let need = strip(args.get(p.need)?);
        let (x, c) = match &need.kind {
            TExprKind::Binary(BinOp::Add, a, b, ArithMode::Checked) => match (a.cval, b.cval) {
                (None, Some(c)) => (self.subject(a)?, c),
                (Some(c), None) => (self.subject(b)?, c),
                _ => return None,
            },
            _ => (self.subject(need)?, 0),
        };
        if c < 0 {
            return None;
        }
        // What the function may have done to `x`: a field of the same value
        // is safe when the function never assigns it, and anything else when
        // no other argument reaches it.
        let inside = x.root == root.root && x.path.starts_with(&root.path);
        let safe = if inside {
            let rest = &x.path[root.path.len()..];
            p.written.as_ref().is_some_and(|w| {
                !w.iter().any(|path| {
                    let n = path.len().min(rest.len());
                    path[..n] == rest[..n]
                })
            })
        } else {
            let others = args.iter().enumerate().filter(|(i, _)| *i != p.need);
            let mut reached = false;
            for (_, a) in others {
                named_in(a, &mut |id| reached |= id == x.root);
            }
            !reached
        };
        let mut slice = root;
        slice.path.extend(&p.path);
        safe.then_some(Fact::Room(slice, x, c))
    }

    /// Whether a fact holds after the changes: a write through a raw pointer
    /// may be to any variable that one may reach.
    fn stays(&self, changes: &Changes, fact: &Fact) -> bool {
        let reached = |id: LocalId| self.reached.contains(&id);
        let other = match fact {
            Fact::Range(..) | Fact::Holds(..) | Fact::Len(..) => false,
            Fact::BelowLen(_, l) | Fact::SameLen(_, l) => reached(*l),
            Fact::BelowCount(_, s) | Fact::Room(_, s, _) => reached(s.root),
        };
        let wild = (changes.wild || self.wild_ends) && (other || reached(fact_root(fact)));
        !wild && !changes.kills(fact)
    }

    /// Facts that still hold inside `body`: the ones about subjects the body
    /// never changes.
    fn kept(&self, body: &[TStmt], facts: &[Fact]) -> Vec<Fact> {
        let changes = Changes::of(self.sigs, self.pools, body);
        facts
            .iter()
            .filter(|f| self.stays(&changes, f))
            .cloned()
            .collect()
    }

    /// Facts that still hold once some expressions ran.
    fn kept_in(&self, exprs: &[&TExpr], facts: &[Fact]) -> Vec<Fact> {
        let mut changes = Changes::none(self.sigs, self.pools);
        exprs.iter().for_each(|e| changes.expr(e));
        facts
            .iter()
            .filter(|f| self.stays(&changes, f))
            .cloned()
            .collect()
    }

    /// The values `p = v` or `p op= v` may store, for an integer place.
    fn assigned(
        &self,
        p: &TExpr,
        op: Option<(BinOp, ArithMode)>,
        v: &TExpr,
        facts: &[Fact],
    ) -> Option<(i128, i128)> {
        let Some((op, mode)) = op else {
            return self.interval(v, facts);
        };
        let full = type_range(self.sigs, &p.ty)?;
        let Some((lo, hi)) = self.compound(p, op, v, facts) else {
            return Some(full);
        };
        if lo >= full.0 && hi <= full.1 {
            return Some((lo, hi));
        }
        // A checked result is in its type, or the program stopped; one that
        // wraps or saturates may be anything in it.
        Some(match mode {
            ArithMode::Checked => (lo.max(full.0), hi.min(full.1)),
            _ => full,
        })
    }

    /// The values of `p op v`, before it is fitted to the type of `p`.
    fn compound(&self, p: &TExpr, op: BinOp, v: &TExpr, facts: &[Fact]) -> Option<(i128, i128)> {
        let ((pl, ph), (vl, vh)) = (self.interval(p, facts)?, self.interval(v, facts)?);
        let ends: Vec<i128> = match op {
            BinOp::Add => vec![pl.saturating_add(vl), ph.saturating_add(vh)],
            BinOp::Sub => vec![pl.saturating_sub(vh), ph.saturating_sub(vl)],
            BinOp::Mul => vec![
                pl.saturating_mul(vl),
                pl.saturating_mul(vh),
                ph.saturating_mul(vl),
                ph.saturating_mul(vh),
            ],
            BinOp::Rem if pl >= 0 && vl > 0 => vec![0, ph.min(vh - 1)],
            _ => return None,
        };
        Some((*ends.iter().min()?, *ends.iter().max()?))
    }

    fn collecting(&self) -> bool {
        self.audit.is_some_and(|a| a.borrow().collecting)
    }

    /// The field a place names, when it may have a range: private, not a
    /// `@cell`, and of a type with no negative value.
    fn field_key(&self, p: &TExpr) -> Option<FieldKey> {
        let TExprKind::Field(b, i) = &strip(p).kind else {
            return None;
        };
        let Ty::Struct(s) = &b.ty else {
            return None;
        };
        let f = &self.sigs.structs[s.0].fields[*i];
        let unsigned = type_range(self.sigs, &f.ty).is_some_and(|(lo, _)| lo >= 0);
        (!f.is_pub && !f.cell && unsigned).then_some((s.0, *i))
    }

    /// Notes that a field may hold `v`: when looking for candidates, its
    /// largest value; when checking, whether `v` is inside its range.
    fn note(&self, key: FieldKey, v: Option<(i128, i128)>) {
        let Some(audit) = self.audit else {
            return;
        };
        let mut audit = audit.borrow_mut();
        if audit.collecting {
            if let Some((_, hi)) = v {
                let seen = audit.seen.entry(key).or_insert(hi);
                *seen = (*seen).max(hi);
            }
        } else if let Some(&(lo, hi)) = self.fields.get(&key) {
            if !v.is_some_and(|(l, h)| l >= lo && h <= hi) {
                audit.failed.push(key);
            }
        }
    }

    /// Notes a write of a field outside an assignment: anything may be
    /// stored through `&` of it.
    fn note_write(&self, key: FieldKey, v: Option<(i128, i128)>) {
        if !self.collecting() {
            self.note(key, v);
        }
    }

    fn stmt(&self, s: &mut TStmt, facts: &[Fact]) {
        let (stored, at) = (stored_array(s), s as *const TStmt as usize);
        match s {
            TStmt::Let(_, e, _) | TStmt::Expr(e, _) | TStmt::Discard(e, _) => self.expr(e, facts),
            TStmt::Return(Some(e), _) => self.expr(e, facts),
            TStmt::Assign(p, op, v, at_span) => {
                self.expr(p, facts);
                self.expr(v, facts);
                if let (Some(stores), Some(a)) = (self.stores, stored) {
                    let new = self.assigned(p, *op, v, facts);
                    let mut stores = stores.borrow_mut();
                    stores.seen.insert(at);
                    let cur = stores.range.entry(a).or_insert(new);
                    *cur = match (*cur, new) {
                        (Some((lo, hi)), Some((l, h))) => Some((lo.min(l), hi.max(h))),
                        _ => None,
                    };
                }
                if let Some(key) = self.field_key(p) {
                    // A candidate: the field compared with `n`, or given `e % n`.
                    let rem = match (&*op, &strip(v).kind) {
                        (None, TExprKind::Binary(BinOp::Rem, _, d, _)) => d.cval,
                        (Some((BinOp::Rem, _)), _) => v.cval,
                        _ => None,
                    };
                    if self.collecting() {
                        if let Some(n) = rem {
                            self.note(key, Some((0, n - 1)));
                        }
                    } else {
                        self.note(key, self.assigned(p, *op, v, facts));
                    }
                }
                if let Some((o, _)) = op {
                    self.divides(*o, p, v, *at_span, facts);
                }
                // `x op= v` whose result always fits needs no overflow check.
                if let Some((
                    o @ (BinOp::Add | BinOp::Sub | BinOp::Mul),
                    mode @ ArithMode::Checked,
                )) = op
                {
                    let fits = type_range(self.sigs, &p.ty)
                        .zip(self.compound(p, *o, v, facts))
                        .is_some_and(|((lo, hi), (l, h))| l >= lo && h <= hi);
                    if fits {
                        *mode = ArithMode::Wrap;
                    }
                }
            }
            TStmt::Defer(d, _) => self.stmt(d, &[]),
            TStmt::Switch {
                scrutinee, cases, ..
            } => {
                self.expr(scrutinee, facts);
                for c in cases {
                    let mut binds = Vec::new();
                    c.pats.iter().for_each(|p| p.binds(&mut binds));
                    let inner: Vec<Fact> = (facts.iter())
                        .filter(|f| !binds.iter().any(|b| fact_root(f) == *b))
                        .cloned()
                        .collect();
                    self.stmts(&mut c.body, &inner);
                }
            }
            TStmt::If(c, t, e, _) => {
                self.expr(c, facts);
                let mut inner = facts.to_vec();
                inner.extend(self.guards(c, facts));
                let then = self.stmts(t, &inner);
                let mut outer = facts.to_vec();
                outer.extend(self.negated(c, facts));
                let other = self.stmts(e, &outer);
                // The room both ways leave is there after the `if`: the
                // weaker of the two, for the same slice and position.
                let mut both = Vec::new();
                if !exits(t) && !exits(e) {
                    for f in &then {
                        let Fact::Room(s, x, c) = f else { continue };
                        let least = other.iter().filter_map(|o| match o {
                            Fact::Room(s2, x2, c2) if s2 == s && x2 == x => Some(*c2),
                            _ => None,
                        });
                        if let Some(c2) = least.max() {
                            both.push(Fact::Room(s.clone(), x.clone(), (*c).min(c2)));
                        }
                    }
                }
                self.joined.replace(both);
            }
            TStmt::While(c, b, _) => {
                // The condition runs again before each turn, so what it says
                // holds at the start of the body, whatever the body changes.
                let mut kept = self.kept(b, facts);
                let climbs = self.climbs(c, b, &self.entry.take());
                kept.extend(climbs.iter().cloned());
                self.expr(c, &kept);
                let mut inner = kept.clone();
                inner.extend(self.guards(c, &kept));
                self.stmts(b, &inner);
                self.joined.replace(climbs);
            }
            TStmt::For {
                var,
                rev: _,
                start,
                end,
                body,
                ..
            } => {
                let entry = self.entry.take();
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
                        (TExprKind::Call(..), None) => {
                            if let Some(n) = self.count_of(end) {
                                inner.push(Fact::Range(x.clone(), lo, i128::MAX));
                                inner.push(Fact::BelowCount(x, n));
                            }
                        }
                        _ => {}
                    }
                }
                let turns = (self.interval(start, facts).zip(self.interval(end, facts)))
                    .map(|((lo, _), (_, hi))| hi.saturating_sub(lo).max(0));
                let mut inner = self.kept(body, &inner);
                let (during, after) = self.adds_up(body, turns, &entry, &inner);
                inner.extend(during);
                self.stmts(body, &inner);
                self.joined.replace(after);
            }
            TStmt::ForEach { iter, body, .. } => {
                let entry = self.entry.take();
                self.expr(iter, facts);
                let turns = matches!(iter.ty, Ty::Array(..) | Ty::Slice(..))
                    .then(|| self.len_range(iter, facts).1);
                let mut inner = self.kept(body, facts);
                let (during, after) = self.adds_up(body, turns, &entry, &inner);
                inner.extend(during);
                self.stmts(body, &inner);
                self.joined.replace(after);
            }
            TStmt::Block(b, _) => {
                self.stmts(b, facts);
            }
            TStmt::Break(_) | TStmt::Continue(_) | TStmt::Return(None, _) | TStmt::Hold(..) => {}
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
        let mut changes = Changes::none(self.sigs, self.pools);
        // A variable of a pattern gets its value before the condition can
        // say anything about it.
        changes.bound = false;
        changes.expr(c);
        facts
            .into_iter()
            .filter(|f| self.stays(&changes, f))
            .collect()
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
            } else if holds {
                out.extend(self.good_handle(c));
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
        self.lengths(a, op, b, facts, out);
        self.lengths(b, flip(op), a, facts, out);
        let (x, op, other) = match (self.subject(a), self.subject(b)) {
            (Some(x), _) if self.is_int(a) && self.is_limit(b) => (x, op, b),
            (_, Some(x)) if self.is_int(b) && a.cval.is_some() => (x, flip(op), a),
            _ => return,
        };
        if let (Some(n), true) = (other.cval, self.collecting()) {
            if let Some(key) = self.field_key(a_or_b(a, b, &x)) {
                self.note(key, Some((0, n)));
            }
        }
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
        } else if let (Some(n), BinOp::Lt) = (self.count_of(other), op) {
            out.push(Fact::BelowCount(x, n));
        } else if let Some(s) = self.len_field(other) {
            match op {
                BinOp::Lt => out.push(Fact::Room(s, x, 1)),
                BinOp::Le => out.push(Fact::Room(s, x, 0)),
                _ => {}
            }
        }
    }

    /// What `a op b` says of the length of a slice: `s.len() <= 8`,
    /// `a.len() == b.len()`, and `i + 8 <= s.len()`.
    fn lengths(&self, a: &TExpr, op: BinOp, b: &TExpr, facts: &[Fact], out: &mut Vec<Fact>) {
        if let (Some(s), Some(n)) = (self.len_of(a), b.cval) {
            let r = match op {
                BinOp::Lt => (0, n - 1),
                BinOp::Le => (0, n),
                BinOp::Gt => (n + 1, i128::MAX),
                BinOp::Ge => (n, i128::MAX),
                BinOp::Eq => (n, n),
                BinOp::Ne if n == 0 => (1, i128::MAX),
                _ => return,
            };
            out.push(Fact::Len(s, r.0, r.1));
            return;
        }
        if let (Some(s), Some(t)) = (self.len_of(a), self.len_of(b)) {
            if op == BinOp::Eq {
                out.push(Fact::SameLen(s, t));
            }
            return;
        }
        let TExprKind::Len(s) = &strip(b).kind else {
            return;
        };
        let (Some(s), Some((x, c))) = (self.subject(s), self.plus(a, facts)) else {
            return;
        };
        match op {
            BinOp::Lt => out.push(Fact::Room(s, x, c + 1)),
            BinOp::Le => out.push(Fact::Room(s, x, c)),
            _ => {}
        }
    }

    /// `x + c` as its two parts, when the sum is the real one: it is
    /// checked, or it always fits.
    fn plus(&self, e: &TExpr, facts: &[Fact]) -> Option<(Subject, i128)> {
        let e = strip(e);
        if let Some(x) = self.subject(e) {
            return self.is_int(e).then_some((x, 0));
        }
        let TExprKind::Binary(BinOp::Add, a, b, mode) = &e.kind else {
            return None;
        };
        if *mode != ArithMode::Checked && !self.fits(e, facts) {
            return None;
        }
        let (x, c) = match (a.cval, b.cval) {
            (None, Some(c)) => (self.subject(a)?, c),
            (Some(c), None) => (self.subject(b)?, c),
            _ => return None,
        };
        (c >= 0).then_some((x, c))
    }

    /// Whether two slice variables are the same, or known to have the same
    /// length.
    fn alike(&self, a: LocalId, b: LocalId, facts: &[Fact]) -> bool {
        let mut seen = vec![a];
        let mut at = 0;
        while let Some(&x) = seen.get(at) {
            if x == b {
                return true;
            }
            at += 1;
            for f in facts {
                let Fact::SameLen(s, t) = f else { continue };
                for (s, t) in [(s, t), (t, s)] {
                    if *s == x && !seen.contains(t) {
                        seen.push(*t);
                    }
                }
            }
        }
        false
    }

    /// The most `c` known with `x + c <= s.len()`.
    fn room(&self, s: &TExpr, x: &Subject, facts: &[Fact]) -> Option<i128> {
        let s = self.subject(s)?;
        let same = |o: &Subject| {
            *o == s || (o.path.is_empty() && s.path.is_empty() && self.alike(o.root, s.root, facts))
        };
        let of = |f: &Fact| match f {
            Fact::Room(o, y, c) if y == x && same(o) => Some(*c),
            Fact::BelowLen(y, o) if y == x && same(&Subject::local(*o)) => Some(1),
            _ => None,
        };
        facts.iter().filter_map(of).max()
    }

    /// The most elements a slice may have: no value is larger than half of
    /// the addresses.
    fn longest(&self, slice: &Ty) -> i128 {
        let none = match slice.elem() {
            Some(Ty::Struct(s)) => self.sigs.structs[s.0].fields.is_empty(),
            Some(Ty::Param(..)) | None => true,
            _ => false,
        };
        let max = IntTy::Usize.max();
        if none {
            max
        } else {
            max / 2
        }
    }

    /// The elements an array or a slice may have.
    fn len_range(&self, e: &TExpr, facts: &[Fact]) -> (i128, i128) {
        if let Ty::Array(_, n) = &e.ty {
            return (i128::from(*n), i128::from(*n));
        }
        let most = self.longest(&e.ty);
        match &e.kind {
            TExprKind::Str(t) => (t.len() as i128, t.len() as i128),
            TExprKind::SliceOf {
                base, range: None, ..
            } => self.len_range(base, facts),
            TExprKind::SliceOf {
                range: Some((l, h)),
                ..
            } => {
                let exact = self.plus(l, facts).zip(self.plus(h, facts));
                if let Some(((x, c), (y, d))) = exact.filter(|((x, _), (y, _))| x == y) {
                    let _ = (x, y);
                    return (d - c, d - c);
                }
                let ends = self.interval(l, facts).zip(self.interval(h, facts));
                ends.map_or((0, most), |((ll, lh), (hl, hh))| {
                    let n = (hl.saturating_sub(lh), hh.saturating_sub(ll));
                    (n.0.clamp(0, most), n.1.clamp(0, most))
                })
            }
            TExprKind::Local(s) => {
                let of = |f: &Fact| match f {
                    Fact::Len(o, lo, hi) if self.alike(*o, *s, facts) => Some((*lo, *hi)),
                    _ => None,
                };
                let all = facts.iter().filter_map(of);
                all.fold((0, most), |(l, h), (lo, hi)| (l.max(lo), h.min(hi)))
            }
            _ => (0, most),
        }
    }

    /// Whether `base[l..h]` is always inside the base.
    fn cut_fits(&self, base: &TExpr, l: &TExpr, h: &TExpr, facts: &[Fact]) -> bool {
        let (Some((_, lh)), Some((hl, hh))) = (self.interval(l, facts), self.interval(h, facts))
        else {
            return false;
        };
        let whole = |e: &TExpr| {
            let len = match &strip(e).kind {
                TExprKind::Len(s) => self.subject(s).zip(self.subject(base)),
                _ => None,
            };
            len.is_some_and(|(s, b)| s == b)
        };
        let below = |e: &TExpr| {
            let room = |(x, c): (Subject, i128)| self.room(base, &x, facts).is_some_and(|r| r >= c);
            self.plus(e, facts).is_some_and(room)
        };
        let first = |a: Option<(Subject, i128)>, b: Option<(Subject, i128)>| {
            a.zip(b).is_some_and(|((x, c), (y, d))| x == y && c <= d)
        };
        let ordered =
            lh <= hl || (whole(h) && below(l)) || first(self.plus(l, facts), self.plus(h, facts));
        ordered && (hh <= self.len_range(base, facts).0 || whole(h) || below(h))
    }

    /// Whether a condition is always true where these facts hold.
    fn always(&self, c: &TExpr, facts: &[Fact]) -> bool {
        let (op, a, b) = match &c.kind {
            TExprKind::Binary(BinOp::And, a, b, _) => {
                return self.always(a, facts) && self.always(b, facts)
            }
            TExprKind::Binary(BinOp::Or, a, b, _) => {
                return self.always(a, facts) || self.always(b, facts)
            }
            TExprKind::Binary(op, a, b, _) if op.is_comparison() => (*op, &**a, &**b),
            TExprKind::Unary(UnOp::Not, x, _) => match &x.kind {
                TExprKind::Binary(op, a, b, _) if op.is_comparison() => (negate(*op), &**a, &**b),
                _ => return false,
            },
            _ => return false,
        };
        if let Some(((al, ah), (bl, bh))) = self.interval(a, facts).zip(self.interval(b, facts)) {
            let yes = match op {
                BinOp::Lt => ah < bl,
                BinOp::Le => ah <= bl,
                BinOp::Gt => al > bh,
                BinOp::Ge => al >= bh,
                BinOp::Eq => al == ah && bl == bh && al == bl,
                _ => ah < bl || al > bh,
            };
            if yes {
                return true;
            }
        }
        if let (Some(s), Some(t), BinOp::Eq | BinOp::Le | BinOp::Ge) =
            (self.len_of(a), self.len_of(b), op)
        {
            return self.alike(s, t, facts);
        }
        // `x + c <= s.len()`, written from either side.
        let roomy = |x: &TExpr, s: &TExpr, more: i128| {
            let TExprKind::Len(s) = &strip(s).kind else {
                return false;
            };
            let room =
                |(x, c): (Subject, i128)| self.room(s, &x, facts).is_some_and(|r| r >= c + more);
            self.plus(x, facts).is_some_and(room)
        };
        match op {
            BinOp::Lt => roomy(a, b, 1),
            BinOp::Le => roomy(a, b, 0),
            BinOp::Gt => roomy(b, a, 1),
            BinOp::Ge => roomy(b, a, 0),
            _ => false,
        }
    }

    /// Whether a call always meets the contract of the function: the
    /// contract with the arguments in the place of the parameters.
    fn meets(&self, f: usize, args: &[TExpr], facts: &[Fact]) -> bool {
        let Some((contract, params)) = self.contracts.get(&f) else {
            return false;
        };
        // The arguments are computed one after the other: what one of them
        // changes may be what another one read before.
        let mut changes = Changes::none(self.sigs, self.pools);
        for (a, p) in args.iter().zip(&self.sigs.fns[f].params) {
            match &a.kind {
                // What a function takes by `const ref` it only reads.
                TExprKind::Borrow(b) if p.mode == ParamMode::ConstRef => changes.expr(b),
                _ => changes.expr(a),
            }
        }
        if !changes.places.is_empty() || changes.wild || args.len() < params.len() {
            return false;
        }
        let mut c = contract.clone();
        put_args(&mut c, params, args) && self.always(&c, facts)
    }

    /// Notes whether a check that is kept beside the tree is needed.
    fn met(&self, what: Met, at: crate::span::Span, holds: bool) {
        if self.audit.is_none() && self.stores.is_none() {
            let mut all = self.sigs.met.borrow_mut();
            let all = all.entry((self.f, what, at)).or_insert(true);
            *all = *all && holds;
        }
    }

    /// The variables that a `while` only moves forward, by no more than its
    /// condition says there is room for, as in
    /// `while (i + 8 <= s.len()) { ...; i += 8; }`: before each test and
    /// after the loop they are at most the length.
    fn climbs(&self, c: &TExpr, body: &[TStmt], facts: &[Fact]) -> Vec<Fact> {
        let mut rooms = Vec::new();
        self.when(c, true, &[], &mut rooms);
        let mut changes = Changes::of(self.sigs, self.pools, body);
        let one = changes.places.clone();
        changes.expr(c);
        let mut out = Vec::new();
        for fact in rooms {
            let (s, x, room) = match &fact {
                Fact::Room(s, x, c) => (s.clone(), x.clone(), *c),
                Fact::BelowLen(x, s) => (Subject::local(*s), x.clone(), 1),
                _ => continue,
            };
            let wild = (changes.wild || self.wild_ends)
                && (self.reached.contains(&x.root) || self.reached.contains(&s.root));
            if !x.path.is_empty() || changes.hits(&s) || wild {
                continue;
            }
            let moved = one.iter().filter(|p| p.overlaps(&x)).count();
            let all = changes.places.iter().filter(|p| p.overlaps(&x)).count();
            let step = body.iter().find_map(|b| match b {
                TStmt::Assign(p, Some((BinOp::Add, _)), v, _)
                    if subject_of(p).as_ref() == Some(&x) =>
                {
                    v.cval.map(|k| (p, k))
                }
                _ => None,
            });
            let Some((place, step)) = step else { continue };
            if moved != 1 || all != 1 || step < 0 || step > room {
                continue;
            }
            let Some((lo, hi)) = self.range_of(&x, place, facts) else {
                continue;
            };
            let most = IntTy::Usize.max() / 2;
            out.push(Fact::Range(x.clone(), lo, hi.max(most)));
            if hi <= 0 && lo >= 0 {
                out.push(Fact::Room(s, x, 0));
            }
        }
        out
    }

    /// The variables that the body of a loop only adds to, when the loop has
    /// at most `turns` of them: what they are in the body and after it.
    fn adds_up(
        &self,
        body: &[TStmt],
        turns: Option<i128>,
        facts: &[Fact],
        inner: &[Fact],
    ) -> (Vec<Fact>, Vec<Fact>) {
        let (mut during, mut after) = (Vec::new(), Vec::new());
        let Some(turns) = turns.filter(|n| *n < IntTy::Usize.max() / 2) else {
            return (during, after);
        };
        let mut adds: Vec<(&TExpr, BinOp, &TExpr)> = Vec::new();
        straight(body, &mut |s| {
            if let TStmt::Assign(p, Some((op @ (BinOp::Add | BinOp::Sub), _)), v, _) = s {
                adds.push((p, *op, v));
            }
        });
        if adds.is_empty() {
            return (during, after);
        }
        let changes = Changes::of(self.sigs, self.pools, body);
        let mut done: Vec<LocalId> = Vec::new();
        for (p, ..) in &adds {
            let TExprKind::Local(id) = p.kind else {
                continue;
            };
            let x = Subject::local(id);
            let wild = (changes.wild || self.wild_ends) && self.reached.contains(&id);
            if done.contains(&id) || wild || !self.is_int(p) {
                continue;
            }
            done.push(id);
            let own: Vec<_> = (adds.iter())
                .filter(|a| matches!(a.0.kind, TExprKind::Local(o) if o == id))
                .collect();
            if changes.places.iter().filter(|c| c.overlaps(&x)).count() != own.len() {
                continue;
            }
            let turn = own.iter().try_fold((0i128, 0i128), |(lo, hi), (_, op, v)| {
                let (l, h) = self.interval(v, inner)?;
                let (l, h) = if *op == BinOp::Add { (l, h) } else { (-h, -l) };
                Some((lo + l.min(0), hi + h.max(0)))
            });
            let (Some((down, up)), Some((lo, hi)), Some(full)) = (
                turn,
                self.range_of(&x, p, facts),
                type_range(self.sigs, &p.ty),
            ) else {
                continue;
            };
            let reach = |n: i128| {
                let (down, up) = (down.checked_mul(n)?, up.checked_mul(n)?);
                Some((lo.checked_add(down)?, hi.checked_add(up)?))
            };
            // Without the overflow, so the checks of the sums can go.
            let Some(end) = reach(turns).filter(|e| e.0 >= full.0 && e.1 <= full.1) else {
                continue;
            };
            let before = reach((turns - 1).max(0)).unwrap_or(end);
            during.push(Fact::Range(x.clone(), before.0, before.1));
            after.push(Fact::Range(x, end.0, end.1));
        }
        (during, after)
    }

    /// The handle that a true condition says is good: `Tasks.has(id)`, and
    /// the next one of `Tasks.ids()`.
    fn good_handle(&self, c: &TExpr) -> Option<Fact> {
        let (call, bind) = match &c.kind {
            TExprKind::Is(x, TPat::Some(p)) => match **p {
                TPat::Bind(id) => (&**x, Some(id)),
                _ => return None,
            },
            _ => (c, None),
        };
        let TExprKind::Call(f, args) = &call.kind else {
            return None;
        };
        let info = &self.sigs.fns[*f];
        if !self.sigs.of_pool(*f) {
            return None;
        }
        let (subject, pool) = match (bind, info.name.as_str(), args.as_slice()) {
            (Some(id), "next", _) => {
                let Ty::Opt(handle) = &call.ty else {
                    return None;
                };
                (Subject::local(id), self.sigs.pool_of_handle(handle)?)
            }
            (None, "has", [pool, id]) => (self.subject(id)?, pool_of(self.sigs, pool)?),
            _ => return None,
        };
        let steady = self.ended.get(&pool) != Some(&Level::Changes);
        steady.then_some(Fact::Holds(subject, pool))
    }

    /// Whether `x < e` says something: a constant or a length.
    fn is_limit(&self, e: &TExpr) -> bool {
        e.cval.is_some()
            || self.len_of(e).is_some()
            || self.count_of(e).is_some()
            || self.len_field(e).is_some()
    }

    /// The slice whose length `e` reads, when it is a field: `list.data` in
    /// `list.data.len()`.
    fn len_field(&self, e: &TExpr) -> Option<Subject> {
        match &strip(e).kind {
            TExprKind::Len(s) => self.subject(s).filter(|s| !s.path.is_empty()),
            _ => None,
        }
    }

    /// The field whose value `xs.len()` gives, for a collection of the
    /// library that is indexed.
    fn count_of(&self, e: &TExpr) -> Option<Subject> {
        let TExprKind::Call(f, args) = &strip(e).kind else {
            return None;
        };
        let ([xs], info) = (args.as_slice(), &self.sigs.fns[*f]) else {
            return None;
        };
        let xs = match &xs.kind {
            TExprKind::Borrow(x) => strip(x),
            _ => strip(xs),
        };
        let Ty::Struct(s) = &xs.ty else { return None };
        let owner = &self.sigs.structs[s.0];
        let (_, count) = owner.sequence.filter(|_| !owner.walk_only)?;
        if info.module != owner.module || info.name != "len" {
            return None;
        }
        let mut subject = self.subject(xs)?;
        subject.path.push(count);
        Some(subject)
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
        if let Some((l, h)) = self.field_key(e).and_then(|k| self.fields.get(&k)) {
            lo = lo.max(*l);
            hi = hi.min(*h);
        }
        for f in facts {
            if let Fact::Range(s, l, h) = f {
                if s == x {
                    lo = lo.max(*l);
                    hi = hi.min(*h);
                }
            }
            // A position has room in a slice, whose length has a limit.
            let most = match f {
                Fact::BelowLen(y, s) if y == x => Some(self.most_of(*s, facts) - 1),
                Fact::Room(s, y, c) if y == x && s.path.is_empty() => {
                    Some(self.most_of(s.root, facts) - c)
                }
                Fact::Room(_, y, c) if y == x => Some(IntTy::Usize.max() - c),
                _ => None,
            };
            hi = most.map_or(hi, |m| hi.min(m));
        }
        Some((lo, hi))
    }

    /// The most elements a slice variable may have.
    fn most_of(&self, s: LocalId, facts: &[Fact]) -> i128 {
        let of = |f: &Fact| match f {
            Fact::Len(o, _, hi) if self.alike(*o, s, facts) => Some(*hi),
            _ => None,
        };
        let known = facts.iter().filter_map(of).min().unwrap_or(i128::MAX);
        let ty = self.slices.get(s).and_then(Option::as_ref);
        known.min(ty.map_or(IntTy::Usize.max(), |t| self.longest(t)))
    }

    fn expr(&self, e: &mut TExpr, facts: &[Fact]) {
        use TExprKind as K;
        self.beside(e, facts);
        match &mut e.kind {
            K::Index {
                base,
                idx,
                len,
                proven,
            } => {
                self.expr(base, facts);
                self.expr(idx, facts);
                // `check` marks the positions it built already checked.
                *proven = *proven || self.of_pool || self.in_range(base, idx, *len, facts);
            }
            K::Builtin(b, a) => {
                a.iter_mut().for_each(|x| self.expr(x, facts));
                if let (Builtin::PoolPlace, [_, id]) = (&*b, a.as_slice()) {
                    let good = |s: Subject| {
                        let of = |f: &Fact| matches!(f, Fact::Holds(h, _) if *h == s);
                        facts.iter().any(of)
                    };
                    if self.subject(id).is_some_and(good) {
                        *b = Builtin::PoolHeld;
                    }
                }
            }
            K::Call(_, a) | K::CallSwap(_, a) | K::InitArray(a) | K::EnumValue(_, _, a) => {
                a.iter_mut().for_each(|x| self.expr(x, facts))
            }
            K::BitMethod(_, r, a) | K::DynCall(_, _, r, a) | K::CallFn(r, a) => {
                self.expr(r, facts);
                a.iter_mut().for_each(|x| self.expr(x, facts));
            }
            K::FormatInto(t, p, f) => {
                self.expr(t, facts);
                self.expr(p, facts);
                self.expr(f, facts);
            }
            K::Borrow(b) | K::ToDyn(b) => {
                // Anything may be stored through `&` of a field.
                if let Some(key) = self.field_key(b) {
                    self.note_write(key, None);
                }
                self.expr(b, facts);
            }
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
            | K::Panic(b)
            | K::Take(b)
            | K::Deref(b)
            | K::ToFn(b)
            | K::Keep(b)
            | K::Stored(_, b)
            | K::Is(b, _) => self.expr(b, facts),
            K::ParseNum(a, Some(b))
            | K::ParseRange(_, a, b)
            | K::Binary(_, a, b, _)
            | K::OrElse(a, b)
            | K::TryElse(a, b) => {
                self.expr(a, facts);
                self.expr(b, facts);
            }
            K::Within(a, b, inclusive) => {
                self.expr(a, facts);
                self.expr(b, facts);
                let below = |x: Subject, n: Subject| facts.contains(&Fact::BelowCount(x, n));
                if !*inclusive
                    && a.ty == Ty::Int(IntTy::Usize)
                    && self
                        .subject(a)
                        .zip(self.subject(b))
                        .is_some_and(|(x, n)| below(x, n))
                {
                    let i = (**a).clone();
                    *e = i;
                }
            }
            K::OrElseBlock(a, body) | K::TryElseBlock(a, body) => {
                self.expr(a, facts);
                let inner = self.kept(body, facts);
                self.stmts(body, &inner);
            }
            K::SliceOf { base, range, .. } => {
                self.expr(base, facts);
                if let Some((l, h)) = range {
                    self.expr(l, facts);
                    self.expr(h, facts);
                }
            }
            K::InitStruct(s, f) => {
                f.iter_mut().for_each(|(_, x)| self.expr(x, facts));
                // A field left out is zero, inside every range.
                for (i, x) in f.iter() {
                    if self.fields.contains_key(&(s.0, *i)) {
                        self.note_write((s.0, *i), self.interval(x, facts));
                    }
                }
            }
            K::Print { parts, .. } => self.parts(parts, facts),
            K::Assert { cond, msg, .. } => {
                self.expr(cond, facts);
                self.parts(msg, facts);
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

    fn parts(&self, parts: &mut [FmtPart], facts: &[Fact]) {
        for p in parts {
            if let FmtPart::Value(v, _) = p {
                self.expr(v, facts);
            }
        }
    }

    /// The checks that the tree has no place for: the contract of a call, the
    /// ends of a slice, a divisor, the count of a shift and a conversion.
    fn beside(&self, e: &mut TExpr, facts: &[Fact]) {
        let at = e.span;
        match &mut e.kind {
            TExprKind::Call(f, args) if self.contracts.contains_key(f) => {
                self.met(Met::Contract, at, self.meets(*f, args, facts));
            }
            TExprKind::SliceOf {
                base,
                range: Some((l, h)),
                ..
            } => self.met(Met::Cut, at, self.cut_fits(base, l, h, facts)),
            TExprKind::Binary(op, a, b, _) => self.divides(*op, a, b, at, facts),
            TExprKind::Convert(kind @ ConvKind::Checked, x) => {
                let fits = type_range(self.sigs, &x.ty)
                    .and(self.interval(x, facts))
                    .zip(type_range(self.sigs, &e.ty))
                    .is_some_and(|((l, h), (lo, hi))| l >= lo && h <= hi);
                match e.ty {
                    Ty::Int(_) if fits => *kind = ConvKind::Wrap,
                    _ => self.met(Met::Range, at, fits),
                }
            }
            _ => {}
        }
    }

    /// Notes whether `a / b` and `a % b` never divide by zero nor leave the
    /// type, and `a << b` and `a >> b` move by less than the bits there are.
    fn divides(&self, op: BinOp, a: &TExpr, b: &TExpr, at: crate::span::Span, facts: &[Fact]) {
        let Ty::Int(it) = a.ty else { return };
        let ends = || self.interval(a, facts).zip(self.interval(b, facts));
        match op {
            BinOp::Div | BinOp::Rem => {
                let good = ends().is_some_and(|((al, _), (bl, bh))| {
                    bl > 0 || bh < -1 || (bh < 0 && al > it.min())
                });
                self.met(Met::Divisor, at, good);
            }
            BinOp::Shl | BinOp::Shr => {
                let good = ends().is_some_and(|(_, (l, h))| l >= 0 && h < i128::from(it.bits()));
                self.met(Met::Count, at, good);
            }
            _ => {}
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
            TExprKind::Len(s) => Some(self.len_range(s, facts)),
            // A checked conversion is in its type, or the program stopped.
            TExprKind::Convert(ConvKind::Checked, x) if type_range(self.sigs, &x.ty).is_some() => {
                self.interval(x, facts)
            }
            TExprKind::Convert(ConvKind::Wrap, x) if type_range(self.sigs, &x.ty).is_some() => {
                let fits = |r: &(i128, i128)| r.0 >= full.0 && r.1 <= full.1;
                self.interval(x, facts).filter(fits)
            }
            TExprKind::Binary(BinOp::Div, a, b, _) => {
                let ((al, ah), (bl, bh)) = (self.interval(a, facts)?, self.interval(b, facts)?);
                (al >= 0 && bl > 0).then(|| (al / bh, ah / bl))
            }
            TExprKind::Binary(BinOp::Shr, a, b, _) => {
                let ((al, ah), n) = (self.interval(a, facts)?, b.cval?);
                (al >= 0 && (0..64).contains(&n)).then(|| (al >> n, ah >> n))
            }
            TExprKind::Local(_) | TExprKind::Field(..) => {
                let x = self.subject(e)?;
                self.range_of(&x, e, facts)
            }
            // An element of a local array is inside what was stored there.
            TExprKind::Index { base, .. } => match base.kind {
                TExprKind::Local(a) => self.elems.get(&a).copied(),
                _ => None,
            },
            // A checked result is in its type, or the program stopped. Inside
            // `checked(...)` it goes on with the low bits, as in `wrap`.
            TExprKind::Binary(op @ (BinOp::Add | BinOp::Sub | BinOp::Mul), a, b, m)
                if matches!(m, ArithMode::Checked | ArithMode::Sat) || self.fits(e, facts) =>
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
                // Below the type, `sat` gives the least value, and above it
                // the largest.
                let inside = |v: i128| match m {
                    ArithMode::Sat => v.clamp(full.0, full.1),
                    _ => v,
                };
                Some((inside(lo), inside(hi)))
            }
            // `a & b` of two values that are not negative is no more than
            // either.
            TExprKind::Binary(BinOp::BitAnd, a, b, _) => {
                let ((al, ah), (bl, bh)) = (self.interval(a, facts)?, self.interval(b, facts)?);
                (al >= 0 && bl >= 0).then(|| (0, ah.min(bh)))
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
        // A position with room after it, also in another slice with the same
        // length.
        if let (None, true, Some((x, c))) = (len, not_negative, self.plus(idx, facts)) {
            if self.room(base, &x, facts).is_some_and(|r| r > c) {
                return true;
            }
        }
        // A slice with a length that is known to be enough.
        if let (None, Some((lo, hi))) = (len, span) {
            if lo >= 0 && hi < self.len_range(base, facts).0 {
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
            return a_ok && self.len_of(d).is_some_and(|d| self.alike(d, b, facts));
        }
        false
    }
}

/// Puts the arguments of a call in the place of the parameters of a contract.
/// False when it has a form that is not worth looking at.
fn put_args(e: &mut TExpr, params: &[LocalId], args: &[TExpr]) -> bool {
    use TExprKind as K;
    if e.cval.is_some() {
        return true;
    }
    match &mut e.kind {
        K::Local(id) => {
            let Some(at) = params.iter().position(|p| p == id) else {
                return false;
            };
            *e = match &args[at].kind {
                K::Borrow(place) => (**place).clone(),
                _ => args[at].clone(),
            };
            true
        }
        K::Field(a, _) | K::Len(a) | K::Widen(a) | K::Unary(_, a, _) | K::Convert(_, a) => {
            put_args(a, params, args)
        }
        K::Binary(_, a, b, _) => put_args(a, params, args) && put_args(b, params, args),
        K::SliceOf {
            base, range: None, ..
        } => put_args(base, params, args),
        _ => false,
    }
}

/// The statements that run at most once in each turn of a body: not the ones
/// of a loop inside it.
fn straight<'t>(body: &'t [TStmt], out: &mut dyn FnMut(&'t TStmt)) {
    for s in body {
        out(s);
        match s {
            TStmt::If(_, t, e, _) => {
                straight(t, out);
                straight(e, out);
            }
            TStmt::Block(b, _) => straight(b, out),
            TStmt::Switch { cases, .. } => cases.iter().for_each(|c| straight(&c.body, out)),
            _ => {}
        }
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
        TExprKind::Widen(x) | TExprKind::Stored(_, x) => strip(x),
        _ => e,
    }
}
