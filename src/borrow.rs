//! Phase 3b: the rules of single ownership and of references (Chapter 6),
//! checked on the typed tree of each function. Nothing here changes the
//! program: the rules only accept or refuse it.
//!
//! - A resource that was moved out of a variable cannot be used (`E0503`).
//! - A reference does not outlive its origin (`E0504`).
//! - While a reference will still be used, its origin is not changed, and
//!   while a reference that changes it will still be used, it is not read
//!   (`E0501`); within one call, a value lent for writing is not lent again.
//! - A field of a struct does not refer to the same struct (`E0509`).
//!
//! Each function becomes a graph of simple steps. A backward pass finds,
//! after each step, the variables whose value will still be read and where.
//! A forward pass follows the origins of the references each variable holds
//! and the variables that may have been moved, until nothing changes; a
//! last pass reports the errors.

mod crossing;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::ast::ParamMode;
use crate::changes::{Changes, Level, Set, Unseen};
use crate::diag::{Diagnostic, Diags};
use crate::locks::{is_lock, Locks};
use crate::sigs::Sigs;
use crate::span::{SourceMap, Span};
use crate::tast::*;
use crate::types::{StructId, Ty, View};

/// Checks the functions of the program. The body of a template is checked on
/// its own, and a concrete instance is not checked again, unless what it
/// gives comes from a function the template does not know: the item of an
/// `Iterator<T>` may refer to the iterator, and only the instance, where `T`
/// is a slice, shows it (ADR-0040).
pub fn check_program(sigs: &Sigs, fns: &[TFn], sources: &SourceMap) -> Diags {
    let changes = Changes::find(sigs, fns);
    let with = with_pools(sigs, fns, &changes);
    let fns = with.as_deref().unwrap_or(fns);
    let locked = given_to_locks(sigs);
    let given = Given {
        fns: fns
            .iter()
            .filter(|f| sigs.concrete_inst(f.id) && sigs.takes_from_unknown(f.id))
            .map(|f| (f.id, f))
            .collect(),
        pooled: fns
            .iter()
            .filter(|f| !changes.of(f.id).is_empty() && sigs.holds_refs(&sigs.fns[f.id].ret))
            .map(|f| (f.id, f))
            .collect(),
        locked: fns
            .iter()
            .filter(|f| locked.contains(&f.id) && sigs.holds_refs(&sigs.fns[f.id].ret))
            .map(|f| (f.id, f))
            .collect(),
        changes,
        origins: RefCell::default(),
    };
    let locks = Locks::find(sigs, fns);
    let mut diags = crate::changes::broken(sigs, fns, &given.changes, &locks);
    diags.extend(locks.wrong(sigs, fns, sources));
    diags.extend(crate::depth::wrong(sigs, fns, sources));
    diags.extend(crate::waits::wrong(sigs, fns, sources));
    for f in fns {
        let again = given.fns.contains_key(&f.id);
        if sigs.concrete_inst(f.id) && !again {
            continue;
        }
        sigs.enter(f.id);
        let (mut found, origins) = check_fn(sigs, f, sources, &given);
        if again {
            // A reference that outlives a variable of a function of the
            // library is told where it is called.
            let info = &sigs.fns[f.id];
            let std = crate::modules::is_std(&sigs.modules[info.module].key);
            if std && (origins.gone || origins.kept) {
                continue;
            }
            for d in &mut found.list {
                let name = info.inst.map(|i| sigs.instance_name(i));
                d.notes
                    .push(format!("in the instance `{}`", name.unwrap_or_default()));
            }
        }
        diags.extend(found);
    }
    for &f in given.locked.keys().collect::<BTreeSet<_>>() {
        if given.origins(sigs, f, sources).is_none_or(|o| o.own) {
            diags.push(leaves_the_lock(sigs.fns[f].span));
        }
    }
    diags
}

/// The functions that receive what a `Mutex` protects.
fn given_to_locks(sigs: &Sigs) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    for (_, f) in sigs.fns.all().filter(|(id, _)| is_lock(sigs, *id)) {
        if let Some(Ty::Struct(s)) = f.params.last().map(|p| &p.ty) {
            out.extend(sigs.structs[s.0].closure.as_ref().map(|c| c.f));
        }
    }
    out
}

/// `E0504`: the value of a `Mutex` is reached only while it is locked.
fn leaves_the_lock(at: Span) -> Diagnostic {
    Diagnostic::new(
        "E0504",
        at,
        "what `lock` gives refers to the value it protects",
    )
    .label("the reference would outlive the lock")
    .note("another task may change the value as soon as `lock` ends")
    .help("give a copy of what is needed, or finish the work inside the closure")
}

/// The functions with a variable for each pool of the program they or the
/// functions they call use, when the program has pools: what refers to a pool
/// and what changes it meet there.
fn with_pools(sigs: &Sigs, fns: &[TFn], changes: &Changes) -> Option<Vec<TFn>> {
    if changes.none() {
        return None;
    }
    let mut out = fns.to_vec();
    for f in &mut out {
        for s in changes.of(f.id).into_keys() {
            if !f.locals.iter().any(|l| l.pool && l.ty == Ty::Struct(s)) {
                f.locals.push(Local {
                    name: sigs.structs[s.0].name.clone(),
                    ty: Ty::Struct(s),
                    mutable: true,
                    c_name: String::new(),
                    by_ref: true,
                    read_only: false,
                    span: sigs.structs[s.0].span,
                    pool: true,
                    global: false,
                    part: None,
                });
            }
        }
    }
    Some(out)
}

/// The concrete instances whose bodies are checked, and what the result of
/// each one refers to: the parameters it comes from, as a `from` would say.
struct Given<'a> {
    fns: HashMap<usize, &'a TFn>,
    /// The functions that use pools and give references, which may refer
    /// into them.
    pooled: HashMap<usize, &'a TFn>,
    /// The functions given to a lock whose result holds references.
    locked: HashMap<usize, &'a TFn>,
    /// What each function does to the pools.
    changes: Changes,
    origins: RefCell<HashMap<usize, Option<Origins>>>,
}

#[derive(Debug, Clone, Default)]
struct Origins {
    from: BTreeSet<(usize, Vec<usize>)>,
    /// The result refers to a parameter that came by reference, and not only
    /// to what the parameter refers to.
    own: bool,
    /// The result refers to a variable of the function itself.
    gone: bool,
    /// So does what the function stores in a parameter.
    kept: bool,
    /// The pools the result may refer into.
    pools: BTreeSet<StructId>,
}

impl Given<'_> {
    /// None for a function that is not one of these, or that calls itself:
    /// its result may come from anything it received.
    fn origins(&self, sigs: &Sigs, f: usize, sources: &SourceMap) -> Option<Origins> {
        let all = [&self.fns, &self.pooled, &self.locked];
        let body = all.iter().find_map(|m| m.get(&f))?;
        if let Some(known) = self.origins.borrow().get(&f) {
            return known.clone();
        }
        self.origins.borrow_mut().insert(f, None);
        let (_, found) = check_fn(sigs, body, sources, self);
        self.origins.borrow_mut().insert(f, Some(found.clone()));
        Some(found)
    }
}

/// A place in memory: a variable and a path of fields. An element of an
/// array stands for the whole array.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    root: LocalId,
    path: Vec<usize>,
}

impl Place {
    fn overlaps(&self, other: &Place) -> bool {
        self.root == other.root
            && (self.path.starts_with(&other.path) || other.path.starts_with(&self.path))
    }
}

/// Where a reference points.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Loan {
    place: Place,
    /// The reference can change the place.
    write: bool,
    /// Data that belongs to the caller of the function, reached through a
    /// slice parameter: it ends after the function and this function does
    /// not change it by other means.
    external: bool,
    /// The elements of a slice that a variable of the function holds, and
    /// not the variable: only a use of the elements through the variable
    /// conflicts with it (`elements`). It is `external` too.
    part: bool,
    /// Where the variable that holds it took it, for the notes.
    since: (u32, u32),
}

/// A loan held by a part of a value: `path` is the field of the value that
/// holds it (empty for the whole value).
type Held = BTreeSet<(Vec<usize>, Loan)>;

#[derive(Debug, Clone, Default, PartialEq)]
struct State {
    loans: BTreeMap<LocalId, Held>,
    /// Variables that may have been moved out: where, and into what.
    moved: BTreeMap<LocalId, (u32, u32, String)>,
    /// The places that may hold a value of a type with `Linear`, which has
    /// to be given to a function of the type (Chapter 24).
    owed: BTreeSet<(LocalId, Vec<usize>)>,
}

impl State {
    fn merge(&mut self, other: &State) -> bool {
        let before = self.clone();
        for (k, v) in &other.loans {
            self.loans.entry(*k).or_default().extend(v.iter().cloned());
        }
        for (k, v) in &other.moved {
            self.moved.entry(*k).or_insert_with(|| v.clone());
        }
        self.owed.extend(other.owed.iter().cloned());
        *self != before
    }
}

#[derive(Debug)]
enum Step<'a> {
    Nop,
    Entry,
    Eval(Vec<&'a TExpr>),
    Let(LocalId, &'a TExpr, Span),
    Assign(&'a TExpr, bool, &'a TExpr, Span),
    Return(Option<&'a TExpr>),
    /// The loop variable of `for (x in a)` takes an element of `a`.
    Bind(LocalId, &'a TExpr, Span),
    /// The loop variable of a numeric `for`.
    Define(LocalId),
    /// The value of a `switch`, and the names of the patterns of its cases,
    /// which take parts of it.
    Switch(Vec<LocalId>, &'a TExpr, Span),
    /// The end of a block, where what reads something at its end runs its
    /// `drop`, or drops the elements in the block of an allocator (R11). The
    /// second list is every variable of the block, in the order they end.
    Drop(Vec<(LocalId, Span)>, Vec<LocalId>),
    /// The variables of a block end with it: a reference into one of them
    /// that another variable still uses is `E0504` (BUG-008). The span is
    /// the last statement of the block.
    End(Vec<LocalId>, Span),
    /// The variables that receive values of `Linear` types in a `case`.
    Own(Vec<LocalId>),
    /// The function ends here: by a `return`, by a `try` whose value is an
    /// error, or at its end.
    Left(Leaving, Span),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Leaving {
    Return,
    Try,
    End,
}

/// A block being built.
struct Scope<'a> {
    /// Its variables, and the span of its last statement.
    locals: Vec<LocalId>,
    end: Span,
    stmts: &'a [TStmt],
    /// How many of its statements have run at the one being built.
    at: usize,
}

struct Graph<'a> {
    steps: Vec<Step<'a>>,
    succ: Vec<Vec<usize>>,
    /// For a step with a `try`, what runs when its value is an error: what
    /// leaves the function, or the block of the `else`.
    fails: Vec<Vec<usize>>,
    exit: usize,
    loops: Vec<(usize, usize)>,
    /// The variables whose end reads them: `Step::Drop`.
    dropped: BTreeSet<LocalId>,
    /// The variables that hold values of a `Linear` type.
    linear: BTreeSet<LocalId>,
    /// The blocks being built, outermost first.
    scopes: Vec<Scope<'a>>,
    /// How many blocks were open when each loop started.
    loop_scopes: Vec<usize>,
}

impl<'a> Graph<'a> {
    fn add(&mut self, s: Step<'a>, succ: Vec<usize>) -> usize {
        self.steps.push(s);
        self.succ.push(succ);
        self.fails.push(Vec::new());
        self.steps.len() - 1
    }

    fn list(&mut self, stmts: &'a [TStmt], cont: usize) -> usize {
        self.scoped(stmts, cont, Vec::new())
    }

    /// A block whose variables are its `let`s and `extra` (a loop variable,
    /// the names of a `case`): they end with it.
    fn scoped(&mut self, stmts: &'a [TStmt], cont: usize, extra: Vec<LocalId>) -> usize {
        let end = stmts.last().and_then(stmt_span).unwrap_or_default();
        let mut locals = extra;
        for s in stmts {
            match s {
                TStmt::Let(id, _, _) => locals.push(*id),
                TStmt::Hold(ids, _) => locals.extend(ids),
                // The names a condition's patterns give values to are
                // declared in the block that holds the `if` or `while`.
                TStmt::If(c, ..) | TStmt::While(c, ..) => condition_binds(c, &mut locals),
                _ => {}
            }
        }
        let after = if locals.is_empty() {
            cont
        } else {
            self.add(Step::End(locals.clone(), end), vec![cont])
        };
        self.scopes.push(Scope {
            locals,
            end,
            stmts,
            at: stmts.len(),
        });
        let first = self.block_body(stmts, after);
        self.scopes.pop();
        first
    }

    /// The statements of a block, its deferred statements and the drops at
    /// its end, before `cont`.
    fn block_body(&mut self, stmts: &'a [TStmt], cont: usize) -> usize {
        let mut cur = self.block_end(stmts, stmts, cont);
        for (k, s) in stmts.iter().enumerate().rev() {
            if let Some(scope) = self.scopes.last_mut() {
                scope.at = k;
            }
            cur = self.stmt(s, cur);
        }
        cur
    }

    /// What a block runs when it ends after the statements `ran`: its
    /// deferred statements, the first one registered last, and its drops.
    fn block_end(&mut self, ran: &'a [TStmt], stmts: &'a [TStmt], cont: usize) -> usize {
        let mut cur = cont;
        for s in ran {
            if let TStmt::Defer(inner, _) = s {
                cur = self.stmt(inner, cur);
            }
        }
        let end = stmts.last().and_then(stmt_span).unwrap_or_default();
        let all: Vec<LocalId> = ran
            .iter()
            .filter_map(|s| match s {
                TStmt::Let(id, _, _) => Some(std::slice::from_ref(id)),
                TStmt::Hold(ids, _) => Some(&ids[..]),
                _ => None,
            })
            .flatten()
            .rev()
            .copied()
            .collect();
        let ends = all.iter().filter(|id| self.dropped.contains(id));
        let ends: Vec<(LocalId, Span)> = ends.map(|id| (*id, end)).collect();
        if !ends.is_empty() {
            cur = self.add(Step::Drop(ends, all), vec![cur]);
        }
        cur
    }

    /// The end of the blocks from the `depth`th one in, on the way to
    /// `target`: a `return`, a `break` and a `try` run what they leave.
    fn leave(&mut self, depth: usize, target: usize) -> usize {
        let mut cur = target;
        for k in depth..self.scopes.len() {
            let (stmts, at) = (self.scopes[k].stmts, self.scopes[k].at);
            cur = self.block_end(&stmts[..at], stmts, cur);
        }
        cur
    }

    /// A step that computes `e`, which leaves the function by a `try` in it.
    fn may_fail(&mut self, step: usize, e: &TExpr) {
        fn tries(e: &TExpr) -> Option<Span> {
            if matches!(e.kind, TExprKind::Try(_)) {
                return Some(e.span);
            }
            let mut found = None;
            each_part(e, &mut |p| found = found.or_else(|| tries(p)));
            found
        }
        if let Some(span) = tries(e) {
            let exit = self.left(Leaving::Try, span);
            if exit != self.exit {
                self.fails[step].push(exit);
            }
        }
    }

    /// The way out of the function from here.
    fn left(&mut self, how: Leaving, span: Span) -> usize {
        let mut exit = self.exit;
        if !self.linear.is_empty() {
            exit = self.add(Step::Left(how, span), vec![exit]);
        }
        self.leave(0, exit)
    }

    fn stmt(&mut self, s: &'a TStmt, cont: usize) -> usize {
        match s {
            TStmt::Let(id, e, sp) => {
                let step = self.add(Step::Let(*id, e, *sp), vec![cont]);
                self.may_fail(step, e);
                self.or_else_block(e, step)
            }
            TStmt::Assign(p, op, v, sp) => {
                let step = self.add(Step::Assign(p, op.is_some(), v, *sp), vec![cont]);
                self.may_fail(step, v);
                self.or_else_block(v, step)
            }
            TStmt::Switch {
                scrutinee,
                cases,
                span,
                ..
            } => {
                let mut heads = Vec::new();
                let mut names = Vec::new();
                for c in cases {
                    let mut b = Vec::new();
                    c.pats.iter().for_each(|p| p.binds(&mut b));
                    names.extend(b.iter().copied());
                    let own = b.iter().filter(|i| self.linear.contains(i));
                    let own: Vec<LocalId> = own.copied().collect();
                    let mut head = self.scoped(&c.body, cont, b);
                    if !own.is_empty() {
                        head = self.add(Step::Own(own), vec![head]);
                    }
                    heads.push(head);
                }
                let step = self.add(Step::Switch(names, scrutinee, *span), heads);
                self.may_fail(step, scrutinee);
                step
            }
            // The block of a `try` with no value may also reach its end, and
            // the next statement runs.
            TStmt::Expr(e, _) | TStmt::Discard(e, _) => {
                if let TExprKind::TryElseBlock(a, body) = &e.kind {
                    let block = self.list(body, cont);
                    return self.or_else(a, block, vec![cont]);
                }
                // Nothing comes after a `panic`.
                let next = match e.ends_program() {
                    true => Vec::new(),
                    false => vec![cont],
                };
                let step = self.add(Step::Eval(vec![e]), next);
                self.may_fail(step, e);
                step
            }
            TStmt::Return(e, sp) => {
                let exit = self.left(Leaving::Return, *sp);
                self.add(Step::Return(e.as_ref()), vec![exit])
            }
            TStmt::Break(_) => {
                let t = self.loops.last().map_or(cont, |l| l.0);
                let t = self.leave_loop(t);
                self.add(Step::Nop, vec![t])
            }
            TStmt::Continue(_) => {
                let t = self.loops.last().map_or(cont, |l| l.1);
                let t = self.leave_loop(t);
                self.add(Step::Nop, vec![t])
            }
            TStmt::If(c, t, e, _) => {
                let te = self.list(t, cont);
                let ee = self.list(e, cont);
                let step = self.add(Step::Eval(vec![c]), vec![te, ee]);
                self.may_fail(step, c);
                step
            }
            TStmt::While(c, body, _) => {
                let head = self.add(Step::Eval(vec![c]), vec![]);
                self.may_fail(head, c);
                self.loops.push((cont, head));
                self.loop_scopes.push(self.scopes.len());
                let be = self.list(body, head);
                self.loop_scopes.pop();
                self.loops.pop();
                self.succ[head].push(be);
                // `while (true)` ends only with a `break`.
                if !matches!(c.kind, TExprKind::Bool(true)) {
                    self.succ[head].push(cont);
                }
                head
            }
            TStmt::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                let head = self.add(Step::Define(*var), vec![]);
                self.loops.push((cont, head));
                self.loop_scopes.push(self.scopes.len());
                let be = self.scoped(body, head, vec![*var]);
                self.loop_scopes.pop();
                self.loops.pop();
                self.succ[head] = vec![be, cont];
                let step = self.add(Step::Eval(vec![start, end]), vec![head]);
                self.may_fail(step, start);
                self.may_fail(step, end);
                step
            }
            TStmt::ForEach {
                var,
                iter,
                body,
                span,
                ..
            } => {
                let head = self.add(Step::Bind(*var, iter, *span), vec![]);
                self.loops.push((cont, head));
                self.loop_scopes.push(self.scopes.len());
                let be = self.scoped(body, head, vec![*var]);
                self.loop_scopes.pop();
                self.loops.pop();
                self.succ[head] = vec![be, cont];
                let step = self.add(Step::Eval(vec![iter]), vec![head]);
                self.may_fail(step, iter);
                step
            }
            TStmt::Block(b, _) => self.list(b, cont),
            // Placed at the end of its block by `list`.
            TStmt::Defer(..) | TStmt::Hold(..) => cont,
        }
    }

    /// A `break` or `continue` to `target` leaves the blocks opened inside
    /// the loop: their variables end first.
    fn leave_loop(&mut self, target: usize) -> usize {
        let Some(&depth) = self.loop_scopes.last() else {
            return target;
        };
        let mut locals = Vec::new();
        let mut end = Span::default();
        for s in &self.scopes[depth..] {
            locals.extend(s.locals.iter().copied());
            end = s.end;
        }
        if locals.is_empty() {
            return target;
        }
        let target = self.add(Step::End(locals, end), vec![target]);
        self.leave(depth, target)
    }

    /// The value of a statement given with `else { ... }`: the block runs
    /// after what gives the value, instead of the step that stores it.
    fn or_else_block(&mut self, e: &'a TExpr, step: usize) -> usize {
        let (TExprKind::OrElseBlock(a, body) | TExprKind::TryElseBlock(a, body)) = &e.kind else {
            return step;
        };
        let block = self.list(body, step);
        let other = self.or_else(a, block, Vec::new());
        self.add(Step::Nop, vec![step, other])
    }

    /// The step of the value before an `else`, which gives it or runs `block`.
    fn or_else(&mut self, a: &'a TExpr, block: usize, next: Vec<usize>) -> usize {
        let step = self.add(Step::Eval(vec![a]), next);
        self.may_fail(step, a);
        self.fails[step].push(block);
        step
    }
}

/// The names the patterns of a condition (`x is some v && ...`) give values
/// to, as `emit` declares them before the condition.
fn condition_binds(e: &TExpr, out: &mut Vec<LocalId>) {
    match &e.kind {
        TExprKind::Is(_, p) => p.binds(out),
        TExprKind::Binary(_, a, b, _) => {
            condition_binds(a, out);
            condition_binds(b, out);
        }
        _ => {}
    }
}

/// The values of a format.
fn values_of(parts: &[FmtPart]) -> impl Iterator<Item = &TExpr> {
    parts.iter().filter_map(|p| match p {
        FmtPart::Value(v, _) => Some(v),
        FmtPart::Text(_) => None,
    })
}

/// The hidden variables an expression gives values to (`Stored`).
fn stored(e: &TExpr, out: &mut Vec<LocalId>) {
    if let TExprKind::Stored(id, _) = &e.kind {
        out.push(*id);
    }
    each_part(e, &mut |x| stored(x, out));
}

/// The variables an expression reads, with where.
fn reads(e: &TExpr, out: &mut Vec<(LocalId, Span)>) {
    if let TExprKind::Local(id) | TExprKind::Move(id) = &e.kind {
        out.push((*id, e.span));
    }
    each_part(e, &mut |x| reads(x, out));
}

/// The parts of an expression, in the order they are computed.
fn each_part(e: &TExpr, go: &mut impl FnMut(&TExpr)) {
    match &e.kind {
        TExprKind::Call(_, a)
        | TExprKind::CallSwap(_, a)
        | TExprKind::Builtin(_, a)
        | TExprKind::InitArray(a) => a.iter().for_each(go),
        TExprKind::BitMethod(_, r, a)
        | TExprKind::DynCall(_, _, r, a)
        | TExprKind::CallFn(r, a) => {
            go(r);
            a.iter().for_each(go);
        }
        TExprKind::FormatInto(t, p, f) => {
            go(t);
            go(p);
            go(f);
        }
        TExprKind::Field(b, _)
        | TExprKind::Len(b)
        | TExprKind::Borrow(b)
        | TExprKind::Deref(b)
        | TExprKind::Take(b)
        | TExprKind::ToDyn(b)
        | TExprKind::ToFn(b)
        | TExprKind::Keep(b)
        | TExprKind::Stored(_, b)
        | TExprKind::Unary(_, b, _)
        | TExprKind::Widen(b)
        | TExprKind::Shared(_, b)
        | TExprKind::ParseNum(b, _)
        | TExprKind::ParseRange(_, b, _)
        | TExprKind::Convert(_, b) => go(b),
        TExprKind::Index { base, idx, .. } => {
            go(base);
            go(idx);
        }
        TExprKind::SliceOf { base, range, .. } => {
            go(base);
            if let Some((l, h)) = range {
                go(l);
                go(h);
            }
        }
        TExprKind::Binary(_, a, b, _) | TExprKind::Within(a, b, _) => {
            go(a);
            go(b);
        }
        TExprKind::InitStruct(_, f) => f.iter().for_each(|(_, x)| go(x)),
        TExprKind::EnumValue(_, _, a) => a.iter().for_each(go),
        TExprKind::EnumNumber(b)
        | TExprKind::EnumFrom(_, b)
        | TExprKind::WrapSome(b)
        | TExprKind::WrapOk(b)
        | TExprKind::WrapErr(b)
        | TExprKind::Try(b)
        | TExprKind::Unwrap(b, _)
        | TExprKind::Checked(b)
        | TExprKind::Panic(b)
        | TExprKind::TryElseBlock(b, _)
        | TExprKind::Is(b, _)
        | TExprKind::OrElseBlock(b, _) => go(b),
        TExprKind::OrElse(a, b) | TExprKind::TryElse(a, b) => {
            go(a);
            go(b);
        }
        TExprKind::Print { parts, .. } => {
            for p in parts {
                if let FmtPart::Value(v, _) = p {
                    go(v);
                }
            }
        }
        TExprKind::Assert { cond, msg, .. } => {
            go(cond);
            for p in msg {
                if let FmtPart::Value(v, _) = p {
                    go(v);
                }
            }
        }
        _ => {}
    }
}

/// What a step reads and what it gives a new value.
fn uses_defs(s: &Step, f: &TFn) -> (Vec<(LocalId, Span)>, Option<LocalId>) {
    let mut u = Vec::new();
    let def = match s {
        Step::Eval(es) => {
            es.iter().for_each(|e| reads(e, &mut u));
            None
        }
        Step::Let(id, e, _) => {
            reads(e, &mut u);
            Some(*id)
        }
        Step::Assign(p, compound, v, _) => {
            reads(v, &mut u);
            match (&p.kind, compound) {
                // A reference to one value is written through: its value,
                // the place it names, is used (Chapter 6, rule 4).
                (TExprKind::Local(id), false) if !is_ref_local(f, *id) => Some(*id),
                _ => {
                    reads(p, &mut u);
                    None
                }
            }
        }
        Step::Return(e) => {
            if let Some(e) = e {
                reads(e, &mut u);
            }
            None
        }
        Step::Bind(id, it, _) => {
            reads(it, &mut u);
            Some(*id)
        }
        Step::Define(id) => Some(*id),
        Step::Drop(ids, _) => {
            u.extend(ids.iter().copied());
            None
        }
        Step::Switch(_, e, _) => {
            reads(e, &mut u);
            None
        }
        Step::Nop | Step::Entry | Step::End(..) | Step::Own(_) | Step::Left(..) => None,
    };
    (u, def)
}

/// What a step reads, and whether only at its end: an assignment makes its
/// value first, and then reaches the place it writes to.
fn step_reads(s: &Step, f: &TFn) -> Vec<(LocalId, Span, bool)> {
    let mut u = Vec::new();
    match s {
        Step::Eval(es) => es.iter().for_each(|e| reads(e, &mut u)),
        Step::Let(_, e, _)
        | Step::Bind(_, e, _)
        | Step::Switch(_, e, _)
        | Step::Return(Some(e)) => reads(e, &mut u),
        Step::Assign(p, _, v, _) => {
            reads(v, &mut u);
            let value = u.len();
            reads(p, &mut u);
            // A field of a variable is written without reading what the
            // variable refers to.
            let own = place_of(p).filter(|t| !is_ref_local(f, t.root));
            return u
                .into_iter()
                .enumerate()
                .filter(|(i, (id, _))| *i < value || own.as_ref().is_none_or(|t| t.root != *id))
                .map(|(i, (id, at))| (id, at, i >= value))
                .collect();
        }
        _ => {}
    }
    u.into_iter().map(|(id, at)| (id, at, false)).collect()
}

/// The names the patterns of a condition give values to, in its step.
fn binds_of(s: &Step) -> Vec<LocalId> {
    let mut ids = Vec::new();
    match s {
        Step::Eval(es) => es.iter().for_each(|e| {
            condition_binds(e, &mut ids);
            stored(e, &mut ids);
        }),
        Step::Let(_, e, _) | Step::Bind(_, e, _) | Step::Return(Some(e)) => stored(e, &mut ids),
        Step::Assign(p, _, v, _) => {
            stored(p, &mut ids);
            stored(v, &mut ids);
        }
        Step::Switch(names, e, _) => {
            ids.extend(names);
            stored(e, &mut ids);
        }
        _ => {}
    }
    ids
}

type Live = BTreeMap<LocalId, BTreeSet<(u32, u32)>>;

struct Checker<'a> {
    sigs: &'a Sigs,
    f: &'a TFn,
    sources: &'a SourceMap,
    /// After each step: the variables whose current value will be read, and
    /// where (start and end of the span).
    live_out: Vec<Live>,
    defs: Vec<Option<LocalId>>,
    /// The names each step gives values to while it runs.
    binds: Vec<Vec<LocalId>>,
    diags: Diags,
    reported: BTreeSet<(&'static str, u32, u32)>,
    report: bool,
    /// Whether loans from the caller (`external`) count in `access`: only
    /// for a resource written through a slice, which ends the value the
    /// caller's memory held.
    through_caller: bool,
    step: usize,
    /// What the step reads, in the order of the text, and whether it is
    /// read only at the end of the step, as the slice of `s[0] = f()`.
    step_reads: Vec<(LocalId, Span, bool)>,
    /// What the values already made refer to, while the rest of the
    /// expression that uses them is evaluated.
    pending: Vec<Held>,
    /// The state at the `try`s of the step, when their value is an error.
    failed: Option<State>,
    /// The instances checked again, and where the result of this one comes
    /// from.
    given: &'a Given<'a>,
    origins: Origins,
    /// What the next call checked does to the pools, and where it is.
    does: Does,
    /// The function whose call changes or reads the pools being checked.
    calling: Option<(String, Option<Unseen>)>,
    /// The variable whose end is being checked.
    ending: Option<LocalId>,
}

fn check_fn(sigs: &Sigs, f: &TFn, sources: &SourceMap, given: &Given) -> (Diags, Origins) {
    let mut g = Graph {
        steps: Vec::new(),
        succ: Vec::new(),
        fails: Vec::new(),
        exit: 0,
        loops: Vec::new(),
        dropped: f
            .locals
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                let ends = |t: &Ty| !given.changes.of_end(sigs, t).is_empty();
                !l.pool && (sigs.drops_through_refs(&l.ty) || !l.by_ref && ends(&l.ty))
            })
            .map(|(i, _)| i)
            .collect(),
        linear: f
            .locals
            .iter()
            .enumerate()
            .filter(|(_, l)| !l.by_ref && sigs.is_linear(&l.ty))
            .map(|(i, _)| i)
            .collect(),
        scopes: Vec::new(),
        loop_scopes: Vec::new(),
    };
    g.exit = g.add(Step::Nop, vec![]);
    let end = f.body.last().and_then(stmt_span).unwrap_or_default();
    let end = g.left(Leaving::End, end);
    let first = g.list(&f.body, end);
    let entry = g.add(Step::Entry, vec![first]);
    let n = g.steps.len();

    // Backward: live variables.
    let ud: Vec<_> = g.steps.iter().map(|s| uses_defs(s, f)).collect();
    // A hidden variable whose end reads what it refers to is still in use
    // when the next turn gives it another value.
    let binds: Vec<Vec<LocalId>> = g
        .steps
        .iter()
        .map(|s| {
            let mut ids = binds_of(s);
            ids.retain(|id| f.locals[*id].name != crate::temps::NAME || !g.dropped.contains(id));
            ids
        })
        .collect();
    let mut live_in: Vec<Live> = vec![Live::new(); n];
    let mut live_out: Vec<Live> = vec![Live::new(); n];
    let mut changed = true;
    while changed {
        changed = false;
        // A step is added after the ones it goes to, so this order has what
        // comes after each step first, and only loops need more turns.
        for i in 0..n {
            let mut out = Live::new();
            for &s in g.succ[i].iter().chain(&g.fails[i]) {
                for (k, v) in &live_in[s] {
                    out.entry(*k).or_default().extend(v.iter().copied());
                }
            }
            // What the end of the old value of a variable reads, and what a
            // `try` that fails still does with it, come before the new one.
            let old = ud[i].1.filter(|_| matches!(g.steps[i], Step::Assign(..)));
            let failing = |d: &LocalId| {
                let mut uses = g.fails[i].iter().filter_map(|s| live_in[*s].get(d));
                uses.next().cloned()
            };
            let kept = old.and_then(|d| match (&g.steps[i], failing(&d)) {
                (_, Some(uses)) => Some((d, uses)),
                (Step::Assign(.., sp), _) if g.dropped.contains(&d) => {
                    Some((d, BTreeSet::from([(sp.lo, sp.hi)])))
                }
                _ => None,
            });
            if let Some((d, uses)) = &kept {
                out.entry(*d).or_default().extend(uses.iter().copied());
            }
            let mut inn = out.clone();
            if let Some(d) = ud[i].1.filter(|_| kept.is_none()) {
                inn.remove(&d);
            }
            // The names of `x is some v` take a new value before any use.
            let taken = &binds[i];
            inn.retain(|id, _| !taken.contains(id));
            for (id, sp) in ud[i].0.iter().filter(|u| !taken.contains(&u.0)) {
                inn.entry(*id).or_default().insert((sp.lo, sp.hi));
            }
            if out != live_out[i] || inn != live_in[i] {
                live_out[i] = out;
                live_in[i] = inn;
                changed = true;
            }
        }
    }

    // A variable whose old value is still read by its step is not replaced
    // before the step ends.
    let still = |i: usize, d: LocalId| {
        matches!(g.steps[i], Step::Assign(..))
            && (g.dropped.contains(&d) || g.fails[i].iter().any(|s| live_in[*s].contains_key(&d)))
    };
    let defs = ud.iter().enumerate();
    let defs = defs.map(|(i, x)| x.1.filter(|d| !still(i, *d))).collect();
    let mut c = Checker {
        sigs,
        f,
        sources,
        live_out,
        defs,
        binds,
        diags: Diags::default(),
        reported: BTreeSet::new(),
        report: false,
        through_caller: false,
        step: 0,
        step_reads: Vec::new(),
        pending: Vec::new(),
        failed: None,
        given,
        origins: Origins::default(),
        does: Does::default(),
        calling: None,
        ending: None,
    };

    // Forward: origins of references and moves.
    let mut ins: Vec<Option<State>> = vec![None; n];
    ins[entry] = Some(State::default());
    let mut work: Vec<usize> = vec![entry];
    while let Some(i) = work.pop() {
        let Some(st) = ins[i].clone() else { continue };
        c.step = i;
        c.failed = None;
        let out = c.transfer(&g.steps[i], st);
        // A `try` that fails leaves in the middle of its step.
        let failed = c.failed.take();
        let failed = failed.as_ref().unwrap_or(&out);
        let next = g.succ[i].iter().map(|s| (*s, &out));
        for (s, out) in next.chain(g.fails[i].iter().map(|s| (*s, failed))) {
            let grew = match &mut ins[s] {
                Some(x) => x.merge(out),
                None => {
                    ins[s] = Some(out.clone());
                    true
                }
            };
            if grew {
                work.push(s);
            }
        }
    }

    // Report, from the final states.
    c.report = true;
    for (i, st) in ins.iter().enumerate() {
        if let Some(st) = st.clone() {
            c.step = i;
            c.transfer(&g.steps[i], st);
        }
    }
    (c.diags, c.origins)
}

/// What a call does to the pools, where it is, and whether its function is
/// known only when the program runs.
#[derive(Default)]
struct Does {
    set: Set,
    at: Span,
    unseen: Option<Unseen>,
}

/// Who an access is made by, for the words of `E0501`.
#[derive(Clone)]
struct Access {
    place: Place,
    write: bool,
    span: Span,
    /// How the argument is written, for the note of a call.
    shown: String,
    /// Whether the reference comes from a variable that already held it.
    held: bool,
}

impl Checker<'_> {
    fn line(&self, at: (u32, u32)) -> usize {
        let file = self.f_file();
        self.sources.line_col(file, at.0).0
    }

    fn f_file(&self) -> crate::span::FileId {
        self.sigs.fns[self.f.id].span.file
    }

    fn name(&self, id: LocalId) -> &str {
        &self.f.locals[id].name
    }

    fn place_name(&self, p: &Place) -> String {
        let mut s = self.name(p.root).to_string();
        let mut ty = self.f.locals[p.root].ty.clone();
        for &i in &p.path {
            if let Ty::Ref(t, _) = ty {
                ty = *t;
            }
            if let Ty::Struct(sid) = ty {
                let field = &self.sigs.structs[sid.0].fields[i];
                // A part of a pool, which the program knows as the pool.
                if field.name.starts_with('#') {
                    break;
                }
                s += ".";
                s += &field.name;
                ty = field.ty.clone();
            }
        }
        s
    }

    fn push(&mut self, d: Diagnostic) {
        if !self.report {
            return;
        }
        if self.reported.insert((d.code, d.span.lo, d.span.hi)) {
            self.diags.push(d);
        }
    }

    /// Whether the place holds a `dyn` reference, or is where a field that is
    /// a reference points. A call through it lends the place as `Self`, but
    /// what the call gives back lives where the reference points, which the
    /// place's own loans already name.
    fn is_elsewhere(&self, p: &Place) -> bool {
        self.crosses(p, true)
    }

    /// Whether the place is reached through a field that is a reference, or,
    /// with `or_dyn`, is a `dyn` one.
    fn crosses(&self, p: &Place, or_dyn: bool) -> bool {
        let strip = |mut t: &Ty| {
            while let Ty::Array(e, _) = t {
                t = e;
            }
            t.clone()
        };
        let mut ty = strip(&self.f.locals[p.root].ty);
        for &i in &p.path {
            let Ty::Struct(s) = &ty else { return false };
            let Some(f) = self.sigs.structs[s.0].fields.get(i) else {
                return false;
            };
            ty = strip(&f.ty);
            if matches!(ty, Ty::Ref(..)) {
                return true;
            }
        }
        or_dyn && matches!(ty, Ty::Dyn(..))
    }

    /// The variable a destination is reached from, through fields,
    /// positions, slices and `&`: `items` for `items[0].name`, `&dst` or
    /// `&l[0..2]`.
    fn dest_root(e: &TExpr) -> Option<LocalId> {
        match &e.kind {
            TExprKind::Local(id) | TExprKind::Stored(id, _) => Some(*id),
            TExprKind::Field(b, _)
            | TExprKind::Index { base: b, .. }
            | TExprKind::SliceOf { base: b, .. }
            | TExprKind::Borrow(b)
            | TExprKind::Deref(b)
            | TExprKind::ToDyn(b) => Self::dest_root(b),
            _ => None,
        }
    }

    /// Stores references into a variable reached as a destination; a slice
    /// variable passes them on to what it lends for writing.
    fn store_into(
        &mut self,
        st: &mut State,
        root: LocalId,
        kept: Held,
        at: Option<Span>,
        sp: Span,
    ) {
        if let Some(at) = at {
            self.declared_store(root, &kept, at);
        }
        let mut roots = vec![root];
        if matches!(self.f.locals[root].ty, Ty::Slice(_, View::Mut))
            || is_ref_local(self.f, root)
            || self.sigs.writes_elsewhere(&self.f.locals[root].ty)
        {
            if let Some(h) = st.loans.get(&root) {
                for (_, l) in h {
                    if l.write && !l.external && !roots.contains(&l.place.root) {
                        roots.push(l.place.root);
                    }
                }
            }
        }
        for r in roots {
            if self.holds_refs(&self.f.locals[r].ty) && !is_ref_local(self.f, r) {
                self.store(st, r, Vec::new(), kept.clone(), sp, false);
            }
        }
    }

    /// Whether a variable stands for a pool, and its type.
    fn pool_root(&self, id: LocalId) -> (bool, &Ty) {
        let l = &self.f.locals[id];
        (l.pool, &l.ty)
    }

    /// The variable that stands for a pool here.
    fn pool_var(&self, s: StructId) -> Option<LocalId> {
        let mut all = self.f.locals.iter();
        all.position(|l| l.pool && l.ty == Ty::Struct(s))
    }

    /// The accesses to pools of a call or of the end of a value: the place,
    /// and whether it changes.
    fn pool_places(&self, set: &Set) -> Vec<(Place, bool)> {
        let one = |(s, level): (&StructId, &Level)| {
            let root = self.pool_var(*s)?;
            let fields = &self.sigs.structs[s.0].fields;
            let values = fields.iter().position(|f| f.name == crate::pools::VALUES)?;
            let path = match level {
                Level::Edits => vec![values],
                _ => Vec::new(),
            };
            Some((Place { root, path }, *level != Level::Reads))
        };
        set.iter().filter_map(one).collect()
    }

    /// A value ends here: its `drop` reaches the pools it changes, while no
    /// reference to them is in use.
    fn ends(&mut self, st: &State, ty: &Ty, span: Span) {
        let set = self.given.changes.of_end(self.sigs, ty);
        for (p, write) in self.pool_places(&set) {
            self.access(st, &p, write, span, false);
            if write {
                self.change_within(st, &p, span, span.hi, false);
            }
        }
    }

    /// `ends` for the value a place of `root` had: when `root` is a pool,
    /// the `drop` cannot change that pool.
    fn ends_in(&mut self, st: &State, root: LocalId, ty: &Ty, span: Span) {
        self.ends(st, ty, span);
        let (true, Ty::Struct(s)) = self.pool_root(root) else {
            return;
        };
        let set = self.given.changes.of_end(self.sigs, ty);
        if set.get(s).is_some_and(|l| *l > Level::Reads) {
            let name = self.name(root).to_string();
            self.push(
                Diagnostic::new(
                    "E0501",
                    span,
                    format!("the `drop` of the old value changes `{name}`, where it is"),
                )
                .label("the old value ends here")
                .help("take the old value out first, and let it end in a statement of its own"),
            );
        }
    }

    /// The parameter a local is, by its position.
    fn param_pos(&self, id: LocalId) -> Option<usize> {
        self.f.params.iter().position(|&p| p == id)
    }

    /// Whether a parameter's type mentions a parameter of a template: what
    /// a template stores of a `T` is its instance's business (Chapter 18,
    /// "Generics e referências").
    fn generic_param(&self, k: usize) -> bool {
        fn has(t: &Ty) -> bool {
            match t {
                Ty::Param(..) => true,
                Ty::Slice(e, _) | Ty::Array(e, _) | Ty::Opt(e) => has(e),
                Ty::Res(a, b) => has(a) || has(b),
                _ => false,
            }
        }
        has(&self.sigs.fns[self.f.id].params[k].ty)
    }

    /// Keeps where the result comes from, for the callers of an instance.
    fn note_origins(&mut self, held: &Held) {
        for (_, l) in held {
            // A global lasts as long as the program, and nothing changes it.
            if self.f.locals[l.place.root].global {
                continue;
            }
            if let (true, Ty::Struct(s)) = self.pool_root(l.place.root) {
                self.origins.pools.insert(*s);
                continue;
            }
            match self.param_pos(l.place.root) {
                Some(k) if l.external => {
                    self.origins.from.insert((k, l.place.path.clone()));
                }
                Some(k) if self.f.locals[l.place.root].by_ref => {
                    self.origins.own |= !self.sigs.fns[self.f.id].params[k].captured;
                    self.origins.from.insert((k, Vec::new()));
                }
                _ => self.origins.gone |= !l.external && !self.is_elsewhere(&l.place),
            }
        }
    }

    /// `E0506`: a returned value that refers to a parameter the function's
    /// `from` does not name.
    fn declared_origin(&mut self, e: &TExpr, held: &Held) {
        let info = &self.sigs.fns[self.f.id];
        let Some(list) = info.from.as_ref().and_then(|f| f.result.clone()) else {
            return;
        };
        for (_, l) in held {
            let Some(k) = self.param_pos(l.place.root) else {
                continue;
            };
            let named = list
                .iter()
                .any(|(j, path)| *j == k && l.place.path.starts_with(path));
            if named {
                continue;
            }
            let declared: Vec<String> = list
                .iter()
                .map(|(j, path)| {
                    self.place_name(&Place {
                        root: self.f.params[*j],
                        path: path.clone(),
                    })
                })
                .collect();
            let origin = self.place_name(&l.place);
            let d = Diagnostic::new(
                "E0506",
                e.span,
                format!(
                    "the result is declared to come from `{}`, and this comes from `{origin}`",
                    declared.join("`, `")
                ),
            )
            .label(format!("this comes from `{origin}`"));
            self.push(d);
            return;
        }
    }

    /// `E0508`: a reference to one parameter stored where the caller sees
    /// it, in another, without `from(dest: origin)` in the signature.
    fn declared_store(&mut self, dest: LocalId, held: &Held, span: Span) {
        // What `add` receives was held to `stored_in_pool` where the program
        // calls it.
        if self.sigs.of_pool(self.f.id) || self.stored_in_pool(dest, held, span) {
            return;
        }
        let Some(d) = self.param_pos(dest) else {
            return;
        };
        // The caller sees what is stored in a `ref` parameter, and what is
        // stored through a slice or a `ref dyn` the parameter holds.
        let local = &self.f.locals[dest];
        if !local.by_ref && !self.sigs.reaches_out(&local.ty) {
            return;
        }
        let stores = self.sigs.fns[self.f.id]
            .from
            .as_ref()
            .map(|f| f.stores.clone())
            .unwrap_or_default();
        for (_, l) in held {
            if self.pool_root(l.place.root).0 {
                let (dn, on) = (self.name(dest).to_string(), self.place_name(&l.place));
                self.push(
                    Diagnostic::new(
                        "E0508",
                        span,
                        format!("a reference into the pool `{on}` is stored in `{dn}`"),
                    )
                    .label(format!("this refers to a value of `{on}`"))
                    .note(format!(
                        "the caller would not know that `{dn}` keeps `{on}` from changing"
                    ))
                    .help("store the handle, and reach the value by it"),
                );
                return;
            }
            let Some(o) = self.param_pos(l.place.root) else {
                // A variable of this function, stored where the caller sees
                // it, would be gone when the caller looks (`E0504`).
                if !l.external && !self.f.locals[l.place.root].by_ref {
                    self.origins.kept = true;
                    let (dn, on) = (self.name(dest).to_string(), self.place_name(&l.place));
                    self.push(
                        Diagnostic::new(
                            "E0504",
                            span,
                            format!("a reference to `{on}` is stored in `{dn}`, and `{on}` ends when the function returns"),
                        )
                        .label(format!("this refers to `{on}`"))
                        .note("the caller would get a reference to memory that no longer exists"),
                    );
                    return;
                }
                continue;
            };
            // What a closure stores in what it captured is never told to the
            // function around it, not even for a `T`.
            let closure = self.sigs.fns[self.f.id].params[d].captured;
            if closure && o != d {
                let (dn, on) = (
                    self.name(dest).to_string(),
                    self.name(l.place.root).to_string(),
                );
                self.push(
                    Diagnostic::new(
                        "E0508",
                        span,
                        format!("a closure cannot store a reference to `{on}` in `{dn}`"),
                    )
                    .label(format!("this refers to `{on}`"))
                    .note(format!(
                        "`{dn}` is outside the closure, where nothing says what it would refer to"
                    ))
                    .help("copy the data, or do it in a loop"),
                );
                return;
            }
            // The callers of an instance take it as able to store whatever
            // it receives.
            let instance = self.sigs.concrete_inst(self.f.id);
            if o == d || instance || self.generic_param(o) || stores.contains(&(d, o)) {
                continue;
            }
            let (dn, on) = (
                self.name(dest).to_string(),
                self.name(l.place.root).to_string(),
            );
            self.push(
                Diagnostic::new(
                    "E0508",
                    span,
                    format!("a reference to `{on}` is stored in `{dn}`, and the signature does not say so"),
                )
                .label(format!("this refers to `{on}`"))
                .help(format!("write `from({dn}: {on})` to declare it")),
            );
            return;
        }
    }

    /// `E0504`: a value stored in a pool, which lasts the whole program,
    /// refers to something that may not.
    fn stored_in_pool(&mut self, dest: LocalId, held: &Held, span: Span) -> bool {
        let Some((_, l)) = held.iter().next().filter(|_| self.pool_root(dest).0) else {
            return false;
        };
        let pool = self.name(dest).to_string();
        let kind = match self.f.locals[dest].global {
            true => "the global",
            false => "the pool",
        };
        let origin = self.place_name(&l.place);
        let short = !l.external && !self.f.locals[l.place.root].by_ref;
        let ends = if short {
            format!("`{origin}`, which ends with the function")
        } else {
            format!("`{origin}`, which may end before the program does")
        };
        self.push(
            Diagnostic::new(
                "E0504",
                span,
                format!("a value stored in {kind} `{pool}` holds a reference to {ends}"),
            )
            .label(format!("this refers to `{origin}`"))
            .help("keep the text itself in the value, in a `Text<N>` field, or a handle"),
        );
        true
    }

    /// The place of a slice field of a struct that owns its block
    /// (`@release`), when the expression is one.
    fn owned_block(&self, e: &TExpr) -> Option<Place> {
        let TExprKind::Field(owner, _) = &e.kind else {
            return None;
        };
        let Ty::Struct(s) = &owner.ty else {
            return None;
        };
        if self.sigs.structs[s.0].release.is_none() || !matches!(e.ty, Ty::Slice(..)) {
            return None;
        }
        place_of(e)
    }

    /// Evaluates an expression that names memory reached through a
    /// position of a slice, as `xs[0].items` or `xs[0][1]`, for a
    /// reference into it: what its value refers to, and what keeps the
    /// memory of the slice alive (BUG-010). An expression that is not
    /// reached through a slice is evaluated as it is.
    fn view(&mut self, e: &TExpr, st: &mut State, write: bool, span: Span) -> Held {
        if place_of(e).is_some() {
            return self.eval(e, st, None);
        }
        match &e.kind {
            TExprKind::Field(b, i) => {
                let held = self.view(b, st, write, span);
                held.into_iter()
                    .filter_map(|(p, l)| match p.split_first() {
                        Some((f, rest)) if f == i => Some((rest.to_vec(), l)),
                        Some(_) => None,
                        None => Some((Vec::new(), l)),
                    })
                    .collect()
            }
            TExprKind::Index {
                base,
                idx,
                len: Some(_),
                ..
            } => {
                let h = self.view(base, st, write, span);
                self.eval(idx, st, None);
                h
            }
            TExprKind::Index {
                base,
                idx,
                len: None,
                ..
            } => {
                let h = self.slice_storage(base, st, write, span);
                self.pending.push(h);
                self.eval(idx, st, None);
                let h = self.pending.pop().unwrap_or_default();
                h.into_iter().map(|(_, l)| (Vec::new(), l)).collect()
            }
            _ => self.eval(e, st, None),
        }
    }

    /// The collections (`@release`) whose blocks hold the memory an
    /// expression reached through positions of slices names: the places
    /// `slice_storage` lends for that memory.
    fn storage_owners(&self, e: &TExpr) -> Vec<Place> {
        if place_of(e).is_some() {
            return Vec::new();
        }
        match &e.kind {
            TExprKind::Field(b, _)
            | TExprKind::Index {
                base: b,
                len: Some(_),
                ..
            } => self.storage_owners(b),
            TExprKind::Index {
                base, len: None, ..
            } => match place_of(base) {
                Some(p) if self.owned_block(base).is_some() => vec![p],
                Some(_) => Vec::new(),
                None => match &base.kind {
                    TExprKind::Field(owner, _) => self.storage_owners(owner),
                    _ => Vec::new(),
                },
            },
            _ => Vec::new(),
        }
    }

    /// What the memory of an indexed value depends on, while its position is
    /// computed: `xs[f(&xs)]` reaches the block of `xs` before the call that
    /// may free it.
    fn memory_of(&self, base: &TExpr, st: &State) -> Held {
        let lent = |place: Place| {
            let since = (base.span.lo, base.span.hi);
            let loan = Loan {
                place,
                write: false,
                external: false,
                part: false,
                since,
            };
            (Vec::new(), loan)
        };
        let Some(p) = place_of(base) else {
            let loans = Self::dest_root(base).and_then(|r| st.loans.get(&r).cloned());
            let mut held = loans.unwrap_or_default();
            held.extend(self.storage_owners(base).into_iter().map(lent));
            return held;
        };
        let mut held = self.held_at(st, &p);
        if self.owned_block(base).is_some() {
            held.insert(lent(p));
        }
        held
    }

    /// Evaluates a slice for a reference into its memory: the references
    /// it holds, and the collection that owns its block (`@release`),
    /// which may free the block when it changes. A collection that is
    /// itself an element of a slice, as `xs[0]` of a list of lists, is
    /// kept alive by what keeps that slice alive.
    fn slice_storage(&mut self, s: &TExpr, st: &mut State, write: bool, span: Span) -> Held {
        let narrow = |h: Held| -> Held {
            h.into_iter()
                .map(|(path, mut l)| {
                    l.write = l.write && write;
                    (path, l)
                })
                .collect()
        };
        if let Some(p) = place_of(s) {
            let mut h = narrow(self.eval(s, st, None));
            if self.owned_block(s).is_some() {
                self.access(st, &p, write, span, false);
                h.insert((
                    Vec::new(),
                    Loan {
                        place: p,
                        write,
                        external: false,
                        part: false,
                        since: (span.lo, span.hi),
                    },
                ));
            }
            return h;
        }
        if let TExprKind::Field(owner, _) = &s.kind {
            if let Ty::Struct(k) = &owner.ty {
                if self.sigs.structs[k.0].release.is_some() {
                    let h = self.view(owner, st, write, span);
                    return narrow(h.into_iter().map(|(_, l)| (Vec::new(), l)).collect());
                }
            }
        }
        narrow(self.eval(s, st, None))
    }

    fn holds_refs(&self, ty: &Ty) -> bool {
        self.sigs.holds_refs(ty)
    }

    /// Whether a variable holds references: by its type, or because it is
    /// a reference to one value itself.
    fn holds(&self, id: LocalId) -> bool {
        is_ref_local(self.f, id) || self.holds_refs(&self.f.locals[id].ty)
    }

    /// The fields of a value that refer to something, through the structs in
    /// it, and whether each one changes what it refers to.
    fn ref_parts(&self, ty: &Ty, path: &mut Vec<usize>, out: &mut Vec<(Vec<usize>, bool)>) {
        match ty {
            Ty::Struct(s) => {
                for (i, f) in self.sigs.structs[s.0].fields.iter().enumerate() {
                    if self.holds_refs(&f.ty) {
                        path.push(i);
                        self.ref_parts(&f.ty, path, out);
                        path.pop();
                    }
                }
            }
            _ => {
                let write = matches!(
                    ty,
                    Ty::Slice(_, View::Mut) | Ty::Ref(_, true) | Ty::Dyn(_, true)
                );
                out.push((path.clone(), write));
            }
        }
    }

    fn transfer(&mut self, s: &Step, mut st: State) -> State {
        if self.report {
            self.step_reads = step_reads(s, self.f);
        }
        for id in &self.binds[self.step] {
            st.loans.remove(id);
        }
        match s {
            Step::Nop => {}
            Step::Drop(ids, all) => {
                self.end_order(&st, ids, all);
                for (id, span) in ids {
                    if !st.moved.contains_key(id) && !self.f.locals[*id].by_ref {
                        let ty = self.f.locals[*id].ty.clone();
                        self.ending = Some(*id);
                        self.ends(&st, &ty, *span);
                        self.ending = None;
                    }
                }
            }
            Step::End(ids, end) => {
                self.still_owed(&st, Some(ids), Leaving::End, *end);
                self.end_block(&mut st, ids, *end);
            }
            Step::Own(ids) => ids.iter().for_each(|id| self.owe(&mut st, *id)),
            Step::Left(how, span) => self.still_owed(&st, None, *how, *span),
            Step::Entry => {
                for (k, &p) in self.f.params.iter().enumerate() {
                    let l = &self.f.locals[p];
                    let info = &self.sigs.fns[self.f.id].params[k];
                    if self.holds_refs(&l.ty) {
                        // A struct's fields that refer to something are told
                        // apart, for `from(it.rest)`.
                        let mut parts = Vec::new();
                        self.ref_parts(&l.ty, &mut Vec::new(), &mut parts);
                        for (path, write) in parts {
                            let loan = Loan {
                                place: Place {
                                    root: p,
                                    path: path.clone(),
                                },
                                write,
                                external: true,
                                part: false,
                                since: (l.span.lo, l.span.hi),
                            };
                            st.loans.entry(p).or_default().insert((path, loan));
                        }
                    }
                    let _ = info;
                    self.owe(&mut st, p);
                }
            }
            Step::Eval(es) => {
                for e in es {
                    self.eval(e, &mut st, None);
                }
            }
            Step::Let(id, e, sp) => {
                let name = format!("to `{}`", self.name(*id));
                let held = self.eval(e, &mut st, Some(&name));
                st.moved.remove(id);
                self.move_changing(e, &held, &mut st, &name);
                self.store(&mut st, *id, Vec::new(), held, *sp, true);
                self.owe(&mut st, *id);
            }
            Step::Assign(p, compound, v, sp) => {
                let target = place_of(p);
                let desc = target
                    .as_ref()
                    .map(|t| format!("to `{}`", self.place_name(t)));
                let held = self.eval(v, &mut st, desc.as_deref());
                self.move_changing(v, &held, &mut st, desc.as_deref().unwrap_or("away"));
                // A value that holds no references, as one read through a
                // reference to a copied type, refers to nothing (BUG-020).
                let held = if self.holds_refs(&v.ty) || self.sigs.copy_reborrows(&v.ty) {
                    held
                } else {
                    Held::new()
                };
                if self.sigs.is_linear(&p.ty) {
                    self.replaced(&mut st, target.as_ref(), p.span);
                }
                match &target {
                    Some(t) => {
                        if *compound || !t.path.is_empty() {
                            self.use_root(&st, t.root, p.span);
                        }
                        self.access(&st, t, true, p.span, false);
                        if !*compound {
                            self.ends_in(&st, t.root, &p.ty, p.span);
                            if let Some(own) = held
                                .iter()
                                .find(|(_, l)| l.place.root == t.root && !l.external)
                            {
                                let into = self.place_name(&own.1.place);
                                let to = self.place_name(t);
                                // The whole variable gets a new value, and the
                                // one the reference points into ends.
                                let msg = if t.path.is_empty() {
                                    format!("the new value of `{to}` refers to `{into}`, which it replaces")
                                } else {
                                    format!("`{to}` cannot refer to `{into}`, a field of the same struct")
                                };
                                self.push(
                                    Diagnostic::new("E0509", v.span, msg)
                                    .label(format!(
                                        "a reference into `{}` itself",
                                        self.name(t.root)
                                    ))
                                    .help("store the position and the length, and take the slice when it is needed"),
                                );
                            }
                            let whole = t.path.is_empty() && is_whole_local(p);
                            if whole {
                                st.moved.remove(&t.root);
                            }
                            if is_ref_local(self.f, t.root) || self.crosses(t, false) {
                                // Written through: the place it names keeps
                                // what the value refers to.
                                self.store_into(&mut st, t.root, held, Some(v.span), *sp);
                            } else if self.holds_refs(&self.f.locals[t.root].ty) {
                                self.declared_store(t.root, &held, v.span);
                                self.store(&mut st, t.root, t.path.clone(), held, *sp, whole);
                            }
                        }
                    }
                    None => {
                        // A write through a slice, or into a temporary. What a
                        // slice parameter's elements hold, the caller holds.
                        self.eval_place_parts(p, &mut st);
                        if let Some(slice) = sliced(p) {
                            self.elements(slice, &st, true, *sp);
                        }
                        // A resource written into an element of a slice ends
                        // the one it replaces, and the block that one owns:
                        // the write changes the collection that keeps the
                        // memory alive, as `xs[0] = t` changes `xs`.
                        if self.sigs.is_resource(&p.ty) {
                            // Through a slice that no collection here owns,
                            // as `a[0] = u` with `a = &xs[0..1]` or a slice
                            // parameter, what the slice points into changes:
                            // a view taken through the same slice ends there.
                            let held = self.view(p, &mut st, true, *sp);
                            if self.storage_owners(p).is_empty() {
                                self.through_caller = true;
                                for (_, l) in held {
                                    self.access(&st, &l.place, true, *sp, false);
                                }
                                self.through_caller = false;
                            }
                        }
                        if let Some(root) = Self::dest_root(p) {
                            self.store_into(&mut st, root, held, Some(v.span), *sp);
                        }
                    }
                }
            }
            Step::Return(e) => {
                if let Some(e) = e {
                    let held = self.eval(e, &mut st, Some("out of the function"));
                    self.escape(e, &held);
                    self.note_origins(&held);
                    self.lent_twice(e, &held);
                    self.declared_origin(e, &held);
                }
            }
            Step::Bind(id, it, sp) => {
                self.elements(it, &st, false, it.span);
                let held = match place_of(it) {
                    Some(p) if self.holds_refs(&self.f.locals[*id].ty) => self
                        .held_at(&st, &p)
                        .into_iter()
                        .map(|(_, l)| (Vec::new(), l))
                        .collect(),
                    _ => Held::new(),
                };
                self.store(&mut st, *id, Vec::new(), held, *sp, true);
            }
            Step::Define(id) => {
                st.loans.remove(id);
            }
            Step::Switch(ids, scrutinee, sp) => {
                // What a case takes out of the value refers to what the value
                // refers to, one made by a call or moved out of its variable
                // too.
                let held = self.eval(scrutinee, &mut st, None);
                for id in ids {
                    let h = held.iter().map(|(_, l)| (Vec::new(), l.clone())).collect();
                    self.store(&mut st, *id, Vec::new(), h, *sp, true);
                }
            }
        }
        st
    }

    /// A `fn` that changes what it captured is moved when it is assigned
    /// (Chapter 22): the variable it was in is not used again.
    fn move_changing(&mut self, e: &TExpr, held: &Held, st: &mut State, into: &str) {
        let (TExprKind::Local(id), Ty::Fn(_)) = (&e.kind, &e.ty) else {
            return;
        };
        if held.iter().any(|(_, l)| l.write && !l.external) {
            let at = (e.span.lo, e.span.hi, into.to_string());
            st.moved.insert(*id, at);
        }
    }

    /// Gives a variable (or a field of it) the references of a value.
    fn store(
        &self,
        st: &mut State,
        id: LocalId,
        path: Vec<usize>,
        held: Held,
        sp: Span,
        whole: bool,
    ) {
        // The variable names other elements from here on.
        if !self.f.params.contains(&id) {
            for held in st.loans.values_mut() {
                held.retain(|(_, l)| {
                    !l.part || l.place.root != id || !l.place.path.starts_with(&path)
                });
            }
        }
        if !self.holds(id) {
            st.loans.remove(&id);
            return;
        }
        let entry = st.loans.entry(id).or_default();
        if whole {
            entry.clear();
        } else if !path.is_empty() {
            entry.retain(|(p, _)| !p.starts_with(&path));
        }
        for (p, mut l) in held {
            if l.part && l.place.root == id {
                continue;
            }
            if !l.external || l.part {
                l.since = (sp.lo, sp.hi);
            }
            let mut full = path.clone();
            full.extend(p);
            entry.insert((full, l));
        }
    }

    /// The loan of the elements of a slice that changes them, held by a
    /// variable of the function: what is made from the variable refers to
    /// them until the variable names others (BUG-083). A slice that the
    /// function received has it from the start, and the block of a collection
    /// is lent by `slice_storage`.
    fn part_of(&self, e: &TExpr, p: &Place) -> Option<(Vec<usize>, Loan)> {
        let own = matches!(e.ty, Ty::Slice(_, View::Mut))
            && !self.f.params.contains(&p.root)
            && !self.f.locals[p.root].global
            && self.owned_block(e).is_none();
        own.then(|| {
            let loan = Loan {
                place: p.clone(),
                write: true,
                external: true,
                part: true,
                since: (e.span.lo, e.span.hi),
            };
            (Vec::new(), loan)
        })
    }

    /// The loans a variable's part holds.
    fn held_at(&self, st: &State, p: &Place) -> Held {
        let Some(h) = st.loans.get(&p.root) else {
            return Held::new();
        };
        h.iter()
            .filter_map(|(path, l)| {
                if path.starts_with(&p.path) {
                    Some((path[p.path.len()..].to_vec(), l.clone()))
                } else if p.path.starts_with(path) {
                    Some((Vec::new(), l.clone()))
                } else {
                    None
                }
            })
            .collect()
    }

    /// The variables `ids` end with their block. A variable that outlives
    /// them and still holds a reference into one of them, and is used
    /// again, would read memory that no longer exists (BUG-008).
    fn end_block(&mut self, st: &mut State, ids: &[LocalId], end: Span) {
        // A variable that refers into an ended one, directly or through
        // others, refers to memory that no longer exists: each one is mapped
        // to the ended variable at the bottom of the chain.
        let mut through: BTreeMap<LocalId, LocalId> = ids.iter().map(|&i| (i, i)).collect();
        let mut apart: BTreeSet<Place> = BTreeSet::new();
        for (_, l) in st.loans.values().flatten() {
            if self.is_elsewhere(&l.place) {
                apart.insert(l.place.clone());
            }
        }
        let ended = |l: &Loan| !l.external && !apart.contains(&l.place);
        loop {
            let mut grew = false;
            for (h, held) in &st.loans {
                if through.contains_key(h) {
                    continue;
                }
                if let Some(l) = held
                    .iter()
                    .find(|(_, l)| ended(l) && through.contains_key(&l.place.root))
                {
                    let bottom = through[&l.1.place.root];
                    through.insert(*h, bottom);
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        let live = &self.live_out[self.step];
        let mut found = Vec::new();
        for (h, held) in &st.loans {
            if ids.contains(h) {
                continue;
            }
            let Some(next) = live.get(h) else { continue };
            for (_, l) in held {
                if !ended(l) {
                    continue;
                }
                if let Some(&bottom) = through.get(&l.place.root) {
                    let at = next.iter().next().copied().unwrap_or(l.since);
                    found.push((*h, l.clone(), bottom, at));
                    break;
                }
            }
        }
        self.told_by_channel(&mut found);
        for (h, l, bottom, at) in found {
            let origin = self.name(bottom).to_string();
            let hn = self.name(h).to_string();
            let origin = match origin.as_str() {
                "#closure" => "the closure".to_string(),
                _ => origin,
            };
            if origin == crate::temps::NAME {
                let made = self.f.locals[bottom].span;
                self.push(
                    Diagnostic::new(
                        "E0504",
                        made,
                        format!(
                            "this value has no name and ends with its block after line {}, and `{hn}` still refers to it",
                            self.line((end.hi, end.hi))
                        ),
                    )
                    .label("made here, only to be lent")
                    .note(format!("`{hn}` is used on line {}", self.line(at)))
                    .help("give it a name in the block where the reference is used"),
                );
                continue;
            }
            if origin == "#for" {
                // Told where the next turn takes the place of the item.
                let told = self.diags.list.iter();
                if self.report
                    && !told
                        .clone()
                        .any(|d| d.message.contains("of the `for` in the next turn"))
                {
                    self.item_outlives(&hn, l.since, at, end);
                }
                continue;
            }
            let span = Span {
                file: self.f_file(),
                lo: l.since.0,
                hi: l.since.1,
            };
            self.push(
                Diagnostic::new(
                    "E0504",
                    span,
                    format!(
                        "`{origin}` ends with its block after line {}, and `{hn}` still refers to it",
                        self.line((end.hi, end.hi))
                    ),
                )
                .label(if l.place.root == bottom {
                    format!("`{hn}` takes a reference to `{origin}` here")
                } else {
                    format!(
                        "`{hn}` takes a reference to `{}` here, which refers to `{origin}`",
                        self.place_name(&l.place)
                    )
                })
                .note(format!(
                    "`{hn}` is used on line {}, after `{origin}` no longer exists",
                    self.line(at)
                )),
            );
        }
        for held in st.loans.values_mut() {
            held.retain(|(_, l)| l.external || !ids.contains(&l.place.root));
        }
        st.loans.retain(|k, _| !ids.contains(k));
        for id in ids {
            st.moved.remove(id);
        }
    }

    /// A variable that now holds a value: of a `Linear` type, it is owed. In
    /// a function of the type that receives it by value, the value may end,
    /// and only its fields of `Linear` types are owed.
    fn owe(&self, st: &mut State, id: LocalId) {
        let l = &self.f.locals[id];
        if l.by_ref || !self.sigs.is_linear(&l.ty) {
            return;
        }
        match &l.ty {
            Ty::Struct(s) if self.ends_here(id) => {
                let fields = self.sigs.structs[s.0].fields.iter().enumerate();
                let fields = fields.filter(|(_, f)| self.sigs.is_linear(&f.ty));
                st.owed.extend(fields.map(|(i, _)| (id, vec![i])));
            }
            _ => {
                st.owed.insert((id, Vec::new()));
            }
        }
    }

    /// Whether the variable is a parameter by value of a function of its type.
    fn ends_here(&self, id: LocalId) -> bool {
        self.f.params.contains(&id)
            && self.sigs.fns[self.f.id].owner.as_ref() == Some(&self.f.locals[id].ty)
    }

    /// `E0510`: a value of a `Linear` type that nobody received where the
    /// variables `ids`, or all of them, end.
    fn still_owed(&mut self, st: &State, ids: Option<&[LocalId]>, how: Leaving, span: Span) {
        for (root, path) in &st.owed {
            if ids.is_some_and(|ids| !ids.contains(root)) {
                continue;
            }
            let l = &self.f.locals[*root];
            let place = Place {
                root: *root,
                path: path.clone(),
            };
            let mut ty = self.sigs.type_name(&l.ty);
            if let (Ty::Struct(s), Some(i)) = (&l.ty, path.first()) {
                ty = self.sigs.type_name(&self.sigs.structs[s.0].fields[*i].ty);
            }
            let hidden = l.name.starts_with('#');
            let name = match hidden {
                true => format!("a `{ty}` with no name"),
                false => format!("`{}`", self.place_name(&place)),
            };
            let d = match how {
                Leaving::End => {
                    Diagnostic::new("E0510", l.span, format!("{name} must be consumed"))
                        .label(format!("still there at the end of its block, after line {}", self.line((span.hi, span.hi))))
                }
                Leaving::Return => Diagnostic::new(
                    "E0510",
                    span,
                    format!("{name} must be consumed, and this `return` leaves the function before that"),
                )
                .label("the function returns here"),
                Leaving::Try => Diagnostic::new(
                    "E0510",
                    span,
                    format!("{name} must be consumed, and this `try` can leave the function before that"),
                )
                .label("the function may return here"),
            };
            let d = d.note(format!("`{ty}` declares `Linear`"));
            let d = match how {
                Leaving::Try => d.help(format!(
                    "handle the error with `else {{ ... }}`, and give {name} to a function of `{ty}` before leaving"
                )),
                _ => d.help(format!("give it to a function of `{ty}` that receives it by value")),
            };
            self.push(d);
        }
    }

    /// `E0510`: a new value in the place of one that nobody received.
    fn replaced(&mut self, st: &mut State, p: Option<&Place>, span: Span) {
        let whole = p.filter(|p| p.path.is_empty() && !self.f.locals[p.root].by_ref);
        let mine = p
            .filter(|p| p.path.len() == 1 && self.ends_here(p.root))
            .or(whole);
        match mine.map(|p| (p.root, p.path.clone())) {
            Some(place) if !st.owed.contains(&place) => {
                st.owed.insert(place);
            }
            _ => self.push(
                Diagnostic::new(
                    "E0510",
                    span,
                    "the value that is here must be consumed first",
                )
                .label("a new value would replace it")
                .help("give the old value to a function of its type"),
            ),
        }
    }

    /// `take` of a value of a `Linear` type: from a variable, as a move, or
    /// from a field where the struct that holds it ends.
    fn taken(&mut self, st: &mut State, p: &TExpr, span: Span) {
        let place = place_of(p).map(|p| (p.root, p.path));
        if let Some(place) = place {
            if st.owed.remove(&place) {
                if place.1.is_empty() {
                    let desc = "away".to_string();
                    st.moved.insert(place.0, (span.lo, span.hi, desc));
                }
                return;
            }
        }
        self.push(
            Diagnostic::new("E0510", span, "this value cannot be taken from its place")
                .label("what holds it would go on without it")
                .help("take it in a function that receives the struct by value, and only once"),
        );
    }

    /// `E0504`: the end of a value reads what it refers to, and a variable
    /// declared after it ends before it (Chapter 24).
    fn end_order(&mut self, st: &State, ids: &[(LocalId, Span)], all: &[LocalId]) {
        for (id, end) in ids {
            let ty = &self.f.locals[*id].ty;
            if st.moved.contains_key(id) || !self.sigs.drop_reads_refs(ty) {
                continue;
            }
            let before: Vec<LocalId> = all.iter().take_while(|x| *x != id).copied().collect();
            let (mut seen, mut next) = (vec![*id], vec![*id]);
            while let Some(h) = next.pop() {
                for (_, l) in st.loans.get(&h).into_iter().flatten() {
                    let root = l.place.root;
                    if l.external || seen.contains(&root) {
                        continue;
                    }
                    if before.contains(&root) {
                        let (origin, name) = (self.name(root), self.name(*id));
                        let span = Span {
                            file: self.f_file(),
                            lo: l.since.0,
                            hi: l.since.1,
                        };
                        let d = Diagnostic::new(
                            "E0504",
                            span,
                            format!("`{origin}` ends before `{name}`, whose end may still read it"),
                        )
                        .label(format!("`{name}` takes a reference to `{origin}` here"))
                        .note(format!(
                            "the variables of a block end from the last to the first, after line {}",
                            self.line((end.hi, end.hi))
                        ))
                        .help(format!("declare `{origin}` before `{name}`"));
                        self.push(d);
                        break;
                    }
                    seen.push(root);
                    next.push(root);
                }
            }
        }
    }

    /// A variable whose value is read: it must not have been moved.
    fn use_root(&mut self, st: &State, id: LocalId, span: Span) {
        if let Some((lo, hi, desc)) = st.moved.get(&id) {
            let n = self.name(id).to_string();
            let line = self.line((*lo, *hi));
            self.push(
                Diagnostic::new(
                    "E0503",
                    span,
                    format!("`{n}` was moved and can no longer be used"),
                )
                .label("used here, after the move")
                .note(format!("`{n}` was moved {desc} on line {line}")),
            );
        }
    }

    /// An access to a place: a change (`write`) or a read. It conflicts
    /// with a reference to the place that another variable holds and will
    /// still use.
    fn access(&mut self, st: &State, p: &Place, write: bool, span: Span, moved: bool) {
        if !self.report {
            return;
        }
        let live = &self.live_out[self.step];
        let def = self.defs[self.step];
        for (h, held) in &st.loans {
            if *h == p.root || Some(*h) == def {
                continue;
            }
            let after = BTreeSet::new();
            let next = match live.get(h) {
                Some(next) => next,
                None if self.runs_after(*h) => &after,
                None => continue,
            };
            for (_, l) in held {
                if (l.external && !self.through_caller)
                    || !l.place.overlaps(p)
                    || !(write || l.write)
                {
                    continue;
                }
                let at = next
                    .iter()
                    .find(|x| x.0 > span.lo)
                    .or_else(|| next.iter().next())
                    .copied()
                    .unwrap_or((span.lo, span.hi));
                let pn = self.place_name(p);
                let origin = self.place_name(&l.place);
                let hn = self.name(*h).to_string();
                let turn = write && self.name(p.root) == "#for";
                let d = if turn {
                    Diagnostic::new(
                        "E0501",
                        span,
                        format!("`{hn}` still refers to an item of the `for` in the next turn"),
                    )
                    .label("the next item may take its place")
                } else if write {
                    self.changed(p, span, moved)
                } else {
                    Diagnostic::new(
                        "E0501",
                        span,
                        format!("`{pn}` is read while a reference that changes it is still in use"),
                    )
                    .label(match &self.calling {
                        Some((f, _)) => format!("`{f}` reads `{pn}`"),
                        None => format!("`{pn}` is read here"),
                    })
                };
                // The hidden view a `for` over a collection walks.
                let d = if hn == "#for" {
                    let whole = self.f.locals[*h].span;
                    let root = self.name(l.place.root).to_string();
                    d.note(format!(
                        "the `for` on line {} uses `{root}` until line {}",
                        self.line((whole.lo, whole.lo)),
                        self.line((whole.hi, whole.hi))
                    ))
                } else if hn == crate::temps::NAME {
                    d.note(format!(
                        "a value with no name, made on line {}, refers to `{origin}` until its block ends",
                        self.line(l.since)
                    ))
                    .help("give it a name in a block of its own")
                } else if self.sigs.holds_group(&self.f.locals[*h].ty) {
                    let until = match at == (span.lo, span.hi) {
                        true => "after this function returns".to_string(),
                        false => format!("until line {}, at least", self.line(at)),
                    };
                    let mut d = d;
                    d.message = match (write, l.write) {
                        (true, true) => format!("`{pn}` is changed by two tasks at the same time"),
                        (true, false) => format!("`{pn}` is changed while another task reads it"),
                        _ => format!("`{pn}` is read while another task changes it"),
                    };
                    let help = match self.sigs.owns_cell(&self.f.locals[p.root].ty) {
                        true => "handing out memory changes an arena: give each task its own",
                        false => "let one task own it, and send it requests through a `Channel`",
                    };
                    d.note(format!(
                        "a task of `{hn}`, made on line {}, uses `{origin}`",
                        self.line(l.since)
                    ))
                    .note(format!("the tasks run {until}"))
                    .help(help)
                } else {
                    let what = match origin.as_str() {
                        "#for" => "the item",
                        _ => &format!("`{origin}`"),
                    };
                    d.note(format!(
                        "`{hn}` has been a reference to {what} since line {}",
                        self.line(l.since)
                    ))
                    .note(format!("`{hn}` is used again on line {}", self.line(at)))
                };
                let d = if turn {
                    d.help("copy what must last, or declare where the items come from, with `from(it.field)` in `next`")
                } else {
                    d
                };
                self.push(d);
                return;
            }
        }
    }

    /// A change made by a part of an expression (a call that received the
    /// place for writing, or a move out of it), where the part ends at `end`:
    /// it conflicts with a reference that the rest of the same step still
    /// uses, because it reads its variable later or already took it.
    fn change_within(&mut self, st: &State, p: &Place, span: Span, end: u32, moved: bool) {
        if !self.report {
            return;
        }
        let touches = |l: &Loan| !l.external && l.place.overlaps(p);
        let later = self.step_reads.iter().find(|(id, at, last)| {
            *id != p.root
                && (*last || at.lo >= end)
                && st
                    .loans
                    .get(id)
                    .is_some_and(|h| h.iter().any(|(_, l)| touches(l)))
        });
        let note = match later {
            Some((id, at, _)) if self.name(*id) != crate::temps::NAME => format!(
                "`{}`, a reference to `{}`, is used after it, on line {}",
                self.name(*id),
                self.name(p.root),
                self.line((at.lo, at.hi))
            ),
            None if !self.pending.iter().flatten().any(|(_, l)| touches(l)) => return,
            _ => "the reference was taken before it, in the same expression".to_string(),
        };
        self.push(self.changed(p, span, moved).note(note));
    }

    /// A change made through a reference by a call that receives it, or by a
    /// closure that is called: what the reference points into changes too,
    /// and nothing taken before it in the same expression may refer to that
    /// (BUG-070). What is taken after the reference was made and is used on
    /// a later line is told by `access`.
    ///
    /// A name that a pattern of the same condition gave a value to is taken
    /// before it too, and is used from there on (`head(t) is some s &&
    /// grow(&r)`, BUG-072). `end` is where the call ends.
    fn change_through(&mut self, st: &State, held: &Held, span: Span, end: u32) {
        if !self.report {
            return;
        }
        let used = |id: &LocalId| {
            self.live_out[self.step].contains_key(id)
                || self
                    .step_reads
                    .iter()
                    .any(|(x, at, last)| x == id && (*last || at.lo >= end))
        };
        let named: Vec<(LocalId, &Loan)> = self.binds[self.step]
            .iter()
            .filter(|id| used(id))
            .filter_map(|id| Some((*id, st.loans.get(id)?)))
            .flat_map(|(id, h)| h.iter().map(move |(_, l)| (id, l)))
            .collect();
        let mut found = Vec::new();
        for (_, l) in held.iter().filter(|(_, l)| l.write && !l.external) {
            // The reference itself, taken twice, is no other one.
            let taken = self.pending.iter().flatten().any(|(path, x)| {
                !x.external
                    && x.place.overlaps(&l.place)
                    && !held.contains(&(path.clone(), x.clone()))
            });
            let name = named
                .iter()
                .find(|(_, x)| {
                    !x.external
                        && x.place.overlaps(&l.place)
                        && !held.iter().any(|(_, own)| own == *x)
                })
                .map(|(id, _)| *id);
            if taken || name.is_some() {
                found.push((l.place.clone(), name));
            }
        }
        for (place, name) in found {
            let d = self.changed(&place, span, false);
            self.push(match name {
                Some(id) => d.note(format!(
                    "`{}`, a reference to `{}`, is used after it",
                    self.name(id),
                    self.name(place.root)
                )),
                None => d.note("the reference was taken before it, in the same expression"),
            });
        }
    }

    /// The first lines of the `E0501` of a place that changes.
    fn changed(&self, p: &Place, span: Span, moved: bool) -> Diagnostic {
        let what = if moved { "moved" } else { "changed" };
        let pn = self.place_name(p);
        if let Some((f, Some(unseen))) = &self.calling {
            let (label, help) = match unseen {
                Unseen::Stored => (
                    "a stored function, which the compiler cannot see",
                    "a field that keeps the function may promise `@pure`",
                ),
                Unseen::Dyn => (
                    "a function of any type, which the compiler cannot see",
                    "the interface may declare the function `@pure`",
                ),
            };
            return Diagnostic::new(
                "E0501",
                span,
                format!("`{f}` may change `{pn}` while a reference to it is still in use"),
            )
            .label(label)
            .help(help);
        }
        let d = Diagnostic::new(
            "E0501",
            span,
            format!("`{pn}` is {what} while a reference to it is still in use"),
        );
        if let Some((f, None)) = &self.calling {
            return d.label(format!("`{f}` changes `{pn}`"));
        }
        match self.ending {
            Some(id) => {
                let ends = self.name(id);
                d.label(format!(
                    "`{ends}` ends after this, and its `drop` changes `{pn}`"
                ))
            }
            None => d.label(format!("`{pn}` is {what} here")),
        }
    }

    /// Evaluates the values an expression takes one after the other, each
    /// one kept while the next ones are made.
    fn in_turn<'e>(
        &mut self,
        values: impl IntoIterator<Item = &'e TExpr>,
        st: &mut State,
        moved: Option<&str>,
    ) -> Vec<Held> {
        let first = self.pending.len();
        for v in values {
            let mut held = self.eval(v, st, moved);
            if moved.is_some() {
                self.kept_together(&held, first, v.span);
            }
            if moved.is_none() {
                held.extend(self.seen(v, st));
            }
            self.pending.push(held);
        }
        self.pending.split_off(first)
    }

    /// The parts of one value, or what a closure captures, are used in turns
    /// from now on: one of them may not change what another refers to
    /// (BUG-071). `first` is where the parts before this one begin.
    fn kept_together(&mut self, held: &Held, first: usize, span: Span) {
        if !self.report {
            return;
        }
        let before: Vec<Loan> = self.pending[first..]
            .iter()
            .flatten()
            .map(|(_, l)| l.clone())
            .collect();
        let clash = held.iter().map(|(_, l)| l).find_map(|l| {
            let other = before.iter().find(|x| {
                !x.external && !l.external && (x.write || l.write) && x.place.overlaps(&l.place)
            })?;
            Some(if l.write { l } else { other }.place.clone())
        });
        if let Some(place) = clash {
            let pn = self.place_name(&place);
            self.push(
                Diagnostic::new(
                    "E0501",
                    span,
                    format!("this value reaches `{pn}` in two ways, and one of them changes it"),
                )
                .label(format!("the second way to reach `{pn}`"))
                .help("reach it by one name only"),
            );
        }
    }

    /// What a value written or compared in its place depends on, when it is
    /// a resource: only the value itself is copied, and the block it points
    /// to is read after the next ones are made (`"{} {}", t, grow(&t)`).
    fn seen(&self, v: &TExpr, st: &State) -> Held {
        // The type writes itself: its `show` runs with the others, and reads
        // what the value refers to.
        let shown = match &v.kind {
            TExprKind::Call(_, args) if v.ty == Ty::Void => args.first(),
            TExprKind::DynCall(_, _, value, _) if v.ty == Ty::Void => Some(&**value),
            _ => None,
        };
        if let Some(TExprKind::Borrow(value)) = shown.map(|a| &a.kind) {
            let mut held = self.seen(value, st);
            held.extend(
                place_of(value)
                    .map(|p| self.held_at(st, &p))
                    .unwrap_or_default(),
            );
            return held;
        }
        if let Some(value) = shown {
            return place_of(value)
                .map(|p| self.held_at(st, &p))
                .unwrap_or_default();
        }
        if !self.sigs.is_resource(&v.ty) {
            return Held::new();
        }
        if let Some(place) = place_of(v) {
            let loan = Loan {
                place,
                write: false,
                external: false,
                part: false,
                since: (v.span.lo, v.span.hi),
            };
            return Held::from([(Vec::new(), loan)]);
        }
        let mut at = v;
        loop {
            at = match &at.kind {
                TExprKind::Field(b, _) => b,
                TExprKind::Index { base, .. } => return self.memory_of(base, st),
                _ => return Held::new(),
            };
        }
    }

    /// `E0504`: an item that lives inside its iterator is still used after
    /// the `for` that walks it.
    fn item_outlives(&mut self, holder: &str, since: (u32, u32), at: (u32, u32), end: Span) {
        let span = Span {
            file: self.f_file(),
            lo: since.0,
            hi: since.1,
        };
        self.push(
            Diagnostic::new(
                "E0504",
                span,
                format!(
                    "`{holder}` refers to an item of the `for`, whose iterator ends after line {}",
                    self.line((end.hi, end.hi))
                ),
            )
            .label(format!("`{holder}` takes a reference to the item here"))
            .note(format!(
                "`{holder}` is used again on line {}",
                self.line(at)
            ))
            .help("copy what must last"),
        );
    }

    /// The parts of a place written through a slice: the slice and the
    /// positions are read.
    fn eval_place_parts(&mut self, p: &TExpr, st: &mut State) {
        match &p.kind {
            TExprKind::Index { base, idx, .. } => {
                self.eval(base, st, None);
                let of = self.memory_of(base, st);
                self.pending.push(of);
                self.eval(idx, st, None);
                self.pending.pop();
            }
            TExprKind::Field(b, _) => self.eval_place_parts(b, st),
            _ => {
                self.eval(p, st, None);
            }
        }
    }

    /// Evaluates an expression: checks its reads and changes, records its
    /// moves (`moved` says where a moved value goes), and returns the
    /// references its value holds.
    fn eval(&mut self, e: &TExpr, st: &mut State, moved: Option<&str>) -> Held {
        if let Some(p) = place_of(e) {
            self.use_root(st, p.root, root_span(e));
            self.index_parts(e, st);
            // A copy of a `ref dyn` that changes what it points to, or of
            // an arena, borrows the place it is copied from for writing, so
            // the two copies are never used in turns.
            let reborrow = self.sigs.copy_reborrows(&e.ty);
            self.access(st, &p, reborrow, e.span, false);
            let mut h = self.held_at(st, &p);
            h.extend(self.part_of(e, &p));
            if reborrow {
                h.insert((
                    Vec::new(),
                    Loan {
                        place: p,
                        write: true,
                        external: false,
                        part: false,
                        since: (e.span.lo, e.span.hi),
                    },
                ));
            }
            return h;
        }
        match &e.kind {
            TExprKind::Move(id) => {
                self.use_root(st, *id, e.span);
                // A resource that refers to something, as a list from an
                // arena, takes its references along.
                let whole = Place {
                    root: *id,
                    path: Vec::new(),
                };
                let held = self.held_at(st, &whole);
                // The new owner may free it: a reference to it ends here.
                self.access(st, &whole, true, e.span, true);
                self.change_within(st, &whole, e.span, e.span.hi, true);
                let desc = moved.unwrap_or("away").to_string();
                st.moved.insert(*id, (e.span.lo, e.span.hi, desc));
                st.loans.remove(id);
                st.owed.retain(|(root, _)| root != id);
                held
            }
            // What the place holds leaves it with the value, and the place
            // changes: a zero is left there, which refers to nothing.
            TExprKind::Take(p) => {
                let held = self.eval(p, st, None);
                if self.sigs.is_linear(&p.ty) {
                    self.taken(st, p, e.span);
                }
                match place_of(p) {
                    Some(place) => {
                        self.access(st, &place, true, p.span, false);
                        self.change_within(st, &place, p.span, e.span.hi, false);
                        if is_whole_local(p) && !is_ref_local(self.f, place.root) {
                            st.loans.remove(&place.root);
                        }
                    }
                    // Through a slice: what it points into changes.
                    None => {
                        let into = self.view(p, st, true, e.span);
                        self.through_caller = self.storage_owners(p).is_empty();
                        for (_, l) in into {
                            self.access(st, &l.place, true, p.span, false);
                        }
                        self.through_caller = false;
                    }
                }
                held
            }
            TExprKind::Index { base, idx, .. } => {
                // An element of a slice: what the slice holds.
                let held = self.eval(base, st, None);
                self.elements(base, st, false, e.span);
                let of = self.memory_of(base, st);
                self.pending.push(of);
                self.eval(idx, st, None);
                self.pending.pop();
                if self.holds_refs(&e.ty) {
                    held.into_iter().map(|(_, l)| (Vec::new(), l)).collect()
                } else {
                    Held::new()
                }
            }
            TExprKind::Field(b, i) => {
                let held = self.eval(b, st, None);
                held.into_iter()
                    .filter_map(|(p, l)| match p.split_first() {
                        Some((f, rest)) if f == i => Some((rest.to_vec(), l)),
                        Some(_) => None,
                        None => Some((Vec::new(), l)),
                    })
                    .collect()
            }
            TExprKind::SliceOf {
                base,
                range,
                mutable,
                cut: _,
            } => {
                let held = match (&base.ty, place_of(base)) {
                    (Ty::Array(..), Some(p)) => {
                        self.use_root(st, p.root, root_span(base));
                        self.index_parts(base, st);
                        self.access(st, &p, *mutable, e.span, false);
                        let mut h = Held::new();
                        h.insert((
                            Vec::new(),
                            Loan {
                                place: p,
                                write: *mutable,
                                external: false,
                                part: false,
                                since: (e.span.lo, e.span.hi),
                            },
                        ));
                        h
                    }
                    (Ty::Array(..), None) => {
                        // An array inside an element of a slice, as
                        // `xs[0].items`: the view borrows what the slice
                        // refers to.
                        self.view(base, st, *mutable, e.span)
                    }
                    // The block a collection owns (`@release`), as the
                    // data of a list from an allocator: a view of it
                    // borrows the collection, which may free the block
                    // when it grows.
                    _ => {
                        // `split` is what gives two parts that change.
                        let own = self.sigs.fns[self.f.id].module;
                        if self.sigs.modules[own].key != "std.slice" {
                            self.elements(base, st, *mutable, e.span);
                        }
                        self.slice_storage(base, st, *mutable, e.span)
                    }
                };
                if let Some((l, h)) = range {
                    let of = self.memory_of(base, st);
                    self.pending.push(of);
                    self.eval(l, st, None);
                    self.eval(h, st, None);
                    self.pending.pop();
                }
                held
            }
            // A `dyn` made from a place to be kept, as the field of a
            // struct: a reference to the place, for writing in a `ref dyn`.
            TExprKind::ToDyn(inner) if place_of(inner).is_some() => {
                let p = place_of(inner).expect("a place");
                let write = matches!(e.ty, Ty::Dyn(_, true));
                self.use_root(st, p.root, root_span(inner));
                self.index_parts(inner, st);
                self.access(st, &p, write, e.span, false);
                let mut h = self.held_at(st, &p);
                if !write {
                    h = only_read(h);
                }
                h.insert((
                    Vec::new(),
                    Loan {
                        place: p,
                        write,
                        external: false,
                        part: false,
                        since: (e.span.lo, e.span.hi),
                    },
                ));
                h
            }
            // A `dyn` made from a place inside an element of a slice, as
            // `&xs[0]`: a reference to the memory of the slice.
            TExprKind::ToDyn(inner)
                if matches!(inner.kind, TExprKind::Field(..) | TExprKind::Index { .. }) =>
            {
                let write = matches!(e.ty, Ty::Dyn(_, true));
                self.view(inner, st, write, e.span)
                    .into_iter()
                    .map(|(_, l)| (Vec::new(), l))
                    .collect()
            }
            // A reference to one value bound or returned: a loan of the
            // place, for writing in a `ref` (Chapter 6, rule 5).
            TExprKind::Borrow(inner) if matches!(e.ty, Ty::Ref(..)) => {
                let write = matches!(e.ty, Ty::Ref(_, true));
                match place_of(inner) {
                    Some(p) => {
                        self.use_root(st, p.root, root_span(inner));
                        self.index_parts(inner, st);
                        self.access(st, &p, write, e.span, false);
                        let mut h = self.held_at(st, &p);
                        h.insert((
                            Vec::new(),
                            Loan {
                                place: p,
                                write,
                                external: false,
                                part: false,
                                since: (e.span.lo, e.span.hi),
                            },
                        ));
                        h
                    }
                    None => self
                        .view(inner, st, write, e.span)
                        .into_iter()
                        .map(|(_, mut l)| {
                            l.write = l.write && write;
                            (Vec::new(), l)
                        })
                        .collect(),
                }
            }
            TExprKind::Deref(inner) => self.eval(inner, st, moved),
            TExprKind::Borrow(inner) | TExprKind::ToDyn(inner) => {
                // A `const ref` argument outside a call's own check.
                self.eval(inner, st, None);
                Held::new()
            }
            TExprKind::FormatInto(target, print, fail) => {
                // The values are taken first, then the text changes: the
                // output goes through a buffer of its own, so the text may
                // appear among its own values (`t.format("{t}!")`).
                // Where the text itself is comes before them.
                let mut at = &**target;
                let mut of = Held::default();
                loop {
                    at = match &at.kind {
                        TExprKind::Borrow(p) | TExprKind::Field(p, _) => p,
                        TExprKind::Index { base, .. } => {
                            of.extend(self.memory_of(base, st));
                            base
                        }
                        _ => break,
                    };
                }
                // Where a reference leads stays until the text changes.
                if let Some(p) = place_of(at) {
                    of.extend(self.held_at(st, &p));
                }
                self.pending.push(of);
                self.eval(print, st, None);
                self.pending.pop();
                let mut taken = Vec::new();
                reads(print, &mut taken);
                self.step_reads
                    .retain(|(_, at, _)| !taken.iter().any(|(_, t)| t == at));
                self.eval(fail, st, None);
                let target = vec![(**target).clone()];
                self.call("format", None, &[ParamMode::Ref], &target, &Ty::Void, st)
            }
            TExprKind::DynCall(i, k, recv, args) => {
                let f = &self.sigs.table_fns(*i)[*k];
                let fname = f.name.clone();
                // A receiver kept in a place (a variable, a field) lends
                // that place as the function's `Self`: what the call gives
                // back borrows it, and a `ref Self` call changes it, so a
                // view taken through `s.store` holds against `s.store.add`.
                let (first, mode) = match place_of(recv) {
                    Some(_) => (
                        TExpr {
                            kind: TExprKind::Borrow(recv.clone()),
                            ty: recv.ty.clone(),
                            span: recv.span,
                            cval: None,
                        },
                        f.params[0].mode,
                    ),
                    None => ((**recv).clone(), ParamMode::Value),
                };
                let mut modes = vec![mode];
                modes.extend(f.params[1..].iter().map(|p| p.mode));
                let ret = f.ret.clone();
                let mut all = vec![first];
                all.extend(args.iter().cloned());
                self.does = self.of_call(e);
                let held = self.call(&fname, None, &modes, &all, &ret, st);
                if moved.is_none() {
                    self.ends(st, &e.ty, e.span);
                }
                held
            }
            // What a closure captured is what its value refers to.
            TExprKind::ToFn(inner) => {
                let (place, h) = match place_of(inner) {
                    Some(p) => {
                        self.use_root(st, p.root, root_span(inner));
                        self.index_parts(inner, st);
                        self.access(st, &p, false, e.span, false);
                        let h = self.held_at(st, &p);
                        (Some(p), h)
                    }
                    None => (None, self.view(inner, st, false, e.span)),
                };
                let mut out: Held = h.into_iter().map(|(_, l)| (Vec::new(), l)).collect();
                if let Some(place) = place {
                    out.insert((
                        Vec::new(),
                        Loan {
                            place,
                            write: false,
                            external: false,
                            part: false,
                            since: (e.span.lo, e.span.hi),
                        },
                    ));
                }
                out
            }
            // It lives as long as the program lets it: what it refers to
            // lasts as much, which only the whole program does.
            TExprKind::Keep(inner) => {
                if let Some((_, l)) = self.eval(inner, st, None).into_iter().next() {
                    let origin = self.place_name(&l.place);
                    self.push(
                        Diagnostic::new(
                            "E0504",
                            e.span,
                            format!("this closure is kept, and refers to `{origin}`"),
                        )
                        .label(format!("`{origin}` may end before it"))
                        .help("put in the brackets a copy of the data, as a `Text`, and not a reference to it"),
                    );
                }
                Held::new()
            }
            // A call reads the function, and changes it when it may be
            // called again from inside: two paths to what it captured are
            // then never used in turns.
            TExprKind::CallFn(f, args) => {
                let Some(sig) = self.sigs.callable(&f.ty).cloned() else {
                    return Held::new();
                };
                let fname = match place_of(f) {
                    Some(p) => self.place_name(&p),
                    None => match &f.kind {
                        TExprKind::Field(b, k) => match &b.ty {
                            Ty::Struct(s) => self.sigs.structs[s.0].fields[*k].name.clone(),
                            _ => "this function".into(),
                        },
                        _ => "this function".into(),
                    },
                };
                let again = self.sigs.may_reenter(&sig);
                let held = match place_of(f) {
                    Some(p) => {
                        self.use_root(st, p.root, root_span(f));
                        self.index_parts(f, st);
                        self.access(st, &p, again, f.span, false);
                        self.held_at(st, &p)
                    }
                    None => self.eval(f, st, None),
                };
                let modes: Vec<ParamMode> = sig.params.iter().map(|p| p.0).collect();
                self.pending.push(held);
                self.does = self.of_call(e);
                let given = self.call(&fname, Some(Callee::Value), &modes, args, &sig.ret, st);
                let own = self.pending.pop().unwrap_or_default();
                self.change_through(st, &own, f.span, e.span.hi);
                self.pending.push(own);
                if moved.is_none() {
                    self.ends(st, &e.ty, e.span);
                }
                let mut held = self.pending.pop().unwrap_or_default();
                if !self.holds_refs(&sig.ret) {
                    return Held::new();
                }
                let write = self.gives_write(&sig.ret);
                held = held
                    .into_iter()
                    .map(|(_, mut l)| {
                        l.write = l.write && write;
                        (Vec::new(), l)
                    })
                    .collect();
                held.extend(given);
                held
            }
            TExprKind::Call(f, args) | TExprKind::CallSwap(f, args) => {
                let info = &self.sigs.fns[*f];
                let fname = info.name.clone();
                let modes: Vec<ParamMode> = info.params.iter().map(|p| p.mode).collect();
                let ret = info.ret.clone();
                self.gone_with_call(*f, &fname, e.span);
                self.does = self.of_call(e);
                let held = self.call(&fname, Some(Callee::Fn(*f)), &modes, args, &ret, st);
                if self.sigs.of_pool(*f) && fname == "add" {
                    self.added(st, args);
                }
                if moved.is_none() {
                    self.ends(st, &e.ty, e.span);
                }
                held
            }
            TExprKind::Builtin(b, args) => {
                let (name, modes): (&str, Vec<ParamMode>) = match b {
                    Builtin::ReadLine => ("read_line", vec![ParamMode::Ref]),
                    Builtin::AskStr => ("ask_str", vec![ParamMode::Value, ParamMode::Ref]),
                    Builtin::FsOpen => ("open", vec![ParamMode::Value]),
                    Builtin::FsCreate => ("create", vec![ParamMode::Value]),
                    Builtin::FsWrite => ("write", vec![ParamMode::Ref, ParamMode::Value]),
                    Builtin::FsReadLine => ("read_line", vec![ParamMode::Ref, ParamMode::Ref]),
                    Builtin::FsRead => ("read", vec![ParamMode::Ref, ParamMode::Ref]),
                    Builtin::Hash => ("hash", vec![ParamMode::Value]),
                    Builtin::MemPad => ("pad", Vec::new()),
                    Builtin::MemPoolNumber => ("pool_number", Vec::new()),
                    Builtin::MemAsText => ("as_text", vec![ParamMode::Value]),
                    Builtin::MemTextLen => ("text_len", Vec::new()),
                    Builtin::MemTextBad => ("text_bad", Vec::new()),
                    Builtin::MemNextRune => ("next_rune", vec![ParamMode::Value, ParamMode::Ref]),
                    Builtin::MemPutRune => ("put_rune", vec![ParamMode::Ref]),
                    Builtin::MemCopy => ("copy", vec![ParamMode::Ref]),
                    Builtin::MemFind => ("find", Vec::new()),
                    Builtin::MemFindLast => ("find_last", Vec::new()),
                    Builtin::PoolPlace | Builtin::PoolHeld => ("[]", Vec::new()),
                    Builtin::RuneFrom => ("from", Vec::new()),
                    Builtin::RuneLen => ("len", Vec::new()),
                    Builtin::LanesSum(_) => ("sum", Vec::new()),
                    Builtin::MulAdd => ("mul_add", Vec::new()),
                    Builtin::MemDot(_) => ("dot", Vec::new()),
                    Builtin::ShortOf => ("of", Vec::new()),
                    Builtin::ShortValue => ("f32", Vec::new()),
                    Builtin::PackedGet => ("get", Vec::new()),
                    Builtin::PackedSet(_) => ("set", vec![ParamMode::Ref]),
                    Builtin::MemRenew => ("renew", Vec::new()),
                    Builtin::MemDiscard => ("discard", Vec::new()),
                    Builtin::MemDropEach => ("drop_each", Vec::new()),
                    Builtin::MemSlideDown => ("slide_down", Vec::new()),
                    Builtin::MemSlideUp => ("slide_up", Vec::new()),
                    Builtin::MemClearEach => ("clear_each", Vec::new()),
                    Builtin::SysAlloc => ("system_alloc", Vec::new()),
                    Builtin::SysGrow => ("system_grow", Vec::new()),
                    Builtin::SysFree => ("system_free", Vec::new()),
                    Builtin::ProgramFile => ("program_file", Vec::new()),
                    Builtin::MemAt => ("at_address", Vec::new()),
                    Builtin::MemAddress(true) => ("to", vec![ParamMode::Ref]),
                    Builtin::MemAddress(false) => ("to", vec![ParamMode::ConstRef]),
                    Builtin::Exported(_) => ("at", Vec::new()),
                    Builtin::MemTextThere => ("text_there", Vec::new()),
                    Builtin::MemPointerRead => ("read", Vec::new()),
                    Builtin::MemPointerWrite => ("write", Vec::new()),
                    Builtin::MemPointerAs => ("to", Vec::new()),
                    Builtin::Task(TaskFn::Send | TaskFn::Receive) => {
                        ("channel", vec![ParamMode::Value, ParamMode::Ref])
                    }
                    Builtin::Task(TaskFn::Failed) => {
                        ("task", vec![ParamMode::Value, ParamMode::Ref])
                    }
                    Builtin::Task(TaskFn::Select) => (
                        "select",
                        args.iter()
                            .map(|a| match (&a.kind, &a.ty) {
                                (TExprKind::Borrow(_), Ty::Ref(_, true)) => ParamMode::Ref,
                                _ => ParamMode::Value,
                            })
                            .collect(),
                    ),
                    Builtin::Task(_) => ("task", Vec::new()),
                };
                let ret = e.ty.clone();
                let held = self.call(name, None, &modes, args, &ret, st);
                match b {
                    Builtin::Task(TaskFn::Receive) => self.arrives(&args[0], &args[1], st),
                    Builtin::Task(TaskFn::Select) => {
                        for a in args.as_chunks::<3>().0 {
                            self.arrives(&a[0], &a[1], st);
                        }
                    }
                    _ => {}
                }
                held
            }
            TExprKind::InitStruct(_, fields) => {
                let mut out = Held::new();
                let values = fields.iter().map(|(_, v)| v);
                let held = self.in_turn(values, st, Some("into a struct"));
                for ((i, _), held) in fields.iter().zip(held) {
                    for (p, l) in held {
                        let mut full = vec![*i];
                        full.extend(p);
                        out.insert((full, l));
                    }
                }
                out
            }
            TExprKind::InitArray(items) => {
                let mut out = Held::new();
                for held in self.in_turn(items, st, Some("into an array")) {
                    out.extend(held.into_iter().map(|(_, l)| (Vec::new(), l)));
                }
                out
            }
            TExprKind::Len(b)
            | TExprKind::Unary(_, b, _)
            | TExprKind::Widen(b)
            | TExprKind::Convert(_, b) => {
                self.eval(b, st, None);
                Held::new()
            }
            TExprKind::Shared(_, b) => self.eval(b, st, None),
            TExprKind::ParseNum(b, _) | TExprKind::ParseRange(_, b, _) => {
                self.eval(b, st, None);
                Held::new()
            }
            TExprKind::Binary(_, a, b, _) | TExprKind::Within(a, b, _) => {
                self.in_turn([&**a, &**b], st, None);
                Held::new()
            }
            TExprKind::BitMethod(_, r, a) => {
                self.eval(r, st, None);
                for x in a {
                    self.eval(x, st, None);
                }
                Held::new()
            }
            // Every value is taken before anything is written.
            TExprKind::Print { parts, .. } => {
                self.in_turn(values_of(parts), st, None);
                Held::new()
            }
            TExprKind::Assert { cond, msg, .. } => {
                self.eval(cond, st, None);
                self.in_turn(values_of(msg), st, None);
                Held::new()
            }
            TExprKind::EnumValue(_, _, args) => {
                let mut out = Held::new();
                for held in self.in_turn(args, st, Some("into an enum")) {
                    out.extend(held.into_iter().map(|(_, l)| (Vec::new(), l)));
                }
                out
            }
            TExprKind::EnumNumber(b) | TExprKind::EnumFrom(_, b) => {
                self.eval(b, st, None);
                Held::new()
            }
            TExprKind::WrapSome(b)
            | TExprKind::WrapOk(b)
            | TExprKind::WrapErr(b)
            | TExprKind::Checked(b)
            | TExprKind::Panic(b)
            | TExprKind::TryElseBlock(b, _)
            | TExprKind::OrElseBlock(b, _) => self.eval(b, st, moved),
            TExprKind::Try(b) => self.eval(b, st, moved),
            TExprKind::Unwrap(b, _) => {
                let held = self.eval(b, st, moved);
                match &mut self.failed {
                    Some(f) => {
                        f.merge(st);
                    }
                    None => self.failed = Some(st.clone()),
                }
                held
            }
            // The second value is made only when the first one is not there.
            TExprKind::OrElse(a, b) | TExprKind::TryElse(a, b) => {
                let outer = self.failed.take();
                let mut h = self.eval(a, st, moved);
                let mut other = self.failed.clone().unwrap_or_else(|| st.clone());
                if let (Some(f), Some(o)) = (&mut self.failed, &outer) {
                    f.merge(o);
                }
                self.failed = self.failed.take().or(outer);
                h.extend(self.eval(b, &mut other, moved));
                st.merge(&other);
                h
            }
            TExprKind::Is(x, pat) => {
                let held = self.eval(x, st, None);
                let mut ids = Vec::new();
                pat.binds(&mut ids);
                for id in ids {
                    let h = held.iter().map(|(_, l)| (Vec::new(), l.clone())).collect();
                    self.store(st, id, Vec::new(), h, e.span, true);
                }
                Held::new()
            }
            _ => Held::new(),
        }
    }

    /// What a call does to the pools, and where it is.
    fn of_call(&self, e: &TExpr) -> Does {
        Does {
            set: self.given.changes.of_call(self.sigs, e),
            at: e.span,
            unseen: crate::changes::unseen(self.sigs, e),
        }
    }

    /// What `Tasks.add` stores: it lasts as long as the pool, and one that
    /// does not fit ends in the call.
    fn added(&mut self, st: &mut State, args: &[TExpr]) {
        let Some(root) = args.first().and_then(Self::dest_root) else {
            return;
        };
        for a in args.iter().skip(1) {
            let mut set = self.given.changes.of_end(self.sigs, &a.ty);
            if let (true, Ty::Struct(s)) = self.pool_root(root) {
                set.remove(s);
            }
            for (p, write) in self.pool_places(&set) {
                self.access(st, &p, write, a.span, false);
            }
        }
    }

    /// The positions inside a place expression are read.
    fn index_parts(&mut self, e: &TExpr, st: &mut State) {
        match &e.kind {
            TExprKind::Index { base, idx, .. } => {
                self.index_parts(base, st);
                self.eval(idx, st, None);
            }
            TExprKind::Field(b, _) => self.index_parts(b, st),
            // A value with no name is made here: the one of the turn before
            // ends.
            TExprKind::Stored(id, value) => {
                let held = self.eval(value, st, None);
                let whole = Place {
                    root: *id,
                    path: Vec::new(),
                };
                self.access(st, &whole, true, e.span, false);
                self.store(st, *id, Vec::new(), held, e.span, true);
                self.owe(st, *id);
            }
            _ => {}
        }
    }

    /// A call: each argument is evaluated, two arguments may not lend the
    /// same place when one of them changes it (FR-012), and the result
    /// refers to everything the reference arguments refer to (FR-016).
    /// An access to the elements of a slice that the function received: what
    /// they are belongs to the caller, and the parameter names it here as a
    /// variable names an array. A reference that another variable took from
    /// the parameter conflicts with it.
    fn elements(&mut self, slice: &TExpr, st: &State, write: bool, span: Span) {
        let Some(p) = place_of(slice).filter(|_| slice.ty.is_slice()) else {
            return;
        };
        let local = self.owned_block(slice).is_none() && !self.f.locals[p.root].global;
        if self.f.params.contains(&p.root) || local {
            self.through_caller = true;
            self.access(st, &p, write, span, false);
            self.through_caller = false;
        }
    }

    /// Whether a value of the type changes what it refers to, also through one
    /// of its fields, as a loan of a buffer does.
    fn gives_write(&self, ty: &Ty) -> bool {
        let inner = match ty {
            Ty::Opt(t) | Ty::Res(t, _) => t,
            t => t,
        };
        let mut parts = Vec::new();
        self.ref_parts(inner, &mut Vec::new(), &mut parts);
        parts.iter().any(|(_, write)| *write)
    }

    fn call(
        &mut self,
        fname: &str,
        callee: Option<Callee>,
        modes: &[ParamMode],
        args: &[TExpr],
        ret: &Ty,
        st: &mut State,
    ) -> Held {
        let Does {
            set,
            mut at,
            unseen,
        } = std::mem::take(&mut self.does);
        // What a task does is told where its work is written.
        if let [TExpr {
            kind: TExprKind::Borrow(g),
            ..
        }, .., work] = args
        {
            if self.sigs.is_task_group(&g.ty) {
                at = work.span;
            }
        }
        let mut accesses: Vec<Access> = Vec::new();
        let mut result = Held::new();
        // What each argument refers to, and the places lent for writing.
        let mut given: Vec<Held> = Vec::new();
        let mut full: Vec<Held> = Vec::new();
        // For each argument, the place it lends itself.
        let mut whole: Vec<Option<Place>> = Vec::new();
        let mut written: Vec<(usize, LocalId, Span)> = Vec::new();
        // The references that the call may change something through.
        let mut through: Vec<(Held, Span)> = Vec::new();
        let waiting = self.pending.len();
        // A function whose body `borrow` checks says with `from` what its
        // result refers to and what it stores (Chapter 18, R16). A template's
        // instance, a call through a table and the library's builtins follow
        // the cautious rule: any reference received, narrowed by type.
        let declared = match callee {
            Some(Callee::Fn(f)) => Some(f)
                .filter(|&f| self.sigs.fns[f].inst.is_none() && self.sigs.fns[f].iface.is_none()),
            _ => None,
        };
        for (k, a) in args.iter().enumerate() {
            // The place lent by `&place`, and whether the result may point
            // into it.
            let mut lent: Vec<Place> = Vec::new();
            let mode = modes.get(k).copied().unwrap_or(ParamMode::Value);
            let into = format!("into `{fname}`");
            whole.push(match &a.kind {
                TExprKind::Borrow(inner) | TExprKind::ToDyn(inner) => place_of(inner),
                _ => None,
            });
            let held = match (&a.kind, mode) {
                (TExprKind::Borrow(inner) | TExprKind::ToDyn(inner), _) => {
                    let write = mode == ParamMode::Ref;
                    match place_of(inner) {
                        Some(p) => {
                            self.use_root(st, p.root, root_span(inner));
                            self.index_parts(inner, st);
                            self.access(st, &p, write, a.span, false);
                            let shown = if write {
                                format!("&{}", self.place_name(&p))
                            } else {
                                self.place_name(&p)
                            };
                            accesses.push(Access {
                                place: p.clone(),
                                write,
                                span: a.span,
                                shown,
                                held: false,
                            });
                            let mut h = self.held_at(st, &p);
                            if !write {
                                h = only_read(h);
                            }
                            // What two tasks do to one place is for `crossing`.
                            if write && !self.sigs.holds_group(&inner.ty) {
                                for (_, l) in h.iter().filter(|(_, l)| l.write && !l.external) {
                                    accesses.push(Access {
                                        place: l.place.clone(),
                                        write,
                                        span: a.span,
                                        shown: format!("&{}", self.place_name(&p)),
                                        held: true,
                                    });
                                }
                                through.push((h.clone(), a.span));
                            }
                            // The words a `ref str` gives are of the text, and
                            // not of the variable that refers to it.
                            let narrowed = declared.is_none() || inner.ty.is_slice();
                            if narrowed && !self.sigs.can_point_into(ret, &inner.ty) {
                                lent.push(p.clone());
                            }
                            h.insert((
                                Vec::new(),
                                Loan {
                                    place: p,
                                    write,
                                    external: false,
                                    part: false,
                                    since: (a.span.lo, a.span.hi),
                                },
                            ));
                            h
                        }
                        None => {
                            // A place inside an element of a slice, as
                            // `&xs[0]`: what the slice refers to is lent.
                            let h = self.view(inner, st, write, a.span);
                            if declared.is_none() && !self.sigs.can_point_into(ret, &inner.ty) {
                                lent = self.storage_owners(inner);
                            }
                            for (_, l) in &h {
                                if l.external {
                                    continue;
                                }
                                accesses.push(Access {
                                    place: l.place.clone(),
                                    write: l.write,
                                    span: a.span,
                                    shown: "an argument".into(),
                                    held: false,
                                });
                            }
                            h
                        }
                    }
                }
                _ => {
                    let held = self.eval(a, st, Some(&into));
                    self.elements(a, st, mode == ParamMode::Ref, a.span);
                    let direct = match (&a.kind, place_of(a)) {
                        (TExprKind::SliceOf { base, mutable, .. }, _) => place_of(base)
                            .filter(|_| matches!(base.ty, Ty::Array(..)))
                            .map(|p| (p, *mutable)),
                        _ => None,
                    };
                    if let Some((p, w)) = direct {
                        let shown = if w {
                            format!("&{}", self.place_name(&p))
                        } else {
                            self.place_name(&p)
                        };
                        accesses.push(Access {
                            place: p,
                            write: w,
                            span: a.span,
                            shown,
                            held: false,
                        });
                    } else {
                        let holder = place_of(a).map(|p| self.place_name(&p));
                        for (_, l) in &held {
                            if l.external {
                                continue;
                            }
                            accesses.push(Access {
                                place: l.place.clone(),
                                write: l.write,
                                span: a.span,
                                shown: holder.clone().unwrap_or_else(|| "an argument".into()),
                                held: holder.is_some(),
                            });
                        }
                    }
                    if held.iter().any(|(_, l)| l.write) {
                        through.push((held.clone(), a.span));
                    }
                    held
                }
            };
            if mode == ParamMode::Ref {
                if let TExprKind::Borrow(_) | TExprKind::ToDyn(_) = &a.kind {
                    if let Some(root) = Self::dest_root(a) {
                        written.push((k, root, a.span));
                    }
                }
            }
            self.pending.push(held.clone());
            given.push(if self.holds_refs(&a.ty) {
                held.clone()
            } else {
                Held::new()
            });
            let refers = self.holds_refs(&a.ty) || matches!(a.kind, TExprKind::Borrow(_));
            full.push(if refers { held.clone() } else { Held::new() });
            if refers {
                // A result that cannot point into the lent place keeps only
                // what the place refers to: an element moved out of a
                // collection is its own (BUG-009).
                result.extend(
                    held.into_iter()
                        .filter(|(path, l)| !(path.is_empty() && lent.contains(&l.place))),
                );
            }
        }
        self.pending.truncate(waiting);
        // The call is what changes the places it received for writing, after
        // all its arguments are made.
        let end = args.iter().map(|a| a.span.hi).max().unwrap_or(0);
        for a in accesses.iter().filter(|a| a.write && !a.held) {
            self.change_within(st, &a.place, a.span, end, false);
        }
        for (held, span) in &through {
            self.change_through(st, held, *span, end);
        }
        for (p, write) in self.pool_places(&set) {
            self.calling = Some((fname.to_string(), unseen));
            self.access(st, &p, write, at, false);
            if write {
                self.change_within(st, &p, at, end, false);
            }
            self.calling = None;
            let lent = accesses
                .iter()
                .find(|a| a.place.overlaps(&p) && (write || a.write));
            if let Some(a) = lent {
                let pool = self.place_name(&p);
                let does = if write { "changes" } else { "reads" };
                let d = Diagnostic::new(
                    "E0501",
                    a.span,
                    format!("`{pool}` is lent to `{fname}`, which {does} it by its name"),
                )
                .label(format!("a reference into `{pool}`"))
                .help("give it the handle, or a copy of what it needs");
                self.push(d);
            }
        }
        if let Some(Callee::Fn(f)) = callee {
            let root = args.first().and_then(Self::dest_root);
            if let Some(root) = root.filter(|_| self.sigs.of_pool(f) && fname == "add") {
                for (held, a) in given.iter().zip(args).skip(1) {
                    self.stored_in_pool(root, held, a.span);
                }
            }
        }
        let received = crossing::Received {
            args,
            whole: &whole,
            given: &mut given,
            full: &mut full,
            pools: self.pool_places(&set),
            at,
        };
        self.crossing(received, callee.is_none() && fname == "select", st);
        let from = declared.and_then(|f| self.sigs.fns[f].from.clone());
        let mut origins = from.as_ref().and_then(|f| f.result.clone());
        if let (Some(Callee::Fn(f)), None) = (callee, declared) {
            if let Some(found) = self.given.origins(self.sigs, f, self.sources) {
                origins = Some(found.from.into_iter().collect());
            }
        }
        if let Some(list) = origins {
            result = Held::new();
            for (k, path) in list {
                let Some(h) = full.get(k) else { continue };
                for (p, l) in h {
                    // What a value made by a call refers to is not told
                    // apart by field: all of it but the value itself.
                    if path.is_empty() {
                        result.insert((p.clone(), l.clone()));
                    } else if whole[k].as_ref() == Some(&l.place) {
                        continue;
                    } else if path.starts_with(p)
                        || p.starts_with(&path)
                        || l.place.path.starts_with(&path)
                    {
                        result.insert((Vec::new(), l.clone()));
                    }
                }
            }
        }
        if declared.is_some() {
            // Only the stores the signature declares: the body was held to
            // them (`E0508`).
            let stores = from.map(|f| f.stores).unwrap_or_default();
            for (d, o) in stores {
                let Some(root) = args.get(d).and_then(Self::dest_root) else {
                    continue;
                };
                let kept: Held = full
                    .get(o)
                    .map(|h| h.iter().map(|(_, l)| (Vec::new(), l.clone())).collect())
                    .unwrap_or_default();
                if !kept.is_empty() {
                    self.store_into(st, root, kept, Some(args[o].span), args[d].span);
                }
            }
            written.clear();
        }
        // A function given as a value stores nothing: one that does is not a
        // value, and a closure is refused (`E0508`).
        if callee == Some(Callee::Value) {
            written.clear();
        }
        // A place lent for writing whose type can hold references may keep
        // those of the other arguments, as `list.push(&tools, tool)` keeps
        // the references of `tool` (Chapter 15).
        let mut checks: Vec<(Held, Span)> = Vec::new();
        for (k, root, sp) in written {
            if !self.holds_refs(&self.f.locals[root].ty) {
                continue;
            }
            let mut kept = Held::new();
            let place_ty = &self.f.locals[root].ty;
            for (j, h) in given.iter().enumerate() {
                if j == k || !self.sigs.can_keep(place_ty, &args[j].ty) {
                    continue;
                }
                let part: Held = h.iter().map(|(_, l)| (Vec::new(), l.clone())).collect();
                checks.push((part.clone(), args[j].span));
                kept.extend(part);
            }
            for (part, at) in checks.drain(..) {
                self.declared_store(root, &part, at);
            }
            if !kept.is_empty() {
                self.store_into(st, root, kept, None, sp);
            }
        }
        // Two arguments that lend the same place, one of them for writing.
        for j in 0..accesses.len() {
            for i in 0..j {
                let (x, y) = (&accesses[i], &accesses[j]);
                if x.span == y.span || !x.place.overlaps(&y.place) || !(x.write || y.write) {
                    continue;
                }
                // Report at the argument that does not write, or the second.
                let (at, other) = if x.write && !y.write {
                    (y, x)
                } else if y.write && !x.write {
                    (x, y)
                } else {
                    (y, x)
                };
                let pn = self.place_name(&at.place);
                let on = self.place_name(&other.place);
                let d = Diagnostic::new(
                    "E0501",
                    at.span,
                    format!("`{pn}` is changed while a reference to it is still in use"),
                )
                .label(format!(
                    "a reference to `{pn}` for {}",
                    if at.write { "writing" } else { "reading" }
                ))
                .note(format!(
                    "`{}`, in the same call, lends `{on}` for writing",
                    other.shown
                ));
                self.push(d);
            }
        }
        if !self.holds_refs(ret) {
            return Held::new();
        }
        if matches!(callee, Some(Callee::Fn(f)) if self.is_receive(f)) {
            return self.received(result);
        }
        let write = self.gives_write(ret);
        if self.sigs.holds_group(ret) {
            result.extend(crossing::pool_loans(&self.pool_places(&set), at));
        }
        // The result of a function that uses pools may refer into them.
        if !set.is_empty() {
            let known = match callee {
                Some(Callee::Fn(f)) => self.given.origins(self.sigs, f, self.sources),
                _ => None,
            };
            for (mut p, _) in self.pool_places(&set) {
                let Ty::Struct(s) = self.pool_root(p.root).1 else {
                    continue;
                };
                let may = match &known {
                    Some(o) => o.pools.contains(s),
                    None => self.sigs.can_point_into(ret, &Ty::Struct(*s)),
                };
                if may {
                    p.path.clear();
                    let since = (at.lo, at.hi);
                    let loan = Loan {
                        place: p,
                        write,
                        external: false,
                        part: false,
                        since,
                    };
                    result.insert((Vec::new(), loan));
                }
            }
        }
        let result: Held = result
            .into_iter()
            .map(|(_, mut l)| {
                l.write = l.write && write;
                (Vec::new(), l)
            })
            .collect();
        match self.sigs.is_task_group(ret) {
            true => self.made_group(result),
            false => result,
        }
    }

    /// `E0504` for a function of the library whose result would refer to the
    /// value it took: `find` on an iterator whose items are inside it.
    fn gone_with_call(&mut self, f: usize, fname: &str, at: Span) {
        let module = self.sigs.fns[f].module;
        if !crate::modules::is_std(&self.sigs.modules[module].key) {
            return;
        }
        // A `fn` value may give any part of what it receives.
        let work = self.sigs.fns[f].params.last().map(|p| &p.ty);
        if let (true, Some(Ty::Fn(work))) = (is_lock(self.sigs, f), work) {
            let into = |p: &(ParamMode, Ty)| self.sigs.can_point_into(&work.ret, &p.1);
            if work.params.iter().any(into) {
                self.push(leaves_the_lock(at));
            }
            return;
        }
        let msg = match self.given.origins(self.sigs, f, self.sources) {
            Some(o) if o.gone => {
                self.origins.gone = true;
                format!("the result of `{fname}` refers to the iterator, which ends with the call")
            }
            Some(o) if o.kept => {
                self.origins.kept = true;
                format!("`{fname}` would keep items that refer to the iterator, which ends with the call")
            }
            _ => return,
        };
        self.push(
            Diagnostic::new("E0504", at, msg)
            .label("the reference would outlive what it refers to")
            .note("an item lasts until the next call of `next`, unless `next` says `from(it.field)`")
            .help("walk through it with a `for`, and copy what must last"),
        );
    }

    /// `E0504` for a closure returned as a `fn`, which holds only the address
    /// of what it captured (Chapter 22).
    fn closure_escapes(&mut self, e: &TExpr, held: &[&(Vec<usize>, Loan)]) {
        for (_, l) in held {
            let root = &self.f.locals[l.place.root];
            if l.external || root.by_ref {
                continue;
            }
            let d = if root.name == "#closure" {
                Diagnostic::new(
                    "E0504",
                    e.span,
                    "the returned closure carries a value, and a `fn` only refers to it",
                )
                .label("what it carries ends when the function returns")
            } else {
                let origin = self.place_name(&l.place);
                Diagnostic::new(
                    "E0504",
                    e.span,
                    format!(
                        "the returned closure captures `{origin}`, which ends with the function"
                    ),
                )
                .label(format!("captures `{origin}`"))
            };
            self.push(d.help(
                "return a struct that holds the value and has a method, or a `Closure<F, N>`, with the value in brackets",
            ));
            return;
        }
    }

    /// `E0501` for a closure that gives a reference to a variable it changes:
    /// the next call would change it while the reference is in use.
    fn lent_twice(&mut self, e: &TExpr, held: &Held) {
        for (_, l) in held {
            let Some(k) = self.param_pos(l.place.root) else {
                continue;
            };
            let p = &self.sigs.fns[self.f.id].params[k];
            if !p.captured || p.mode != ParamMode::Ref || l.external && !p.ty.is_slice() {
                continue;
            }
            let origin = self.place_name(&l.place);
            self.push(
                Diagnostic::new(
                    "E0501",
                    e.span,
                    format!("this closure changes `{origin}` and gives a reference to it"),
                )
                .label(format!("refers to `{origin}`"))
                .note("the next call would change it while the reference is still in use")
                .help("copy the data, or do it in a loop"),
            );
            return;
        }
    }

    /// `E0504`: a returned value that refers to a variable of the function.
    fn escape(&mut self, e: &TExpr, held: &Held) {
        // The nearest origin first: a list from an arena over an array
        // refers to both, and the arena is the one it names.
        let mut held: Vec<_> = held.iter().collect();
        held.sort_by_key(|(_, l)| std::cmp::Reverse(l.place.root));
        // Of a closure, what it captured is told before the closure itself.
        held.sort_by_key(|(_, l)| self.name(l.place.root) == "#closure");
        if let TExprKind::ToFn(_) = e.kind {
            self.closure_escapes(e, &held);
            return;
        }
        for (path, l) in held {
            if l.external || self.is_elsewhere(&l.place) {
                continue;
            }
            let root = &self.f.locals[l.place.root];
            if root.by_ref {
                continue;
            }
            if root.name == crate::temps::NAME {
                self.push(
                    Diagnostic::new(
                        "E0504",
                        e.span,
                        "the returned value refers to a value with no name, which ends when the function returns",
                    )
                    .label("made here, only to be lent")
                    .note("the caller would get a reference to memory that no longer exists")
                    .help("return the value itself, and not a reference to it"),
                );
                return;
            }
            let origin = self.place_name(&l.place);
            let fname = self.sigs.fns[self.f.id].name.clone();
            let root_name = root.name.clone();
            let gone = "the caller would get a reference to memory that no longer exists";
            // `local`, a variable of `f` ... or `buf.data`, and `buf` is a variable of `f` ...
            let whose = if origin == root_name {
                format!("`{origin}`, a variable of `{fname}` that ends when the function returns")
            } else {
                format!("`{origin}`, and `{root_name}` is a variable of `{fname}` that ends when the function returns")
            };
            let d = if e.ty.is_slice() {
                let label = match place_of(e) {
                    Some(p) => format!("`{}` refers to `{origin}`", self.place_name(&p)),
                    None => format!("a slice of `{origin}`"),
                };
                Diagnostic::new(
                    "E0504",
                    e.span,
                    format!(
                        "the returned reference points to {whose}"
                    ),
                )
                .label(label)
                .note(gone)
                .help("let the caller own the space: take it as a `ref` parameter and return a slice of it")
            } else {
                let mut part = match (place_of(e), &e.kind) {
                    (Some(p), _) => self.place_name(&p),
                    (None, TExprKind::Move(id)) => self.f.locals[*id].name.clone(),
                    _ => "the value".into(),
                };
                let mut ty = e.ty.clone();
                for &i in path {
                    if let Ty::Struct(sid) = ty {
                        let f = &self.sigs.structs[sid.0].fields[i];
                        part += ".";
                        part += &f.name;
                        ty = f.ty.clone();
                    }
                }
                Diagnostic::new(
                    "E0504",
                    e.span,
                    format!(
                        "the returned value holds a reference to {whose}"
                    ),
                )
                .label(format!("`{part}` refers to `{origin}`"))
                .note(gone)
                .help("copy the data into the value, or let the caller own the space and take it as a `ref` parameter")
            };
            self.push(d);
            return;
        }
    }
}

/// What a call runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Callee {
    Fn(usize),
    /// A function that is a value.
    Value,
}

/// The slice whose elements a place is reached through: `xs` in `xs[0].name`.
fn sliced(e: &TExpr) -> Option<&TExpr> {
    match &e.kind {
        TExprKind::Index {
            base, len: None, ..
        } => Some(base),
        TExprKind::Field(b, _) | TExprKind::Index { base: b, .. } => sliced(b),
        _ => None,
    }
}

/// What a value lent only to be read refers to: nothing is changed through it.
fn only_read(held: Held) -> Held {
    held.into_iter()
        .map(|(path, l)| (path, Loan { write: false, ..l }))
        .collect()
}

/// A local that is a reference to one value: a pointer to a place, as a
/// `ref` parameter is, that holds the loan of that place (Chapter 6).
fn is_ref_local(f: &TFn, id: LocalId) -> bool {
    f.locals[id].by_ref && !f.params.contains(&id)
}

fn is_whole_local(e: &TExpr) -> bool {
    matches!(e.kind, TExprKind::Local(_))
}

/// The place an expression names, when it names a variable or a field or
/// element of one. A position in a slice is not a place of this function.
fn place_of(e: &TExpr) -> Option<Place> {
    match &e.kind {
        TExprKind::Local(id) | TExprKind::Stored(id, _) => Some(Place {
            root: *id,
            path: Vec::new(),
        }),
        TExprKind::Field(b, i) => {
            let mut p = place_of(b)?;
            p.path.push(*i);
            Some(p)
        }
        TExprKind::Index {
            base, len: Some(_), ..
        } => place_of(base),
        // What a field refers to is reached only through the field, as if it
        // were in it (ADR-0071).
        TExprKind::Deref(b) if matches!(b.kind, TExprKind::Field(..)) => place_of(b),
        _ => None,
    }
}

fn root_span(e: &TExpr) -> Span {
    match &e.kind {
        TExprKind::Field(b, _) | TExprKind::Index { base: b, .. } => root_span(b),
        TExprKind::Deref(b) if matches!(b.kind, TExprKind::Field(..)) => root_span(b),
        _ => e.span,
    }
}

/// The span of a statement, where a block that ends with it ends.
fn stmt_span(s: &TStmt) -> Option<Span> {
    match s {
        TStmt::Let(_, _, sp)
        | TStmt::Assign(_, _, _, sp)
        | TStmt::Expr(_, sp)
        | TStmt::Discard(_, sp)
        | TStmt::If(_, _, _, sp)
        | TStmt::While(_, _, sp)
        | TStmt::Break(sp)
        | TStmt::Continue(sp)
        | TStmt::Return(_, sp)
        | TStmt::Defer(_, sp)
        | TStmt::Hold(_, sp)
        | TStmt::Block(_, sp) => Some(*sp),
        TStmt::For { span, .. } | TStmt::ForEach { span, .. } | TStmt::Switch { span, .. } => {
            Some(*span)
        }
    }
}
