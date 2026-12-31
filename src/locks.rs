//! The locks each function takes, and in what order (Chapter 26). A function
//! takes the locks of the ones it calls, and the program has a pair for each
//! lock taken while another is held. Two tasks may wait for each other for
//! ever only when the pairs make a turn, which is `E0511`.
//!
//! A lock has the name of where it is: a variable of a module, a variable of
//! a function, or a field of a type, one for all the values of the type. The
//! lock that a function receives has the name of the one its caller gave.
//! A lock that comes from a call, or from a slice that a struct keeps, may be
//! any lock of the program: it is taken only when no other is held.
//! Also found here: which functions may wait, for the promise of `@pure` and
//! for `grizzly doc`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::changes::{Found, Runs};
use crate::diag::{Diagnostic, Diags};
use crate::sigs::Sigs;
use crate::span::{SourceMap, Span};
use crate::tast::*;
use crate::types::Ty;

/// The name of a lock in a function.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Name {
    /// The variable or the field declared there, and how the program calls
    /// it. `true` for a field, which many values have.
    At((u32, u32, u32), String, bool),
    /// The parameter of the function: a lock of whoever calls it.
    Param(usize),
    /// A lock that only running the program tells, and how it is written.
    Any(String),
}

fn key(s: Span) -> (u32, u32, u32) {
    (s.file.0, s.lo, s.hi)
}

impl Name {
    fn shown(&self) -> &str {
        match self {
            Name::At(_, n, _) | Name::Any(n) => n,
            Name::Param(_) => "a lock it receives",
        }
    }

    fn field(&self) -> bool {
        matches!(self, Name::At(_, _, true))
    }
}

/// Where a lock is taken: the place, and the function written around it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Taken {
    at: Span,
    by: usize,
}

/// What a function does, with the ones it calls.
#[derive(Debug, Clone, Default, PartialEq)]
struct Does {
    takes: BTreeMap<Name, Taken>,
    /// The second lock is taken while the first is held.
    pairs: BTreeMap<(Name, Name), Taken>,
    /// The first call of a function that nobody knows, which may take any
    /// lock.
    unseen: Option<Span>,
    waits: bool,
}

/// The locks behind the variables of a function that are references.
type Behind = HashMap<(u32, u32, u32), Name>;

/// The parts of a function that matter here.
enum Op {
    /// A call, with the names of the locks among its arguments.
    Call(usize, Vec<Option<Name>>, Span),
    /// The function given to `lock`, which runs while the locks are held.
    /// `true` for a `Critical`, which waits for nobody.
    Lock(Vec<(Name, Span)>, Option<usize>, Span, bool),
    Unseen(Span),
    /// A closure written here: what it does happens where it is called, and
    /// the pairs inside it have the names of this function.
    Made(usize),
    Waits,
}

/// What every function of the program does to locks.
#[derive(Default)]
pub struct Locks {
    fns: HashMap<usize, Does>,
    /// The function that each closure is written in.
    homes: HashMap<usize, usize>,
    /// The program has a `Mutex`.
    used: bool,
    /// The names of the ones that are a `Critical`.
    critical: BTreeSet<(u32, u32, u32)>,
}

/// Whether a function is one of `std.sync` that runs another with what a
/// `Mutex` protects.
pub fn is_lock(sigs: &Sigs, f: usize) -> bool {
    let f = &sigs.fns[f];
    matches!(f.name.as_str(), "lock" | "lock_both") && sigs.modules[f.module].key == "std.sync"
}

/// Whether the function that locks is the one of a `Critical`, which turns
/// the interrupts off (Chapter 30).
pub fn is_critical(sigs: &Sigs, f: usize) -> bool {
    let owner = sigs.fns[f].owner.as_ref();
    owner
        .and_then(|t| sigs.shared_type(t))
        .is_some_and(|t| t.0 == "Critical")
}

impl Locks {
    pub fn find(sigs: &Sigs, fns: &[TFn]) -> Locks {
        let mut out = Locks::default();
        if !sigs.modules.iter().any(|m| m.key == "std.mem") {
            return out;
        }
        let closures = sigs.structs.iter().filter_map(|s| s.closure.as_ref());
        out.homes = closures.filter_map(|c| Some((c.f, c.home?))).collect();
        out.used = sigs.fns.all().any(|(f, _)| is_lock(sigs, f));
        let ops: Vec<(&TFn, Vec<Op>, Behind)> = fns
            .iter()
            .filter(|f| !is_lock(sigs, f.id))
            .map(|f| {
                let (ops, behind) = ops(sigs, f, out.used);
                (f, ops, behind)
            })
            .collect();
        for op in ops.iter().flat_map(|(_, ops, _)| ops) {
            if let Op::Lock(held, _, _, true) = op {
                out.critical
                    .extend(held.iter().filter_map(|(n, _)| match n {
                        Name::At(at, ..) => Some(*at),
                        _ => None,
                    }));
            }
        }
        loop {
            let mut grew = false;
            for (f, ops, behind) in &ops {
                let mut does = out.fns.get(&f.id).cloned().unwrap_or_default();
                ops.iter()
                    .for_each(|op| out.add(sigs, (f, behind), op, &mut does));
                if out.fns.get(&f.id) != Some(&does) {
                    out.fns.insert(f.id, does);
                    grew = true;
                }
            }
            if !grew {
                return out;
            }
        }
    }

    fn add(&self, sigs: &Sigs, (f, behind): (&TFn, &Behind), op: &Op, does: &mut Does) {
        let none = Does::default();
        let of = |g: &usize| self.fns.get(g).unwrap_or(&none);
        // The name in this function of a lock of one it calls: a closure has
        // the names of the function it is written in.
        let mine = |n: &Name| match n {
            Name::At(at, ..) if behind.contains_key(at) => behind[at].clone(),
            Name::At(at, ..) => {
                let own = f.params.iter().position(|p| {
                    let l = &f.locals[*p];
                    l.by_ref && key(l.span) == *at
                });
                match own.filter(|k| !sigs.fns[f.id].params[*k].captured) {
                    Some(k) => Name::Param(k),
                    None => n.clone(),
                }
            }
            Name::Param(_) | Name::Any(_) => n.clone(),
        };
        let given = |n: &Name, args: &[Option<Name>]| match n {
            Name::Param(k) => match args.get(*k) {
                Some(Some(n)) => n.clone(),
                _ => Name::Any("a lock it receives".into()),
            },
            _ => mine(n),
        };
        let mut by = f.id;
        while let Some(h) = self.homes.get(&by).filter(|h| **h != by) {
            by = *h;
        }
        match op {
            Op::Waits => does.waits = true,
            Op::Unseen(at) => {
                does.unseen.get_or_insert(*at);
            }
            Op::Call(g, args, at) => {
                let inner = of(g);
                does.waits |= inner.waits;
                if inner.unseen.is_some() {
                    does.unseen.get_or_insert(*at);
                }
                for n in inner.takes.keys().map(|n| given(n, args)) {
                    does.takes.entry(n).or_insert(Taken { at: *at, by });
                }
                does.more_pairs(inner, &|n| given(n, args));
            }
            Op::Made(g) => does.more_pairs(of(g), &|n| given(n, &[])),
            Op::Lock(held, work, at, critical) => {
                does.waits |= !critical;
                for (n, at) in held {
                    let taken = Taken { at: *at, by };
                    does.takes.entry(n.clone()).or_insert(taken);
                }
                let Some(inner) = work.map(|g| of(&g)) else {
                    does.unseen.get_or_insert(*at);
                    return;
                };
                if let Some(at) = inner.unseen {
                    does.unseen.get_or_insert(at);
                }
                for (n, taken) in &inner.takes {
                    let n = given(n, &[]);
                    for (first, _) in held {
                        let pair = (first.clone(), n.clone());
                        does.pairs.entry(pair).or_insert(*taken);
                    }
                    does.takes.entry(n).or_insert(*taken);
                }
                does.more_pairs(inner, &|n| given(n, &[]));
            }
        }
    }

    /// `E0511`: the locks of the program that two tasks may take in opposite
    /// orders, one that a task may take twice, and a call that nobody knows
    /// while a lock is held.
    pub fn wrong(&self, sigs: &Sigs, fns: &[TFn], sources: &SourceMap) -> Diags {
        let mut diags = Diags::default();
        if !self.used {
            return diags;
        }
        self.unseen(sigs, fns, &mut diags);
        let pairs = self.fns.values().flat_map(|d| &d.pairs);
        // Who takes a `Critical` waits for nobody, so the order says nothing:
        // only the same one twice is wrong.
        let critical = |n: &Name| matches!(n, Name::At(at, ..) if self.critical.contains(at));
        let known = |n: &Name| !matches!(n, Name::Any(_));
        let mut all: Vec<Pair> = pairs
            .map(|((a, b), t)| (a, b, *t))
            .filter(|(a, b, _)| a == b || !known(a) || !known(b) || !critical(a) && !critical(b))
            .filter(|(a, b, _)| ![a, b].iter().any(|n| matches!(n, Name::Param(_))))
            .collect();
        // One after the other as they are in the program: the error is at the
        // later one, and says where the first is.
        all.sort_by_key(|(a, b, t)| (key(t.at), (*a).clone(), (*b).clone()));
        all.dedup_by(|x, y| (x.0, x.1, key(x.2.at)) == (y.0, y.1, key(y.2.at)));
        let mut order: Vec<Pair> = Vec::new();
        let mut told: HashSet<(u32, u32, u32)> = HashSet::new();
        for (a, b, t) in all {
            if told.contains(&key(t.at)) {
                continue;
            }
            if [a, b].iter().any(|n| matches!(n, Name::Any(_))) {
                told.insert(key(t.at));
                diags.push(any(a, b, t.at));
                continue;
            }
            if a == b {
                told.insert(key(t.at));
                diags.push(twice(a, t.at, critical(a)));
                continue;
            }
            match path(&order, b, a) {
                Some(back) => {
                    told.insert(key(t.at));
                    diags.push(opposite(sigs, sources, (a, b, t), &back));
                }
                None => order.push((a, b, t)),
            }
        }
        diags
    }

    /// A function that nobody knows, called while a lock is held.
    fn unseen(&self, sigs: &Sigs, fns: &[TFn], diags: &mut Diags) {
        let mut told = BTreeMap::new();
        for f in fns.iter().filter(|f| !is_lock(sigs, f.id)) {
            for op in ops(sigs, f, true).0 {
                let Op::Lock(held, work, at, _) = op else {
                    continue;
                };
                let at = match work {
                    Some(g) => self.fns.get(&g).and_then(|d| d.unseen),
                    None => Some(at),
                };
                if let Some(at) = at {
                    told.entry(key(at)).or_insert((at, held[0].0.clone()));
                }
            }
        }
        for (at, held) in told.into_values() {
            let held = held.shown();
            diags.push(
                Diagnostic::new(
                    "E0511",
                    at,
                    format!("this call may take any lock while `{held}` is held"),
                )
                .label("it runs a function that the compiler cannot see")
                .note("that function may wait for a task that waits for this one")
                .help("call it before the lock or after it, or declare the function as `@pure`"),
            );
        }
    }

    /// No function of the program takes a lock or waits.
    pub fn none(&self) -> bool {
        !self.fns.values().any(|d| d.waits || !d.takes.is_empty())
    }

    /// What a function does that `@pure` promises not to do.
    pub fn impure(&self, f: usize) -> Option<String> {
        let does = self.fns.get(&f)?;
        match does.takes.keys().next() {
            Some(n @ (Name::At(..) | Name::Any(_))) => {
                Some(format!("takes the lock `{}`", n.shown()))
            }
            Some(_) => Some("takes a lock".into()),
            None => does.waits.then(|| "may wait".into()),
        }
    }

    /// The lines of a function for `grizzly doc` and the editor: the locks
    /// it takes, and whether it may wait.
    pub fn lines(&self, sigs: &Sigs, f: usize) -> Vec<String> {
        let mut out = Vec::new();
        let Some(does) = self.fns.get(&f) else {
            return out;
        };
        // A lock of its own is nobody's business.
        let shared: BTreeSet<&str> = does
            .takes
            .keys()
            .filter_map(|n| match n {
                Name::At(at, shown, field) => {
                    let global = sigs.consts.iter().any(|c| key(c.span) == *at);
                    (*field || global).then_some(shown.as_str())
                }
                Name::Param(k) => Some(sigs.fns[f].params[*k].name.as_str()),
                Name::Any(shown) => Some(shown.as_str()),
            })
            .collect();
        if !shared.is_empty() {
            let names: Vec<&str> = shared.into_iter().collect();
            out.push(format!("locks {}", names.join(", ")));
        }
        if does.waits {
            out.push("may wait".into());
        }
        out
    }
}

impl Does {
    fn more_pairs(&mut self, inner: &Does, name: &dyn Fn(&Name) -> Name) {
        for ((a, b), t) in &inner.pairs {
            self.pairs.entry((name(a), name(b))).or_insert(*t);
        }
    }
}

/// The lock that is held, the one that is taken, and where.
type Pair<'a> = (&'a Name, &'a Name, Taken);

/// The pairs that lead from one lock to another, one after the other.
fn path<'a>(order: &[Pair<'a>], from: &Name, to: &Name) -> Option<Vec<Pair<'a>>> {
    let mut seen: HashSet<&Name> = HashSet::new();
    let starts = order.iter().filter(|p| p.0 == from);
    let mut ways: Vec<Vec<Pair>> = starts.map(|p| vec![*p]).collect();
    let mut k = 0;
    // The shortest one comes first.
    while k < ways.len() {
        let last = ways[k].last()?.1;
        if last == to {
            return Some(ways.swap_remove(k));
        }
        if seen.insert(last) {
            let next: Vec<_> = order.iter().filter(|p| p.0 == last).copied().collect();
            for p in next {
                let mut way = ways[k].clone();
                way.push(p);
                ways.push(way);
            }
        }
        k += 1;
    }
    None
}

fn twice(lock: &Name, at: Span, critical: bool) -> Diagnostic {
    let n = lock.shown();
    let d = Diagnostic::new("E0511", at, format!("`{n}` is locked while `{n}` is held"));
    match lock.field() {
        true if critical => d
            .label("the value of another one, or the same one")
            .note("two functions could change the same value at once")
            .help("lock one after the other"),
        true => d
            .label("the lock of another value, or the same one")
            .note(format!(
                "every value has its own `{n}`, and nothing says in which order two of them are taken"
            ))
            .help("take the two at once with `sync.lock_both`"),
        false if critical => d
            .label("two functions would change the same value at once")
            .help("use the value that the closure around this one receives"),
        false => d
            .label("the task would wait for itself")
            .help("use the value that the closure around this one receives"),
    }
}

fn any(held: &Name, taken: &Name, at: Span) -> Diagnostic {
    let (a, b) = (held.shown(), taken.shown());
    let n = match taken {
        Name::Any(_) => b,
        _ => a,
    };
    Diagnostic::new("E0511", at, format!("`{b}` is locked while `{a}` is held"))
        .label(format!("the compiler cannot tell which lock `{n}` is"))
        .note("it may be the one that is held, or one that is taken in the opposite order elsewhere")
        .help("lock one after the other, or name the lock here and not through a function or a struct")
}

fn opposite(sigs: &Sigs, sources: &SourceMap, (held, taken, t): Pair, back: &[Pair]) -> Diagnostic {
    let (a, b) = (held.shown(), taken.shown());
    let mut d = Diagnostic::new(
        "E0511",
        t.at,
        format!("`{b}` is locked while `{a}` is held, and elsewhere the order is the opposite"),
    )
    .label(format!("`{a}` is held here"));
    for (first, then, t) in back {
        let name = &sigs.fns[t.by].name;
        let line = sources.line_col(t.at.file, t.at.lo).0;
        let (first, then) = (first.shown(), then.shown());
        d = d.note(format!(
            "`{name}` locks `{first}` first and then `{then}`, on line {line}"
        ));
    }
    d.note("two tasks running these functions can wait for each other forever")
        .help(match back.len() {
            1 => "lock the two in the same order everywhere",
            _ => "lock them in the same order everywhere",
        })
}

/// The variables of a function that are references, and what each one is of.
/// `None` for one that changes.
type Refs<'a> = HashMap<LocalId, Option<&'a TExpr>>;

fn references<'a>(stmts: &'a [TStmt], out: &mut Refs<'a>) {
    for s in stmts {
        match s {
            TStmt::Let(id, e, _) if matches!(e.ty, Ty::Ref(..) | Ty::Slice(..)) => {
                out.entry(*id).or_insert(Some(e));
            }
            TStmt::Assign(to, ..) if matches!(to.ty, Ty::Slice(..)) => {
                if let TExprKind::Local(id) = to.kind {
                    out.insert(id, None);
                }
            }
            TStmt::ForEach {
                var, iter, body, ..
            } => {
                out.insert(*var, Some(iter));
                references(body, out);
            }
            TStmt::If(_, a, b, _) => {
                references(a, out);
                references(b, out);
            }
            TStmt::While(_, b, _) | TStmt::For { body: b, .. } | TStmt::Block(b, _) => {
                references(b, out);
            }
            TStmt::Switch { cases, .. } => cases.iter().for_each(|c| references(&c.body, out)),
            _ => {}
        }
    }
}

/// The name of the lock a place is, or of the locks that are in it.
fn name_of(sigs: &Sigs, f: &TFn, refs: &Refs, e: &TExpr, depth: usize) -> Name {
    let again = |e: &TExpr| name_of(sigs, f, refs, e, depth);
    let any = |n: &str| Name::Any(n.into());
    match &e.kind {
        // One of many slices.
        TExprKind::Index { base: b, .. }
            if matches!(b.ty, Ty::Slice(..)) && matches!(b.kind, TExprKind::Index { .. }) =>
        {
            any("this lock")
        }
        TExprKind::Borrow(b)
        | TExprKind::Deref(b)
        | TExprKind::Index { base: b, .. }
        | TExprKind::SliceOf { base: b, .. } => again(b),
        TExprKind::Field(b, k) => {
            let Ty::Struct(s) = &b.ty else {
                return any("this lock");
            };
            let info = &sigs.structs[s.0];
            let field = &info.fields[*k];
            // What a closure captured has the name of the variable.
            if info.closure.is_some() {
                return Name::At(key(field.span), field.name.clone(), false);
            }
            let name = format!("{}.{}", sigs.type_name(&b.ty), field.name);
            // A collection has the values its slice shows, and any other
            // struct shows the ones of somebody else.
            let own = sigs.modules[info.module].key.starts_with("std.");
            match matches!(field.ty, Ty::Slice(..) | Ty::Ref(..)) && !own {
                true => Name::Any(name),
                false => Name::At(key(field.span), name, true),
            }
        }
        TExprKind::Local(id) => {
            let l = &f.locals[*id];
            match refs.get(id) {
                Some(Some(e)) if depth < 8 => return name_of(sigs, f, refs, e, depth + 1),
                Some(_) => return any(&l.name),
                None => {}
            }
            let through = l.by_ref || matches!(l.ty, Ty::Slice(..) | Ty::Ref(..));
            match f.params.iter().position(|p| p == id) {
                Some(k) if through && !sigs.fns[f.id].params[k].captured => Name::Param(k),
                // The value of a case.
                None if through && !l.pool => any(&l.name),
                _ => Name::At(key(l.span), l.name.clone(), false),
            }
        }
        TExprKind::Call(g, _) => any(&format!("{}()", sigs.fns[*g].name)),
        _ => any("this lock"),
    }
}

fn ops(sigs: &Sigs, f: &TFn, locks: bool) -> (Vec<Op>, Behind) {
    let mut out = Vec::new();
    let mut refs = HashMap::new();
    if locks {
        references(&f.body, &mut refs);
    }
    let name = |e: &TExpr| name_of(sigs, f, &refs, e, 0);
    // A template is checked before what it calls is known; each instance
    // that the program has is checked after.
    let known = !sigs.abstract_inst(f.id);
    let mut called: HashSet<usize> = HashSet::new();
    each_expr(&f.body, &mut |e| {
        match &e.kind {
            TExprKind::Call(g, args) if is_lock(sigs, *g) => {
                called.insert(*g);
                let Some((work, held)) = args.split_last() else {
                    return;
                };
                let work = match &work.ty {
                    Ty::Struct(s) => sigs.structs[s.0].closure.as_ref().map(|c| c.f),
                    _ => None,
                };
                let held: Vec<(Name, Span)> = held
                    .iter()
                    .map(|a| {
                        let at = match &a.kind {
                            TExprKind::Borrow(b) => b.span,
                            _ => a.span,
                        };
                        (name(a), at)
                    })
                    .collect();
                if work.is_some() || known {
                    out.push(Op::Lock(held, work, e.span, is_critical(sigs, *g)));
                }
                return;
            }
            TExprKind::InitStruct(s, _) => {
                if let Some(c) = &sigs.structs[s.0].closure {
                    out.push(Op::Made(c.f));
                }
            }
            TExprKind::Builtin(Builtin::Task(t), args) => {
                let waits = match t {
                    TaskFn::Join | TaskFn::Failed | TaskFn::Sleep | TaskFn::Take => true,
                    TaskFn::Send | TaskFn::Receive => {
                        !matches!(args[2].kind, TExprKind::Bool(false))
                    }
                    TaskFn::Select => args
                        .last()
                        .is_some_and(|d| matches!(d.kind, TExprKind::Bool(false))),
                    _ => false,
                };
                if waits {
                    out.push(Op::Waits);
                }
                // What a task runs, it runs beside this function.
                if *t == TaskFn::Start {
                    called.extend(crate::check::work_of(sigs, &args[1].ty));
                } else if *t == TaskFn::Interrupt {
                    called.extend(crate::check::handler_of(sigs, &args[1].ty));
                }
            }
            _ => {}
        }
        match crate::changes::runs(sigs, e) {
            Runs::Fn(g) => {
                called.insert(g);
                let (skip, args) = match &e.kind {
                    TExprKind::Call(_, a) | TExprKind::CallSwap(_, a) => (0, a),
                    TExprKind::CallFn(_, a) => {
                        let params = &sigs.fns[g].params;
                        (params.iter().filter(|p| p.captured).count(), a)
                    }
                    _ => return,
                };
                let names = args.iter().map(|a| locks.then(|| name(a)));
                let names = std::iter::repeat_n(None, skip).chain(names).collect();
                out.push(Op::Call(g, names, e.span));
            }
            Runs::Unknown if known => out.push(Op::Unseen(e.span)),
            Runs::Promised(pools) if known && !pools.is_empty() => out.push(Op::Unseen(e.span)),
            _ => {}
        }
    });
    // What the end of a value runs, and what the language calls for a `==`,
    // a hash or a text.
    let mut found = Found::default();
    found.function(sigs, f);
    let mut rest: Vec<usize> = found
        .calls
        .union(&found.started)
        .filter(|g| !called.contains(g))
        .copied()
        .collect();
    rest.sort_unstable();
    let at = sigs.fns[f.id].span;
    out.extend(rest.into_iter().map(|g| Op::Call(g, Vec::new(), at)));
    // A closure that captures a reference names the variable.
    let mut behind = Behind::new();
    for (id, l) in f.locals.iter().enumerate() {
        let known = refs.contains_key(&id) || matches!(l.ty, Ty::Slice(..) | Ty::Ref(..));
        if locks && known && (refs.contains_key(&id) || !f.params.contains(&id)) {
            let kind = TExprKind::Local(id);
            let e = TExpr {
                kind,
                ty: l.ty.clone(),
                span: l.span,
                cval: None,
            };
            behind.insert(key(l.span), name_of(sigs, f, &refs, &e, 0));
        }
    }
    (out, behind)
}
