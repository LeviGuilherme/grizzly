//! `E0803`: a wait where nothing else runs (Chapter 30). The handler of an
//! interrupt, a function given to `Critical.lock` and `on_trap` run with the
//! rest of the program stopped, so nobody could do what one of them waits
//! for. What they call counts, however far the wait is, and a call through a
//! `fn` or a `dyn` counts as every function that the program puts there.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use crate::changes::Runs;
use crate::depth::Reach;
use crate::diag::{Diagnostic, Diags};
use crate::sigs::Sigs;
use crate::span::{SourceMap, Span};
use crate::tast::*;
use crate::types::{IntTy, Ty};

/// A function that can never wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Never {
    Handler,
    Critical,
    OnTrap,
    /// A function that C calls.
    OfC,
    /// A function of the chip, which the library calls.
    OfChip,
}

/// Whether an expression waits, or lets another task run, in the function
/// where it is written.
fn waits(e: &TExpr) -> bool {
    let TExprKind::Builtin(Builtin::Task(t), args) = &e.kind else {
        return false;
    };
    let told = |e: Option<&TExpr>| e.is_some_and(|e| matches!(e.kind, TExprKind::Bool(false)));
    match t {
        TaskFn::Join | TaskFn::Failed | TaskFn::Sleep | TaskFn::Yield => true,
        TaskFn::Take | TaskFn::TakeBoth => true,
        TaskFn::Send | TaskFn::Receive => !told(args.get(2)),
        TaskFn::Select => told(args.last()),
        _ => false,
    }
}

/// The functions that can never wait, each once: the ones of the handlers
/// that groups are given, and of the `Critical` that are locked.
///
/// A function kept as a value has no place of its own to show: the error is
/// at the call that gives it to `lock`.
fn roots(sigs: &Sigs, fns: &[TFn]) -> BTreeMap<usize, (Never, Option<Span>)> {
    let mut out = BTreeMap::new();
    if !sigs
        .modules
        .iter()
        .any(|m| m.key == "std.sync" || m.key == "std.task")
    {
        out.extend(sigs.on_trap().map(|f| (f, (Never::OnTrap, None))));
        out.extend(sigs.exported().map(|f| (f, (Never::OfC, None))));
        out.extend(
            sigs.chip_fns()
                .into_iter()
                .map(|f| (f, (Never::OfChip, None))),
        );
        return out;
    }
    for f in fns {
        each_expr(&f.body, &mut |e| match &e.kind {
            TExprKind::Builtin(Builtin::Task(TaskFn::Interrupt), args) => {
                let f = crate::check::handler_of(sigs, &args[1].ty);
                out.extend(f.map(|f| (f, (Never::Handler, None))));
            }
            TExprKind::Call(g, args) if crate::locks::is_critical(sigs, *g) => {
                let work = args.last().map(|w| &w.ty);
                let closure = match work {
                    Some(Ty::Struct(s)) => sigs.structs[s.0].closure.as_ref().map(|c| c.f),
                    _ => None,
                };
                match closure {
                    Some(f) => out.insert(f, (Never::Critical, None)),
                    None => out.insert(*g, (Never::Critical, Some(e.span))),
                };
            }
            _ => {}
        });
    }
    out.extend(sigs.on_trap().map(|f| (f, (Never::OnTrap, None))));
    out.extend(sigs.exported().map(|f| (f, (Never::OfC, None))));
    out.extend(
        sigs.chip_fns()
            .into_iter()
            .map(|f| (f, (Never::OfChip, None))),
    );
    out
}

/// The errors of a program.
pub fn wrong(sigs: &Sigs, fns: &[TFn], sources: &SourceMap) -> Diags {
    let mut diags = Diags::default();
    let roots = roots(sigs, fns);
    if roots.is_empty() {
        return diags;
    }
    let reach = Reach::of(sigs, fns);
    let calls: HashMap<usize, BTreeSet<usize>> =
        fns.iter().map(|f| (f.id, reach.calls(sigs, f))).collect();
    // From the functions that wait, back to the ones that call them, the
    // nearest first: the next one of the shortest way.
    let mut callers: HashMap<usize, Vec<usize>> = HashMap::new();
    for f in fns {
        for g in &calls[&f.id] {
            callers.entry(*g).or_default().push(f.id);
        }
    }
    let mut next: HashMap<usize, Option<usize>> = HashMap::new();
    let mut line = VecDeque::new();
    for f in fns {
        let mut found = false;
        each_expr(&f.body, &mut |e| found |= waits(e));
        if found {
            next.insert(f.id, None);
            line.push_back(f.id);
        }
    }
    while let Some(g) = line.pop_front() {
        for f in callers.get(&g).into_iter().flatten() {
            if !next.contains_key(f) {
                next.insert(*f, Some(g));
                line.push_back(*f);
            }
        }
    }
    let by_id: HashMap<usize, &TFn> = fns.iter().map(|f| (f.id, f)).collect();
    let mut told: BTreeSet<(u32, u32, u32)> = BTreeSet::new();
    for (root, (never, given)) in roots {
        let (Some(f), true) = (by_id.get(&root), next.contains_key(&root)) else {
            continue;
        };
        let mut found = false;
        let mut say = |d: Option<Diagnostic>| {
            found = true;
            diags.list.extend(d);
        };
        let mut once = |at: Span| told.insert((at.file.0, at.lo, at.hi));
        each_expr(&f.body, &mut |e| {
            if waits(e) {
                let what = Wait::here(e);
                say(once(e.span).then(|| what.error(sigs, never, e.span, &[])));
                return;
            }
            let mut all = BTreeSet::new();
            if let Runs::Fn(g) = crate::changes::runs(sigs, e) {
                all.insert(g);
            }
            reach.through(sigs, e, &mut all);
            let Some(g) = all.iter().find(|g| next.contains_key(g)) else {
                return;
            };
            let at = given.unwrap_or(e.span);
            // The way to the first function of the library, which waits.
            let mut way = vec![*g];
            while let Some(Some(h)) = next.get(way.last().expect("the call")) {
                if in_library(sigs, *way.last().expect("the call")) {
                    break;
                }
                way.push(*h);
            }
            let last = *way.last().expect("the call");
            let what = Wait::of(sigs, last, by_id.get(&last).copied());
            let at = name_of(sources, at);
            say(once(at).then(|| what.error(sigs, never, at, &way)));
        });
        // What runs with no call written, as the end of a value.
        if !found {
            let at = sigs.fns[root].span;
            let what = Wait::plain("what ends here");
            diags
                .list
                .extend(once(at).then(|| what.error(sigs, never, at, &[])));
        }
    }
    diags
}

fn in_library(sigs: &Sigs, f: usize) -> bool {
    crate::modules::is_std(&sigs.modules[sigs.fns[f].module].key)
}

/// The name of a function, as a program writes it.
fn shown(sigs: &Sigs, f: usize) -> String {
    let info = &sigs.fns[f];
    let mut closures = sigs.structs.iter().filter_map(|s| s.closure.as_ref());
    if closures.any(|c| c.f == f) {
        return "a closure".into();
    }
    let of_a_type = info.owner.is_some();
    let name = info
        .inst
        .filter(|_| !of_a_type)
        .map_or(info.name.as_str(), |i| {
            &sigs.templates[sigs.instances[i].template].name
        });
    crate::modules::plain_name(name).to_string()
}

/// What waits: how the program calls it, what it waits for, and what to
/// write in its place.
struct Wait {
    name: String,
    label: &'static str,
    help: String,
}

const HELP: &str = "send a value to a task, and let the task wait";

impl Wait {
    fn plain(name: &str) -> Wait {
        Wait {
            name: name.into(),
            label: "waits",
            help: HELP.into(),
        }
    }

    /// A wait written in the function itself.
    fn here(e: &TExpr) -> Wait {
        match &e.kind {
            TExprKind::Builtin(Builtin::Task(TaskFn::Select), _) => Wait {
                name: "`select`".into(),
                label: "waits until one of its cases happens",
                help: "give it a `default`, which runs when no case can happen".into(),
            },
            _ => Wait::plain("this"),
        }
    }

    /// A function of the library, or one of the program with a `select`.
    fn of(sigs: &Sigs, f: usize, body: Option<&TFn>) -> Wait {
        let name = shown(sigs, f);
        let owner = sigs.fns[f].owner.as_ref();
        let sends_bytes = || {
            let Some(Ty::Struct(s)) = owner else {
                return false;
            };
            let inst = sigs.structs[s.0].inst.map(|i| &sigs.instances[i].args);
            matches!(
                inst.and_then(|a| a.first()),
                Some(crate::sigs::GenArg::Ty(Ty::Int(IntTy::U8)))
            )
        };
        let (label, help) = match name.as_str() {
            _ if !in_library(sigs, f) => {
                let mut select = false;
                if let Some(f) = body {
                    each_expr(&f.body, &mut |e| select |= waits(e));
                }
                match select {
                    true => ("has a `select` that waits", HELP.to_string()),
                    false => ("waits", HELP.to_string()),
                }
            }
            "send" => {
                let what = if sends_bytes() { "byte" } else { "value" };
                (
                    "waits while the channel is full",
                    format!(
                        "use `try_send`, and decide what to do with a {what} that does not fit"
                    ),
                )
            }
            "receive" | "next" => (
                "waits while the channel is empty",
                "use `try_receive`".to_string(),
            ),
            "lock" | "lock_both" => (
                "waits while another task has the value",
                "protect the value with a `Critical`, of `std.sync`".to_string(),
            ),
            "join" => ("waits for the tasks of the group", HELP.to_string()),
            "yield" => ("lets the other tasks run", "take the call out".to_string()),
            "sleep" | "done" | "tick" | "wait_until" => ("waits for a time", HELP.to_string()),
            _ => ("waits", HELP.to_string()),
        };
        Wait {
            name: format!("`{name}`"),
            label,
            help,
        }
    }

    fn error(&self, sigs: &Sigs, never: Never, at: Span, way: &[usize]) -> Diagnostic {
        let who = match never {
            Never::Handler => "an interrupt handler",
            Never::Critical => "a function given to the `lock` of a `Critical`",
            Never::OnTrap => "`on_trap`",
            Never::OfC => "a function that C calls",
            Never::OfChip => "a function of the chip",
        };
        let msg = format!("{} can wait, and {who} must never wait", self.name);
        let full = self.label.ends_with("is full");
        let stopped = match never {
            Never::Handler if full => {
                "`handle` runs with the rest of the program stopped, so nothing could make room"
            }
            Never::Handler => {
                "`handle` runs with the rest of the program stopped, so the wait would never end"
            }
            Never::Critical => {
                "it runs with the interrupts off, and nothing else runs until it returns"
            }
            Never::OfC => "C is in the middle of its own call, and cannot leave it to another task",
            Never::OfChip => "the library calls it with the interrupts off, to run the tasks",
            Never::OnTrap => "the program is over, and nothing else runs any more",
        };
        let mut d = Diagnostic::new("E0803", at, msg);
        d = match way {
            [] | [_] => d.label(self.label),
            [first, rest @ ..] => {
                let quoted = |f: &usize| match shown(sigs, *f) {
                    n if n.contains(' ') => n,
                    n => format!("`{n}`"),
                };
                let first = quoted(first);
                let names: Vec<String> = rest.iter().map(quoted).collect();
                let names = names.join(", which calls ");
                d.label(format!("reaches {}, which {}", self.name, self.label))
                    .note(format!("{first} calls {names}"))
            }
        };
        d.note(stopped).help(self.help.as_str())
    }
}

/// Where a call has the name of the function, as `send` in
/// `handler.received.send(byte)`.
fn name_of(sources: &SourceMap, at: Span) -> Span {
    let text = &sources.file(at.file).text[at.lo as usize..at.hi as usize];
    let mut depth = 0;
    let open = text.char_indices().rev().find(|(_, c)| {
        match c {
            ')' => depth += 1,
            '(' => depth -= 1,
            _ => {}
        }
        depth == 0
    });
    let Some((hi, _)) = open else { return at };
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let start = text[..hi].rfind(|c| !word(c)).map_or(0, |k| k + 1);
    if start == hi {
        return at;
    }
    let to = |k: usize| at.lo + u32::try_from(k).unwrap_or(0);
    Span {
        lo: to(start),
        hi: to(hi),
        ..at
    }
}
