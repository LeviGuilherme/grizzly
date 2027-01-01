//! Which functions may reach themselves (Chapter 26): the stack of a task is
//! the deepest path of its calls, and a turn in the calls has no deepest path.
//! A call through a `fn` or a `dyn` may run every function that the program
//! puts there.
//!
//! In a group of `task.group_in` a task with no size is `E0512`. The sizes
//! themselves come later, from the C compiler (`stacks`).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::changes::Found;
use crate::check::work_of;
use crate::diag::{Diagnostic, Diags};
use crate::modules::Target;
use crate::sigs::{ConstVal, Sigs};
use crate::span::{SourceMap, Span};
use crate::tast::*;
use crate::types::{StructId, Ty};

/// The largest stack a program can declare: the one that grows.
pub const LARGEST: i128 = 1 << 20;

/// A task the program creates.
pub struct Task {
    /// The call that creates it.
    pub at: Span,
    /// What the task owns: a closure, or a value with `run`.
    pub work: Ty,
    /// The function it runs.
    pub f: usize,
    /// The size given to `spawn_sized` or `start_sized`.
    pub declared: Option<i128>,
    /// Its group may take the stacks from an allocator.
    pub packed: bool,
    sized: bool,
}

/// The functions that may reach themselves, each with the next one of the
/// turn it is in.
#[derive(Default)]
pub struct Depth {
    calls: BTreeMap<usize, BTreeSet<usize>>,
    turns: HashMap<usize, usize>,
    pub tasks: Vec<Task>,
}

/// The function of `std.task` that a call names.
pub fn of_tasks(sigs: &Sigs, f: usize) -> Option<&str> {
    let f = &sigs.fns[f];
    let name = f.inst.map_or(f.name.as_str(), |i| {
        &sigs.templates[sigs.instances[i].template].name
    });
    (sigs.modules[f.module].key == "std.task").then(|| crate::modules::plain_name(name))
}

/// The functions of a constant that keeps some.
fn kept(v: &ConstVal, out: &mut BTreeSet<usize>) {
    if let ConstVal::Fn(id) = v {
        out.insert(*id);
    }
    v.each(&mut |x| kept(x, out));
}

/// Every statement, also the ones inside the others.
fn each_let(list: &[TStmt], see: &mut dyn FnMut(LocalId, Option<&TExpr>)) {
    for s in list {
        match s {
            TStmt::Let(id, e, _) => see(*id, Some(e)),
            TStmt::Assign(p, _, e, _) => {
                if let TExprKind::Local(id) = p.kind {
                    see(id, Some(e));
                }
            }
            TStmt::If(_, a, b, _) => {
                each_let(a, see);
                each_let(b, see);
            }
            TStmt::While(_, b, _)
            | TStmt::For { body: b, .. }
            | TStmt::ForEach { body: b, .. }
            | TStmt::Block(b, _) => each_let(b, see),
            TStmt::Switch { cases, .. } => cases.iter().for_each(|c| each_let(&c.body, see)),
            _ => {}
        }
    }
}

/// The variables of a function that are, from start to end, a group with
/// stacks that grow.
fn growing(sigs: &Sigs, f: &TFn) -> HashSet<LocalId> {
    let mut seen: BTreeMap<LocalId, bool> = BTreeMap::new();
    let mut see = |id: LocalId, e: Option<&TExpr>| {
        let grows = matches!(e.map(|e| &e.kind), Some(TExprKind::Call(g, _))
            if of_tasks(sigs, *g) == Some("group"));
        *seen.entry(id).or_insert(true) &= grows;
    };
    each_let(&f.body, &mut see);
    each_expr(&f.body, &mut |e| match &e.kind {
        TExprKind::OrElseBlock(_, b) | TExprKind::TryElseBlock(_, b) => each_let(b, &mut see),
        _ => {}
    });
    seen.into_iter()
        .filter(|(_, g)| *g)
        .map(|(id, _)| id)
        .collect()
}

/// The tasks a function creates.
fn created(sigs: &Sigs, f: &TFn, out: &mut Vec<Task>) {
    if sigs.modules[sigs.fns[f.id].module].key == "std.task" {
        return;
    }
    let mut grows = None;
    each_expr(&f.body, &mut |e| {
        let TExprKind::Call(g, args) = &e.kind else {
            return;
        };
        let sized = match of_tasks(sigs, *g) {
            Some("spawn" | "start" | "start_at") => false,
            Some("spawn_sized" | "start_sized") => true,
            _ => return,
        };
        let Some(work) = args.last().map(|a| &a.ty) else {
            return;
        };
        let Some(runs) = work_of(sigs, work) else {
            return;
        };
        let grows = grows.get_or_insert_with(|| growing(sigs, f));
        let known = matches!(&args[0].kind, TExprKind::Borrow(b)
            if sigs.is_supervised(&b.ty)
                || matches!(b.kind, TExprKind::Local(id) if grows.contains(&id)));
        out.push(Task {
            at: e.span,
            work: work.clone(),
            f: runs,
            declared: sized.then(|| args[1].cval).flatten(),
            packed: !known,
            sized,
        });
    });
}

/// Whether the program has a task whose stack is not one that grows.
pub fn packed(sigs: &Sigs, fns: &[TFn]) -> bool {
    let mut found = false;
    let mine = |f: &&TFn| sigs.modules[sigs.fns[f.id].module].key != "std.task";
    for f in fns.iter().filter(mine) {
        each_expr(&f.body, &mut |e| {
            if let TExprKind::Call(g, _) = &e.kind {
                let name = of_tasks(sigs, *g);
                found |= matches!(name, Some("group_in" | "spawn_sized" | "start_sized"));
            }
        });
    }
    found
}

/// A part of the smallest stack that a system gives a program, 1 MiB.
pub const PART: u64 = 1 << 18;

/// The bytes of the variables of a function.
pub fn size_of_locals(sigs: &Sigs, f: &TFn) -> u64 {
    let size = |ty: &Ty| sigs.layout(ty).map_or(0, |l| l.0);
    let sizes = f
        .locals
        .iter()
        .map(|l| if l.by_ref { 8 } else { size(&l.ty) });
    sizes.fold(0, u64::saturating_add)
}

/// Whether the stack of `main` may end: a function may reach itself, or the
/// variables of all the functions together, which no path of calls passes,
/// are more than `PART`.
pub fn may_end(sigs: &Sigs, fns: &[TFn]) -> bool {
    let sizes = fns.iter().map(|f| size_of_locals(sigs, f));
    let sum = sizes.fold(0, u64::saturating_add);
    sum > PART || !turns(&calls(sigs, fns)).is_empty()
}

/// Whether the program makes a supervised group: a trap may end one task, and
/// what each task owns has a list (Chapter 26).
pub fn supervised(sigs: &Sigs, fns: &[TFn]) -> bool {
    let makes = |g: usize| of_tasks(sigs, g) == Some("supervised");
    let mut found = false;
    let Some(tasks) = sigs.modules.iter().position(|m| m.key == "std.task") else {
        return false;
    };
    // Only a module that imports the library of tasks can name it.
    let names = |f: usize| {
        let mut all = sigs.modules[sigs.fns[f].module].imports.values();
        all.any(|t| *t == Target::Module(tasks))
    };
    for f in fns.iter().filter(|f| !makes(f.id) && names(f.id)) {
        each_expr(&f.body, &mut |e| {
            if let TExprKind::Call(g, _) = &e.kind {
                found |= makes(*g);
            }
        });
        // `fn` values made of the function itself.
        found |= f.fn_uses.iter().any(|u| {
            matches!(u, Ty::Struct(s)
                if sigs.structs[s.0].closure.as_ref().is_some_and(|c| makes(c.f)))
        });
    }
    found
}

/// What the program puts behind the calls of functions that nobody knows by
/// their names.
pub struct Reach {
    /// The closures kept as `fn` values.
    closures: BTreeSet<usize>,
    /// The types used as a `dyn`, with the interface.
    tables: Vec<(Ty, usize)>,
    /// What the end of one of the closures may run.
    ends: BTreeSet<usize>,
}

impl Reach {
    pub fn of(sigs: &Sigs, fns: &[TFn]) -> Reach {
        let mut closures: BTreeSet<usize> = BTreeSet::new();
        let mut tables: Vec<(Ty, usize)> = Vec::new();
        for f in fns {
            for u in &f.fn_uses {
                if let Ty::Struct(s) = u {
                    closures.insert(s.0);
                }
            }
            tables.extend(f.dyn_uses.iter().cloned());
        }
        for c in &sigs.consts {
            kept(&c.value, &mut closures);
        }
        // What ends in a function that nobody knows by its name: what the
        // closures carry.
        let mut ends = Found::default();
        for c in &closures {
            ends.ends(sigs, &Ty::Struct(StructId(*c)));
        }
        Reach {
            closures,
            tables,
            ends: ends.calls.into_iter().collect(),
        }
    }

    /// What an expression calls through a `fn` or a `dyn`: every function
    /// that the program puts there.
    pub fn through(&self, sigs: &Sigs, e: &TExpr, all: &mut BTreeSet<usize>) {
        match &e.kind {
            TExprKind::CallFn(called, _) => {
                let sig = match &called.ty {
                    Ty::Fn(sig) => Some(sig),
                    Ty::Struct(s) if sigs.structs[s.0].closure.is_some() => return,
                    _ => None,
                };
                let of = |c: &usize| sigs.structs[*c].closure.as_ref();
                let there = self.closures.iter().filter_map(of);
                all.extend(
                    there
                        .filter(|c| sig.is_none_or(|s| c.sig == **s))
                        .map(|c| c.f),
                );
            }
            // C may call back any function that the program gives it. On a
            // computer it does so on the stack of the thread.
            TExprKind::Call(f, _) | TExprKind::CallSwap(f, _)
                if sigs.fns[*f].c.is_some() && crate::target::current().is_board() =>
            {
                all.extend(sigs.exported());
            }
            TExprKind::DynCall(i, k, ..) => {
                let asked = &sigs.table_fns(*i)[*k];
                for (ty, _) in self.tables.iter().filter(|(_, t)| t == i) {
                    all.extend(sigs.table_fn(ty, *i, asked));
                }
            }
            _ => {}
        }
    }

    /// What a function may call, itself or through a `fn` or a `dyn`.
    pub fn calls(&self, sigs: &Sigs, f: &TFn) -> BTreeSet<usize> {
        let mut found = Found::default();
        found.function(sigs, f);
        let mut all: BTreeSet<usize> = found.calls.iter().copied().collect();
        if found.end_unknown {
            all.extend(&self.ends);
        }
        each_expr(&f.body, &mut |e| self.through(sigs, e, &mut all));
        if let Some(c) = &f.contract {
            self.through(sigs, c, &mut all);
        }
        all
    }
}

/// What each function may call.
fn calls(sigs: &Sigs, fns: &[TFn]) -> BTreeMap<usize, BTreeSet<usize>> {
    let reach = Reach::of(sigs, fns);
    fns.iter().map(|f| (f.id, reach.calls(sigs, f))).collect()
}

/// For each function that may reach itself, the next one on a way back.
fn turns(calls: &BTreeMap<usize, BTreeSet<usize>>) -> HashMap<usize, usize> {
    let none = BTreeSet::new();
    let of = |f: usize| calls.get(&f).unwrap_or(&none);
    let mut out = HashMap::new();
    for &f in calls.keys() {
        // From `f`, the nearest first: the first step of the shortest way.
        let mut first: HashMap<usize, usize> = HashMap::new();
        let mut line: std::collections::VecDeque<usize> = of(f).iter().copied().collect();
        of(f).iter().for_each(|g| {
            first.insert(*g, *g);
        });
        while let Some(g) = line.pop_front() {
            let step = first[&g];
            if g == f {
                out.insert(f, step);
                break;
            }
            for h in of(g) {
                if !first.contains_key(h) {
                    first.insert(*h, step);
                    line.push_back(*h);
                }
            }
        }
    }
    out
}

impl Depth {
    pub fn find(sigs: &Sigs, fns: &[TFn]) -> Depth {
        let mut tasks = Vec::new();
        for f in fns.iter().filter(|f| !sigs.abstract_inst(f.id)) {
            created(sigs, f, &mut tasks);
        }
        let calls = calls(sigs, fns);
        let turns = turns(&calls);
        Depth {
            calls,
            turns,
            tasks,
        }
    }

    /// What a function may call, itself or through a `fn` or a `dyn`.
    pub fn calls(&self, f: usize) -> impl Iterator<Item = usize> + '_ {
        self.calls.get(&f).into_iter().flatten().copied()
    }

    /// Whether a function may reach itself.
    pub fn again(&self, f: usize) -> bool {
        self.turns.contains_key(&f)
    }

    /// The function through which one may reach itself, when it may.
    pub fn next(&self, f: usize) -> Option<usize> {
        self.turns.get(&f).copied()
    }

    /// The first function that a task reaches and that may reach itself, and
    /// the one it does it through.
    pub fn endless(&self, f: usize) -> Option<(usize, usize)> {
        let mut seen = BTreeSet::from([f]);
        let mut line = std::collections::VecDeque::from([f]);
        while let Some(g) = line.pop_front() {
            if let Some(next) = self.turns.get(&g) {
                return Some((g, *next));
            }
            for h in self.calls.get(&g).into_iter().flatten() {
                if seen.insert(*h) {
                    line.push_back(*h);
                }
            }
        }
        None
    }

    /// The words for what `endless` gives.
    pub fn says(&self, sigs: &Sigs, (f, next): (usize, usize)) -> String {
        match f == next {
            true => format!("{} calls itself", shown(sigs, f)),
            false => format!(
                "{} reaches itself through {}",
                shown(sigs, f),
                shown(sigs, next)
            ),
        }
    }
}

/// `E0512`: a task with no size in a group whose stacks cannot grow, and a
/// size that is not a number the compiler knows.
pub fn wrong(sigs: &Sigs, fns: &[TFn], sources: &SourceMap) -> Diags {
    let mut diags = Diags::default();
    if !packed(sigs, fns) {
        return diags;
    }
    let depth = Depth::find(sigs, fns);
    for t in &depth.tasks {
        let at = name_of(sources, t.at);
        if t.sized {
            if !t.declared.is_some_and(|n| (1..=LARGEST).contains(&n)) {
                diags.push(
                    Diagnostic::new(
                        "E0512",
                        at,
                        format!("the size of a stack is a constant from 1 to {LARGEST}"),
                    )
                    .label("this size is not")
                    .help("write the number of bytes, or a `const` with it"),
                );
            }
            continue;
        }
        let Some(endless) = depth.endless(t.f).filter(|_| t.packed) else {
            continue;
        };
        diags.push(
            Diagnostic::new(
                "E0512",
                at,
                "the stack this task needs cannot be calculated, and in this group it cannot grow",
            )
            .label(depth.says(sigs, endless))
            .help(help(sources, t.at)),
        );
    }
    diags
}

/// Where a call has the name of the function, as `spawn` in
/// `workers.spawn(work)`.
pub fn name_of(sources: &SourceMap, at: Span) -> Span {
    let text = &sources.file(at.file).text[at.lo as usize..at.hi as usize];
    let name = ["start", "spawn"]
        .iter()
        .filter_map(|n| text.find(&format!(".{n}")))
        .min();
    let Some(lo) = name.map(|n| n + 1) else {
        return at;
    };
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let len = text[lo..].find(|c| !word(c)).unwrap_or(0);
    let lo = at.lo + u32::try_from(lo).unwrap_or(0);
    Span {
        lo,
        hi: lo + u32::try_from(len).unwrap_or(0),
        ..at
    }
}

/// The name of a function in a message.
pub fn shown(sigs: &Sigs, f: usize) -> String {
    if sigs
        .structs
        .iter()
        .any(|s| s.closure.as_ref().is_some_and(|c| c.f == f))
    {
        return "a closure".into();
    }
    format!("`{}`", sigs.fns[f].name)
}

/// The call with a size, when it is short enough to be read.
fn help(sources: &SourceMap, at: Span) -> String {
    let text = &sources.file(at.file).text[at.lo as usize..at.hi as usize];
    let sized = [
        ("spawn(", "spawn_sized(4096, "),
        ("start(", "start_sized(4096, "),
    ]
    .iter()
    .find_map(|(a, b)| {
        let k = text.find(a)?;
        Some(format!("{}{b}{}", &text[..k], &text[k + a.len()..]))
    });
    match sized.filter(|s| s.len() < 80 && !s.contains('\n')) {
        Some(s) => format!("give the size, as in `{s}`"),
        None => "give the size, with `spawn_sized` or `start_sized`".into(),
    }
}
