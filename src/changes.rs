//! What each function does to the pools of the program (Chapter 24): which
//! ones it reads, of which ones it changes the values (`edits`), and of
//! which ones it changes who is there, adding or removing (`changes`). A
//! function does what the ones it calls do, and the end of a value is a call
//! of its `drop`, so the sets are found over the graph of calls until none
//! grows. `borrow` reads them: a call is an access to each pool of its set.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::ast::ParamMode;
use crate::pools::{CLEAR, VALUES};
use crate::sigs::Sigs;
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
enum Runs {
    Fn(usize),
    /// A function known only when the program runs.
    Unknown,
    Nothing,
}

impl Changes {
    pub fn find(sigs: &Sigs, fns: &[TFn]) -> Changes {
        let pools = sigs.structs.iter().enumerate().filter(|(_, s)| s.pool);
        let mut out = Changes {
            all: pools.map(|(i, _)| StructId(i)).collect(),
            fns: HashMap::new(),
        };
        if out.all.is_empty() {
            return out;
        }
        let mut callers: HashMap<usize, Vec<usize>> = HashMap::new();
        for f in fns {
            let mut found = Found::default();
            found.function(sigs, f);
            if found.unknown {
                join(&mut found.set, &out.unknown());
            }
            for g in found.calls {
                callers.entry(g).or_default().push(f.id);
            }
            out.fns.insert(f.id, found.set);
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

    pub fn of(&self, f: usize) -> Set {
        self.fns.get(&f).cloned().unwrap_or_default()
    }

    /// What a call does to the pools.
    pub fn of_call(&self, sigs: &Sigs, e: &TExpr) -> Set {
        if self.none() {
            return Set::new();
        }
        match runs(sigs, e) {
            Runs::Fn(f) => self.of(f),
            Runs::Unknown => self.unknown(),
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
        if found.unknown {
            join(&mut out, &self.unknown());
        }
        out
    }
}

fn runs(sigs: &Sigs, e: &TExpr) -> Runs {
    match &e.kind {
        // The function a bound asks of a `T`: the template is checked before
        // it is known.
        TExprKind::Call(f, _) | TExprKind::CallSwap(f, _) => match sigs.fns[*f].iface {
            Some(i) if !std_iface(sigs, i) => Runs::Unknown,
            _ => Runs::Fn(*f),
        },
        TExprKind::DynCall(i, ..) if std_iface(sigs, *i) => Runs::Nothing,
        TExprKind::DynCall(..) => Runs::Unknown,
        TExprKind::CallFn(f, _) => match &f.ty {
            Ty::Struct(s) => match &sigs.structs[s.0].closure {
                Some(c) => Runs::Fn(c.f),
                None => Runs::Unknown,
            },
            _ => Runs::Unknown,
        },
        _ => Runs::Nothing,
    }
}

/// An interface of `std.mem`, whose functions give and take memory.
fn std_iface(sigs: &Sigs, i: usize) -> bool {
    let module = sigs.ifaces[i].module;
    module.is_some_and(|m| crate::modules::is_std(&sigs.modules[m].key))
}

/// What one function does itself, and the functions it runs.
#[derive(Default)]
struct Found {
    set: Set,
    calls: HashSet<usize>,
    unknown: bool,
}

impl Found {
    fn function(&mut self, sigs: &Sigs, f: &TFn) {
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
    fn ends(&mut self, sigs: &Sigs, ty: &Ty) {
        for part in sigs.owned_parts(ty) {
            match &part {
                Ty::Struct(s) if sigs.structs[s.0].drops => {
                    self.calls.extend(sigs.structs[s.0].fns.get("drop"));
                }
                // What a closure of a `Closure<F, N>` carries.
                Ty::Struct(s) if sigs.structs[s.0].kept.is_some() => self.unknown = true,
                Ty::Param(..) if sigs.is_resource(&part) => self.unknown = true,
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
                TExprKind::Local(id) if f.locals[*id].pool => {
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
            Runs::Nothing => {}
        }
        match &e.kind {
            TExprKind::Local(id) if f.locals[*id].pool => {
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
