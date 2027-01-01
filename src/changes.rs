//! What each function does to the pools of the program (Chapter 24): which
//! ones it reads, of which ones it changes the values (`edits`), and of
//! which ones it changes who is there, adding or removing (`changes`). A
//! function does what the ones it calls do, and the end of a value is a call
//! of its `drop`, so the sets are found over the graph of calls until none
//! grows. `borrow` reads them: a call is an access to each pool of its set.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::ast::ParamMode;
use crate::diag::{Diagnostic, Diags};
use crate::locks::Locks;
use crate::pools::{CLEAR, VALUES};
use crate::sigs::{ConstVal, Sigs};
use crate::span::Span;
use crate::tast::*;
use crate::types::{StructId, Ty};

/// What is done to a pool, each level with the ones before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Reads,
    Edits,
    Changes,
}

pub type Set = BTreeMap<StructId, Level>;

/// The sets of the functions of a program that has pools.
#[derive(Default)]
pub struct Changes {
    /// Every pool of the program: what a function no one knows may change.
    all: Vec<StructId>,
    fns: HashMap<usize, Set>,
    /// What the ends of values inside each function do, a part of the above.
    ends: HashMap<usize, Set>,
}

fn join(into: &mut Set, from: &Set) -> bool {
    let mut grew = false;
    for (pool, level) in from {
        let old = into.get(pool).copied();
        if old.is_none_or(|o| o < *level) {
            into.insert(*pool, *level);
            grew = true;
        }
    }
    grew
}

/// What a call may run, besides what its arguments do.
pub enum Runs {
    Fn(usize),
    /// A function known only when the program runs.
    Unknown,
    /// One like that, which promises to change only these pools.
    Promised(Vec<StructId>),
    Nothing,
}

impl Changes {
    pub fn find(sigs: &Sigs, fns: &[TFn]) -> Changes {
        let pools = sigs.structs.iter().enumerate().filter(|(_, s)| s.pool);
        let mut out = Changes {
            all: pools.map(|(i, _)| StructId(i)).collect(),
            fns: HashMap::new(),
            ends: HashMap::new(),
        };
        if out.all.is_empty() {
            return out;
        }
        let mut ended = Vec::new();
        let mut callers: HashMap<usize, Vec<usize>> = HashMap::new();
        for f in fns {
            let mut found = Found::default();
            found.function(sigs, f);
            if found.unknown || found.end_unknown {
                join(&mut found.set, &out.unknown());
            }
            for pools in &found.promised {
                join(&mut found.set, &out.promised(pools));
            }
            for g in found.calls.into_iter().chain(found.started) {
                callers.entry(g).or_default().push(f.id);
            }
            out.fns.insert(f.id, found.set);
            ended.push((f.id, found.ended, found.end_unknown));
        }
        // C may call back any function that the program gives it.
        for f in sigs.exported() {
            let of_c = sigs.fns.all().filter(|(_, g)| g.c.is_some());
            callers.entry(f).or_default().extend(of_c.map(|(g, _)| g));
        }
        let mut work: Vec<usize> = fns.iter().map(|f| f.id).collect();
        while let Some(g) = work.pop() {
            let set = out.fns.get(&g).cloned().unwrap_or_default();
            if set.is_empty() {
                continue;
            }
            for f in callers.get(&g).into_iter().flatten() {
                if join(out.fns.entry(*f).or_default(), &set) {
                    work.push(*f);
                }
            }
        }
        for (f, drops, unknown) in ended {
            let mut set = if unknown { out.unknown() } else { Set::new() };
            for g in drops {
                join(&mut set, &out.of(g));
            }
            out.ends.insert(f, set);
        }
        out
    }

    pub fn none(&self) -> bool {
        self.all.is_empty()
    }

    /// Every pool, changed: what a function known only when the program runs
    /// may do.
    fn unknown(&self) -> Set {
        self.all.iter().map(|p| (*p, Level::Changes)).collect()
    }

    /// Every pool read, and the ones of a promise changed.
    fn promised(&self, pools: &[StructId]) -> Set {
        let level = |p| match pools.contains(p) {
            true => Level::Changes,
            false => Level::Reads,
        };
        self.all.iter().map(|p| (*p, level(p))).collect()
    }

    pub fn of(&self, f: usize) -> Set {
        self.fns.get(&f).cloned().unwrap_or_default()
    }

    /// What the values that end inside a function do to the pools.
    pub fn of_ends(&self, f: usize) -> Set {
        self.ends.get(&f).cloned().unwrap_or_default()
    }

    /// What a call does to the pools.
    pub fn of_call(&self, sigs: &Sigs, e: &TExpr) -> Set {
        if self.none() {
            return Set::new();
        }
        match runs(sigs, e) {
            Runs::Fn(f) => self.of(f),
            Runs::Unknown => self.unknown(),
            Runs::Promised(pools) => self.promised(&pools),
            Runs::Nothing => Set::new(),
        }
    }

    /// What the end of a value of the type does to the pools.
    pub fn of_end(&self, sigs: &Sigs, ty: &Ty) -> Set {
        let mut out = Set::new();
        if self.none() {
            return out;
        }
        let mut found = Found::default();
        found.ends(sigs, ty);
        for f in found.calls {
            join(&mut out, &self.of(f));
        }
        if found.unknown || found.end_unknown {
            join(&mut out, &self.unknown());
        }
        out
    }
}

pub fn runs(sigs: &Sigs, e: &TExpr) -> Runs {
    let promised = |p: Option<Vec<StructId>>| p.map_or(Runs::Unknown, Runs::Promised);
    match &e.kind {
        // The function a bound asks of a `T`: the template is checked before
        // it is known.
        TExprKind::Call(f, _) | TExprKind::CallSwap(f, _) => match sigs.fns[*f].iface {
            Some(i) if !std_iface(sigs, i) => {
                let name = &sigs.fns[*f].name;
                let asked = sigs.iface_fns(i).iter().find(|x| x.name == *name);
                promised(asked.and_then(|x| x.promise.clone()))
            }
            _ => Runs::Fn(*f),
        },
        TExprKind::DynCall(i, ..) if std_iface(sigs, *i) => Runs::Nothing,
        TExprKind::DynCall(i, k, ..) => promised(sigs.table_fns(*i)[*k].promise.clone()),
        TExprKind::CallFn(f, _) => {
            if let Ty::Struct(s) = &f.ty {
                if let Some(c) = &sigs.structs[s.0].closure {
                    return Runs::Fn(c.f);
                }
            }
            promised(field_promise(sigs, f).map(|(_, p)| p.to_vec()))
        }
        _ => Runs::Nothing,
    }
}

/// Why nobody knows what a call runs, and nothing was promised.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unseen {
    /// A function kept as a value.
    Stored,
    /// A function of an interface, on a `dyn` or a `T`.
    Dyn,
}

pub fn unseen(sigs: &Sigs, e: &TExpr) -> Option<Unseen> {
    match (runs(sigs, e), &e.kind) {
        (Runs::Unknown, TExprKind::CallFn(..)) => Some(Unseen::Stored),
        (Runs::Unknown, _) => Some(Unseen::Dyn),
        _ => None,
    }
}

/// A field and the pools that the function it keeps may change.
type Promise<'a> = (&'a str, &'a [StructId]);

/// The name and the promise of the field an expression names.
fn field_promise<'a>(sigs: &'a Sigs, e: &TExpr) -> Option<Promise<'a>> {
    let TExprKind::Field(b, k) = &e.kind else {
        return None;
    };
    let Ty::Struct(s) = &b.ty else { return None };
    let field = &sigs.structs[s.0].fields[*k];
    Some((&field.name, field.promise.as_deref()?))
}

/// Whether a variable of a function stands for a pool.
fn stands_for_pool(f: &TFn, id: usize) -> bool {
    let l = &f.locals[id];
    l.pool && !l.global
}

/// An interface of `std.mem`, whose functions give and take memory.
fn std_iface(sigs: &Sigs, i: usize) -> bool {
    let module = sigs.ifaces[i].module;
    module.is_some_and(|m| crate::modules::is_std(&sigs.modules[m].key))
}

/// What one function does itself, and the functions it runs.
#[derive(Default)]
pub struct Found {
    set: Set,
    pub calls: HashSet<usize>,
    unknown: bool,
    promised: Vec<Vec<StructId>>,
    /// The functions that a task made here runs, on a stack of its own.
    pub started: HashSet<usize>,
    /// The `drop` functions among `calls` that run where a value ends.
    pub ended: HashSet<usize>,
    pub end_unknown: bool,
}

impl Found {
    pub fn function(&mut self, sigs: &Sigs, f: &TFn) {
        // The library puts a value in a place that has none and takes it out
        // of one: it ends where the program receives it.
        let ends = !sigs.of_pool(f.id) || sigs.fns[f.id].name == CLEAR;
        if ends {
            for l in f.locals.iter().filter(|l| !l.by_ref) {
                self.ends(sigs, &l.ty);
            }
        }
        self.assigned(sigs, f, &f.body, ends);
        each_expr(&f.body, &mut |e| self.expr(sigs, f, e, ends));
    }

    /// The end of a value: the `drop` of each part of it.
    pub fn ends(&mut self, sigs: &Sigs, ty: &Ty) {
        for part in sigs.owned_parts(ty) {
            match &part {
                Ty::Struct(s) if sigs.structs[s.0].drops => {
                    self.calls.extend(sigs.structs[s.0].fns.get("drop"));
                    self.ended.extend(sigs.structs[s.0].fns.get("drop"));
                }
                // What a closure of a `Closure<F, N>` carries.
                Ty::Struct(s) if sigs.structs[s.0].kept.is_some() => self.end_unknown = true,
                Ty::Param(..) if sigs.is_resource(&part) => self.end_unknown = true,
                _ => {}
            }
        }
    }

    /// The functions a `==`, a hash or a format runs for the parts of a value.
    fn parts(&mut self, sigs: &Sigs, ty: &Ty, name: &str) {
        for part in sigs.owned_parts(ty) {
            if matches!(part, Ty::Struct(_) | Ty::Enum(_)) {
                self.calls.extend(sigs.method_of(&part, name));
            }
        }
    }

    fn assigned(&mut self, sigs: &Sigs, f: &TFn, stmts: &[TStmt], ends: bool) {
        for s in stmts {
            match s {
                TStmt::Assign(p, op, ..) => {
                    self.writes(sigs, f, p);
                    if op.is_none() && ends {
                        self.ends(sigs, &p.ty);
                    }
                }
                TStmt::If(_, a, b, _) => {
                    self.assigned(sigs, f, a, ends);
                    self.assigned(sigs, f, b, ends);
                }
                TStmt::While(_, b, _)
                | TStmt::For { body: b, .. }
                | TStmt::ForEach { body: b, .. }
                | TStmt::Block(b, _) => self.assigned(sigs, f, b, ends),
                TStmt::Defer(s, _) => self.assigned(sigs, f, std::slice::from_ref(s), ends),
                TStmt::Switch { cases, .. } => {
                    cases
                        .iter()
                        .for_each(|c| self.assigned(sigs, f, &c.body, ends));
                }
                _ => {}
            }
        }
    }

    /// A place that changes: in a pool, one of its values or the pool.
    fn writes(&mut self, sigs: &Sigs, f: &TFn, p: &TExpr) {
        let mut at = p;
        let mut first = None;
        loop {
            match &at.kind {
                TExprKind::Field(b, k) => {
                    first = Some(*k);
                    at = b;
                }
                TExprKind::Index { base, .. } | TExprKind::SliceOf { base, .. } => at = base,
                TExprKind::Borrow(b) | TExprKind::ToDyn(b) => at = b,
                TExprKind::Local(id) if stands_for_pool(f, *id) => {
                    let Ty::Struct(s) = &at.ty else { return };
                    let field = first.map(|k| sigs.structs[s.0].fields[k].name.as_str());
                    let level = match field {
                        Some(VALUES) => Level::Edits,
                        _ => Level::Changes,
                    };
                    join(&mut self.set, &Set::from([(*s, level)]));
                    return;
                }
                _ => return,
            }
        }
    }

    fn expr(&mut self, sigs: &Sigs, f: &TFn, e: &TExpr, ends: bool) {
        match runs(sigs, e) {
            Runs::Fn(g) => {
                self.calls.insert(g);
            }
            Runs::Unknown => self.unknown = true,
            Runs::Promised(pools) => self.promised.push(pools),
            Runs::Nothing => {}
        }
        match &e.kind {
            TExprKind::Local(id) if stands_for_pool(f, *id) => {
                if let Ty::Struct(s) = &e.ty {
                    join(&mut self.set, &Set::from([(*s, Level::Reads)]));
                }
            }
            TExprKind::Call(g, args) | TExprKind::CallSwap(g, args) => {
                let params = &sigs.fns[*g].params;
                for (a, p) in args.iter().zip(params) {
                    if p.mode == ParamMode::Ref {
                        self.writes(sigs, f, a);
                    }
                }
                // A value that does not fit in a pool ends there.
                if sigs.of_pool(*g) {
                    args.iter().skip(1).for_each(|a| self.ends(sigs, &a.ty));
                }
            }
            // The modes of the others are in many places: what they are lent
            // counts as changed.
            TExprKind::Builtin(_, args) | TExprKind::CallFn(_, args) => {
                for a in args
                    .iter()
                    .filter(|a| matches!(a.kind, TExprKind::Borrow(_)))
                {
                    self.writes(sigs, f, a);
                }
            }
            TExprKind::DynCall(_, _, recv, args) => {
                for a in args.iter().chain([&**recv]) {
                    if matches!(a.kind, TExprKind::Borrow(_)) {
                        self.writes(sigs, f, a);
                    }
                }
            }
            TExprKind::FormatInto(t, ..) | TExprKind::Take(t) => self.writes(sigs, f, t),
            TExprKind::Borrow(b) if matches!(e.ty, Ty::Ref(_, true)) => self.writes(sigs, f, b),
            TExprKind::ToDyn(b) if matches!(e.ty, Ty::Dyn(_, true)) => self.writes(sigs, f, b),
            TExprKind::SliceOf {
                base,
                mutable: true,
                ..
            } => self.writes(sigs, f, base),
            TExprKind::Binary(crate::ast::BinOp::Eq | crate::ast::BinOp::Ne, a, ..) => {
                self.parts(sigs, &a.ty, "eq");
            }
            TExprKind::Print { parts, .. } => {
                for p in parts {
                    if let FmtPart::Value(v, _) = p {
                        self.parts(sigs, &v.ty, "show");
                    }
                }
            }
            _ => {}
        }
        // The task runs beside who made it, which answers for what it does.
        if let TExprKind::Builtin(Builtin::Task(TaskFn::Start), args) = &e.kind {
            match crate::check::work_of(sigs, &args[1].ty) {
                Some(g) => self.started.extend([g]),
                None => self.unknown = true,
            }
        }
        // And so does the handler of an interrupt.
        if let TExprKind::Builtin(Builtin::Task(TaskFn::Interrupt), args) = &e.kind {
            match crate::check::handler_of(sigs, &args[1].ty) {
                Some(g) => self.started.extend([g]),
                None => self.unknown = true,
            }
        }
        if let TExprKind::Builtin(Builtin::Hash, args) = &e.kind {
            args.iter().for_each(|a| self.parts(sigs, &a.ty, "hash"));
        }
        // A value made by a call ends where nothing keeps it, and the
        // library ends the elements it is given.
        let made = matches!(
            e.kind,
            TExprKind::Call(..)
                | TExprKind::CallFn(..)
                | TExprKind::DynCall(..)
                | TExprKind::Take(_)
        );
        if made && ends {
            self.ends(sigs, &e.ty);
        }
        if let TExprKind::Builtin(
            Builtin::MemDropEach | Builtin::MemClearEach | Builtin::MemDiscard,
            args,
        ) = &e.kind
        {
            for a in args {
                if let Ty::Slice(t, _) = &a.ty {
                    self.ends(sigs, t);
                }
            }
        }
    }
}

/// What each function does to pools and to locks, by the place of its name:
/// lines as `changes Tasks`, `edits Later`, `locks total` and `may wait`, as
/// `grizzly doc` and the editor show them.
pub type Notes = HashMap<Span, String>;

thread_local! {
    static KEPT: std::cell::RefCell<Notes> = Default::default();
}

/// Keeps the notes of a check for `grizzly doc`.
pub fn keep(notes: Notes) {
    KEPT.with(|k| k.replace(notes));
}

/// The notes of the check that just ran.
pub fn take_kept() -> Notes {
    KEPT.with(|k| k.take())
}

pub fn notes(sigs: &Sigs, fns: &[TFn]) -> Notes {
    let (changes, locks) = (Changes::find(sigs, fns), Locks::find(sigs, fns));
    let mut sets: HashMap<Span, Set> = HashMap::new();
    if changes.none() && locks.none() {
        return Notes::new();
    }
    // The versions of a template are one function for who reads it.
    for f in fns.iter().filter(|f| !sigs.of_pool(f.id)) {
        join(
            sets.entry(sigs.fns[f.id].span).or_default(),
            &changes.of(f.id),
        );
    }
    let written = |module: usize, set: &Set| {
        let names = |level: Level| -> Vec<String> {
            set.iter()
                .filter(|(_, l)| **l == level)
                .map(|(p, _)| {
                    let info = &sigs.structs[p.0];
                    match info.module == module {
                        true => info.name.clone(),
                        false => {
                            let key = &sigs.modules[info.module].key;
                            format!("{}.{}", key.rsplit('.').next().unwrap_or(key), info.name)
                        }
                    }
                })
                .collect()
        };
        let mut lines = Vec::new();
        for (word, level) in [("changes", Level::Changes), ("edits", Level::Edits)] {
            let names = names(level);
            if !names.is_empty() {
                lines.push(format!("{word} {}", names.join(", ")));
            }
        }
        lines.join("\n")
    };
    let mut out = Notes::new();
    for f in fns {
        let info = &sigs.fns[f.id];
        if let Some(set) = sets.remove(&info.span) {
            let mut text = written(info.module, &set);
            for line in locks.lines(sigs, f.id) {
                if !text.is_empty() {
                    text.push('\n');
                }
                text += &line;
            }
            if !text.is_empty() {
                out.insert(info.span, text);
            }
        }
    }
    out
}

/// `E0205` and `E0704`: a function that does not keep the promise of the
/// field it goes to, or of the interface that asks for it.
pub fn broken(sigs: &Sigs, fns: &[TFn], changes: &Changes, locks: &Locks) -> Diags {
    let mut diags = Diags::default();
    if changes.none() && locks.none() {
        return diags;
    }
    let made = Made { changes, locks };
    for f in fns {
        let mut stored = |field: Promise, v: &TExpr| {
            if let Some(d) = not_kept(sigs, &made, field, v) {
                diags.push(d);
            }
        };
        let assigned = |list: &[TStmt], stored: &mut dyn FnMut(Promise, &TExpr)| {
            for_each_store(list, &mut |p, v| {
                if let Some(field) = field_promise(sigs, p) {
                    stored(field, v);
                }
            });
        };
        assigned(&f.body, &mut stored);
        each_expr(&f.body, &mut |e| match &e.kind {
            TExprKind::OrElseBlock(_, body) | TExprKind::TryElseBlock(_, body) => {
                assigned(body, &mut stored);
            }
            TExprKind::InitStruct(s, values) => {
                for (k, v) in values {
                    let field = &sigs.structs[s.0].fields[*k];
                    if let Some(p) = &field.promise {
                        stored((&field.name, p), v);
                    }
                }
            }
            // What a `ref` to the field may keep there is not known.
            TExprKind::Call(g, args) | TExprKind::CallSwap(g, args) => {
                for (a, p) in args.iter().zip(&sigs.fns[*g].params) {
                    if let (ParamMode::Ref, TExprKind::Borrow(b)) = (p.mode, &a.kind) {
                        if let Some(field) = field_promise(sigs, b) {
                            stored(field, a);
                        }
                    }
                }
            }
            TExprKind::CallFn(_, args) | TExprKind::DynCall(_, _, _, args) => {
                for a in args {
                    if let TExprKind::Borrow(b) = &a.kind {
                        if let Some(field) = field_promise(sigs, b) {
                            stored(field, a);
                        }
                    }
                }
            }
            TExprKind::Borrow(b) if matches!(e.ty, Ty::Ref(_, true)) => {
                if let Some(field) = field_promise(sigs, b) {
                    stored(field, e);
                }
            }
            _ => {}
        });
    }
    for c in &sigs.consts {
        in_const(sigs, &made, &c.ty, &c.value, c.span, &mut diags);
    }
    for (ty, iface) in implemented(sigs) {
        for asked in sigs.table_fns(iface) {
            let Some(promise) = &asked.promise else {
                continue;
            };
            let Some(f) = sigs.table_fn(&ty, iface, asked) else {
                continue;
            };
            if let Some(does) = made.breaks(sigs, f, promise) {
                let name = &asked.name;
                diags.push(
                    Diagnostic::new(
                        "E0704",
                        sigs.fns[f].span,
                        format!(
                            "`{name}` is {} in `{}`, and this one {does}",
                            shown(sigs, promise),
                            sigs.ifaces[iface].name
                        ),
                    )
                    .label("does more than the promise"),
                );
            }
        }
    }
    diags
}

/// Each type of the program with each interface it declares.
pub fn implemented(sigs: &Sigs) -> Vec<(Ty, usize)> {
    let mut out: Vec<(Ty, usize)> = Vec::new();
    for (i, s) in sigs.structs.iter().enumerate() {
        out.extend(s.ifaces.iter().map(|d| (Ty::Struct(StructId(i)), d.iface)));
    }
    out.extend(sigs.extends.iter().map(|x| (x.ty.clone(), x.iface)));
    out
}

/// The first pool that a set changes, its values included, and a promise
/// leaves out.
fn more_than(set: &Set, promise: &[StructId]) -> Option<StructId> {
    set.iter()
        .find(|(p, level)| **level > Level::Reads && !promise.contains(p))
        .map(|(p, _)| *p)
}

/// A promise as the program writes it.
fn shown(sigs: &Sigs, promise: &[StructId]) -> String {
    if promise.is_empty() {
        return "`@pure`".into();
    }
    let names: Vec<&str> = promise
        .iter()
        .map(|p| sigs.structs[p.0].name.as_str())
        .collect();
    format!("`@changes({})`", names.join(", "))
}

/// What the functions of the program were found to do.
struct Made<'a> {
    changes: &'a Changes,
    locks: &'a Locks,
}

impl Made<'_> {
    /// What a function does that the promise leaves out.
    fn breaks(&self, sigs: &Sigs, f: usize, promise: &[StructId]) -> Option<String> {
        if let Some(pool) = more_than(&self.changes.of(f), promise) {
            let name = &sigs.structs[pool.0].name;
            return Some(format!("changes the pool `{name}`"));
        }
        // `@changes` says nothing of locks.
        promise.is_empty().then(|| self.locks.impure(f)).flatten()
    }
}

fn not_kept(sigs: &Sigs, made: &Made, (field, promise): Promise, v: &TExpr) -> Option<Diagnostic> {
    let says = shown(sigs, promise);
    let given = match &v.kind {
        TExprKind::Zero => return None,
        TExprKind::ToFn(x) | TExprKind::Keep(x) => match &x.ty {
            Ty::Struct(s) => sigs.structs[s.0].closure.as_ref().map(|c| c.f),
            _ => None,
        },
        // The function of a field that promises the same, or less.
        TExprKind::Field(..) => {
            let (_, other) = field_promise(sigs, v).unwrap_or(("", &[]));
            if field_promise(sigs, v).is_some() && other.iter().all(|p| promise.contains(p)) {
                return None;
            }
            None
        }
        _ => None,
    };
    let Some(f) = given else {
        return Some(
            Diagnostic::new(
                "E0205",
                v.span,
                format!("`{field}` is {says}, and what this function changes is not known"),
            )
            .label("a function that the compiler cannot see")
            .help("give the name of a function or a closure, or a field with the same promise"),
        );
    };
    let does = made.breaks(sigs, f, promise)?;
    Some(
        Diagnostic::new(
            "E0205",
            v.span,
            format!("`{field}` is {says}, and this function {does}"),
        )
        .label("does more than the promise"),
    )
}

/// The functions kept in the value of a constant.
fn in_const(sigs: &Sigs, made: &Made, ty: &Ty, value: &ConstVal, span: Span, diags: &mut Diags) {
    match (ty, value) {
        (Ty::Struct(s), ConstVal::Struct(values)) => {
            for (field, v) in sigs.structs[s.0].fields.iter().zip(values) {
                let Some(v) = v else { continue };
                if let (Some(promise), ConstVal::Fn(id)) = (&field.promise, v) {
                    // The struct a function is as a value.
                    let Some(c) = &sigs.structs[*id].closure else {
                        continue;
                    };
                    let f = &c.f;
                    if let Some(does) = made.breaks(sigs, *f, promise) {
                        let says = shown(sigs, promise);
                        let message = format!(
                            "`{}` is {says}, and `{}` {does}",
                            field.name, sigs.fns[*f].name
                        );
                        diags.push(
                            Diagnostic::new("E0205", span, message)
                                .label("does more than the promise"),
                        );
                    }
                }
                in_const(sigs, made, &field.ty, v, span, diags);
            }
        }
        _ => value.each_with(sigs, ty, &mut |t, v| {
            in_const(sigs, made, t, v, span, diags);
        }),
    }
}

/// Every assignment of a value to a place, inside any statement.
fn for_each_store(stmts: &[TStmt], f: &mut dyn FnMut(&TExpr, &TExpr)) {
    for s in stmts {
        match s {
            TStmt::Assign(p, None, v, _) => f(p, v),
            TStmt::If(_, a, b, _) => {
                for_each_store(a, f);
                for_each_store(b, f);
            }
            TStmt::While(_, b, _)
            | TStmt::For { body: b, .. }
            | TStmt::ForEach { body: b, .. }
            | TStmt::Block(b, _) => for_each_store(b, f),
            TStmt::Defer(s, _) => for_each_store(std::slice::from_ref(s), f),
            TStmt::Switch { cases, .. } => {
                cases.iter().for_each(|c| for_each_store(&c.body, f));
            }
            _ => {}
        }
    }
}
