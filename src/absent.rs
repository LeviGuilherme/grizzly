//! What a program uses and its target does not have: `std.io` on a chip with
//! no operating system, `std.hardware` on a computer (`E0305`, Chapters 29
//! and 31). The modules are read and checked as in any target; the uses are
//! the names the checks recorded, so an import alone is no error.

use std::collections::{HashMap, HashSet};

use crate::ast::{ConstDecl, Item};
use crate::diag::Diagnostic;
use crate::modules::{Program, Target as Module, STD};
use crate::names::Def;
use crate::sigs::Sigs;
use crate::span::{SourceMap, Span};
use crate::target::Target;
use crate::tast::{TExprKind, TFn};

/// Whether the names must be recorded: the program may use what its target
/// does not have, or leave out a module.
pub fn may_use(program: &Program, sources: &SourceMap, target: Target) -> bool {
    let chooses = |t: &Module| match t {
        Module::Module(k) => {
            let key = program.modules[*k].key.as_str();
            matches!(
                key,
                "std.hardware" | "std.target" | "std.build" | "std.trap"
            ) || crate::modules::is_chip(key)
        }
        t => *t == Module::Options,
    };
    // What the library asks of the target leaves nothing out.
    let mut own = program.modules.iter().filter(|m| m.package != STD);
    target.is_board()
        || own.any(|m| {
            let text = &sources.file(m.file).text;
            m.imports.iter().any(|(_, t, _)| chooses(t))
                || ["Critical", "critical", "interrupt("]
                    .iter()
                    .any(|w| text.contains(w))
        })
}

/// Whether the names must be recorded after all: a condition known while
/// compiling left out a side of one of several modules.
pub fn may_leave(sigs: &Sigs, program: &Program) -> bool {
    let own = || program.modules.iter().filter(|m| m.package != STD);
    let sides = sigs.sides.borrow();
    own().count() > 1 && sides.left.iter().any(|s| own().any(|m| m.file == s.file))
}

/// Whether an error is of the value of a constant, and not of how it is
/// written.
fn of_a_value(d: &Diagnostic) -> bool {
    matches!(d.code, "E0214" | "E0901" | "E0902")
}

/// Whether the names must be recorded after all: a constant has no value,
/// and only a side left out may use it.
pub fn may_drop(sigs: &Sigs, program: &Program, diags: &[Diagnostic]) -> bool {
    let sides = sigs.sides.borrow();
    let of = |d: &Diagnostic| constants(program).any(|(_, c)| inside(d.span, c.value.span));
    !sides.left.is_empty() && diags.iter().any(|d| of_a_value(d) && of(d))
}

/// The constants of the modules of the program.
fn constants(program: &Program) -> impl Iterator<Item = (usize, &ConstDecl)> {
    let modules = program.modules.iter().enumerate();
    modules.flat_map(|(i, m)| {
        m.ast.items.iter().filter_map(move |item| match item {
            Item::Const(c) => Some((i, c)),
            _ => None,
        })
    })
}

fn inside(at: Span, whole: Span) -> bool {
    whole.file == at.file && whole.lo <= at.lo && at.hi <= whole.hi
}

/// Whether a place is in an `import`, which uses nothing by itself.
fn imported(program: &Program, module: usize, at: Span) -> bool {
    let mut imports = program.modules[module].ast.imports.iter();
    // The one that a pool brings is at the name of its allocator.
    imports.any(|i| !i.name().starts_with('#') && i.span.lo <= at.lo && at.hi <= i.span.hi)
}

/// What the conditions known while compiling leave out of the program.
#[derive(Default)]
pub struct Left {
    /// The sides that nothing keeps.
    sides: Vec<Span>,
    /// The modules that only those sides use.
    pub modules: HashSet<usize>,
    /// The constants that only those sides use, which are not computed.
    constants: Vec<Span>,
}

impl Left {
    /// The sides alone.
    pub fn of(sigs: &Sigs) -> Left {
        Left {
            sides: sigs.sides.borrow().out(),
            ..Left::default()
        }
    }

    /// Whether a place is in one of the sides.
    pub fn has(&self, at: Span) -> bool {
        self.sides.iter().any(|s| inside(at, *s))
    }

    /// Whether an error stays: the ones of a module that leaves do, when they
    /// are of its text or of its names.
    pub fn keeps(&self, program: &Program, d: &Diagnostic) -> bool {
        if of_a_value(d) && self.constants.iter().any(|c| inside(d.span, *c)) {
            return false;
        }
        let of = |m: &usize| program.modules[*m].file == d.span.file;
        // An address of one chip may not fit in another.
        let mut chips = program
            .modules
            .iter()
            .filter(|m| crate::modules::is_chip(&m.key));
        if of_a_value(d) && chips.any(|m| m.file == d.span.file) {
            return false;
        }
        d.code.starts_with("E00") || d.code.starts_with("E01") || !self.modules.iter().any(of)
    }
}

/// Finds what is left out: the sides, and each module that they name and that
/// no module of the program names out of them.
pub fn left_out(sigs: &Sigs, program: &Program, names: &[(Span, Def)], fns: &[TFn]) -> Left {
    let mut left = Left::of(sigs);
    if left.sides.is_empty() {
        return left;
    }
    let files: HashMap<_, _> = program
        .modules
        .iter()
        .enumerate()
        .map(|(i, m)| (m.file, i))
        .collect();
    // Which modules each one names, and whether out of the sides.
    let mut uses: HashMap<(usize, usize), bool> = HashMap::new();
    for (at, def) in names {
        let Some(&from) = files.get(&at.file) else {
            continue;
        };
        if imported(program, from, *at) {
            continue;
        }
        let to = match def {
            Def::Module(m, alias) => match sigs.modules[*m].imports.get(alias) {
                Some(Module::Module(k)) => Some(*k),
                _ => None,
            },
            def => owner(sigs, def),
        };
        if let Some(to) = to {
            *uses.entry((from, to)).or_default() |= !left.has(*at);
        }
    }
    // The entry, and what no module brings, as a file of tests.
    let brought: HashSet<usize> = program
        .modules
        .iter()
        .flat_map(|m| m.imports.iter())
        .filter_map(|(_, to, _)| match to {
            Module::Module(k) => Some(*k),
            _ => None,
        })
        .collect();
    let mut stays = HashSet::new();
    let mut next: Vec<usize> = (0..program.modules.len())
        .filter(|m| *m == program.entry || !brought.contains(m))
        .collect();
    while let Some(m) = next.pop() {
        if !stays.insert(m) {
            continue;
        }
        for (_, to, _) in &program.modules[m].imports {
            if let Module::Module(k) = to {
                if uses.get(&(m, *k)) != Some(&false) {
                    next.push(*k);
                }
            }
        }
        // What the code reaches without a name, as a function given by an
        // `extend`.
        for f in fns.iter().filter(|f| sigs.fns[f.id].module == m) {
            crate::tast::each_expr(&f.body, &mut |e| {
                if let TExprKind::Call(to, _) | TExprKind::CallSwap(to, _) = &e.kind {
                    next.push(sigs.fns[*to].module);
                }
            });
        }
    }
    left.constants = unused(sigs, program, names, &left);
    let own = |m: &usize| program.modules[*m].package != STD;
    let all = 0..program.modules.len();
    left.modules = all.filter(|m| !stays.contains(m) && own(m)).collect();
    left
}

/// The constants with every use in a side left out, or in another of them.
fn unused(sigs: &Sigs, program: &Program, names: &[(Span, Def)], left: &Left) -> Vec<Span> {
    let mut uses: HashMap<Span, Vec<Span>> = HashMap::new();
    for (at, def) in names {
        let Def::Const(c) = def else {
            continue;
        };
        let info = &sigs.consts[*c];
        let mut from = program.modules.iter().enumerate();
        let Some((from, _)) = from.find(|(_, m)| m.file == at.file) else {
            continue;
        };
        if *at != info.span && !imported(program, from, *at) {
            uses.entry(info.span).or_default().push(*at);
        }
    }
    let mut out: Vec<Span> = Vec::new();
    loop {
        let before = out.len();
        for (_, c) in constants(program) {
            let gone = |at: &Span| left.has(*at) || out.iter().any(|o| inside(*at, *o));
            let all = uses.get(&c.name_span).is_some_and(|u| u.iter().all(gone));
            if all && !out.contains(&c.value.span) {
                out.push(c.value.span);
            }
        }
        if out.len() == before {
            return out;
        }
    }
}

/// Why a module of the library does not exist for a target.
fn why(target: Target, module: &str) -> Option<&'static str> {
    match (target.is_board(), module) {
        (true, "std.io") if crate::target::in_the_suite() => None,
        (true, "std.io" | "std.fs" | "std.process") => Some("this target has no operating system"),
        (false, "std.hardware") => {
            Some("the operating system does not let a program reach the hardware")
        }
        (_, chip) if crate::modules::is_chip(chip) && target.name() != chip => {
            Some("it has the pins and the interrupts of another chip")
        }
        _ => None,
    }
}

/// What needs an interface of `std.hardware` that the chip of the program, one
/// that a package describes, does not have.
fn of_its_chip(sigs: &Sigs, key: &str, name: &str) -> Option<(String, &'static str)> {
    let interface = match (key, name) {
        ("std.task", "interrupt") => "Interrupts",
        ("std.task", "group" | "group_in" | "supervised" | "sleep" | "yield" | "stopped")
        | ("std.time", "timer" | "ticker")
        | ("std.sync", "Channel" | "Mutex" | "mutex" | "lock_both")
        | ("std.hardware", "wait_until" | "wait") => "Scheduler",
        _ => return None,
    };
    let chip = sigs.own_chip.borrow();
    let without = chip.as_ref().is_some_and(|c| !c.has(interface));
    without.then(|| (format!("{}.{name}", &key[4..]), interface))
}

/// The errors of the names the checks recorded.
pub fn uses(
    sigs: &Sigs,
    program: &Program,
    sources: &SourceMap,
    names: &[(Span, Def)],
    target: Target,
    left: &Left,
) -> Vec<Diagnostic> {
    let modules: HashMap<_, _> = program
        .modules
        .iter()
        .enumerate()
        .filter(|(_, m)| m.package != STD)
        .map(|(i, m)| (m.file, i))
        .collect();
    let mut out = Vec::new();
    for (at, def) in names {
        let Some(&m) = modules.get(&at.file) else {
            continue;
        };
        if left.modules.contains(&m) || left.has(*at) {
            continue;
        }
        if imported(program, m, *at) {
            continue;
        }
        let text = &sources.file(at.file).text;
        let key = match def {
            // A trap has a message, or a number (Chapter 30).
            Def::Field(s, k) => {
                let info = &sigs.structs[s.0];
                let Some(field) = info.fields.get(*k).map(|f| f.name.as_str()) else {
                    continue;
                };
                let small = target.is_small();
                let why = match (small, field) {
                    (true, "file" | "line") => "here a trap has no message, only a number",
                    (false, "number") => "here a trap has a message, with the file and the line",
                    _ => continue,
                };
                if sigs.is_of_trap(info.module, &info.name, "Info") {
                    let d = error(target, &format!("info.{field}"), *at, why);
                    out.push(match small {
                        true => d.help("use `info.number`"),
                        false => d.help("use `info.file` and `info.line`"),
                    });
                }
                continue;
            }
            // A case of the suite writes to the serial port, and reads nothing.
            Def::InModule(_, _, f)
                if crate::target::in_the_suite() && !matches!(f.as_str(), "print" | "println") =>
            {
                out.push(error(target, f, *at, "this target has no input"));
                continue;
            }
            Def::Module(from, alias) => match sigs.modules[*from].imports.get(alias) {
                // Where a `show` writes, which is a text too.
                Some(Module::StdIo) if text[at.hi as usize..].starts_with(".Writer") => continue,
                Some(Module::StdIo) => "std.io".to_string(),
                Some(Module::StdFs) => "std.fs".to_string(),
                Some(Module::Module(k)) => sigs.modules[*k].key.clone(),
                Some(Module::Options) | None => continue,
            },
            _ => {
                let Some(owner) = owner(sigs, def) else {
                    continue;
                };
                let key = &sigs.modules[owner].key;
                let name = &text[at.lo as usize..at.hi as usize];
                if key == "std.mem" && target.is_board() && matches!(name, "heap" | "Heap") {
                    out.push(error(target, "mem.heap", *at, "this target has no operating system").help(
                        "give the collection a capacity, as in `List<u32, 16>`, or an arena over an array",
                    ));
                    continue;
                }
                let of_a_chip = match key.as_str() {
                    "std.task" => name == "interrupt",
                    "std.sync" => matches!(name, "Critical" | "critical"),
                    _ => false,
                };
                if of_a_chip && !target.is_board() {
                    let what = format!("{}.{name}", &key[4..]);
                    let mut d = error(
                        target,
                        &what,
                        *at,
                        "the operating system handles the interrupts",
                    );
                    if key == "std.sync" {
                        d = d.help("a `Mutex` protects what tasks share");
                    }
                    out.push(d);
                    continue;
                }
                if let Some((what, interface)) = of_its_chip(sigs, key, name) {
                    let why = format!("the `Chip` of the package has no `hardware.{interface}`");
                    out.push(error(target, &what, *at, &why));
                    continue;
                }
                let grows = match name {
                    "group" => !crate::target::in_the_suite(),
                    name => name == "supervised",
                };
                if key == "std.task" && target.is_board() && grows {
                    let what = format!("task.{name}");
                    out.push(error(target, &what, *at, "this target has no operating system").help(
                        "use `task.group_in`, with an arena over an array: each stack has the size its task needs",
                    ));
                    continue;
                }
                // Brought by its name; after a dot, the module is the use.
                if text[..at.lo as usize].ends_with('.')
                    || !sigs.modules[m].named.contains_key(name)
                {
                    continue;
                }
                key.clone()
            }
        };
        if let Some(why) = why(target, &key) {
            let mut d = error(target, &key, *at, why);
            if key == "std.io" {
                d = d.help("move the call into an `if (target.os != target.Os.None)` block");
            }
            out.push(d);
        }
    }
    out
}

fn error(target: Target, what: &str, at: Span, why: &str) -> Diagnostic {
    let msg = format!("`{what}` does not exist for the target `{}`", target.name());
    Diagnostic::new("E0305", at, msg)
        .label("used here")
        .note(why)
}

/// The module of an item.
fn owner(sigs: &Sigs, def: &Def) -> Option<usize> {
    Some(match def {
        Def::Fn(f) => sigs.fns[*f].module,
        Def::Struct(s) => sigs.structs[s.0].module,
        Def::Enum(e) => sigs.enums[e.0].module,
        Def::Const(c) => sigs.consts[*c].module,
        Def::Range(r) => sigs.ranges[r.0].module,
        Def::Template(t) => sigs.templates[*t].module,
        Def::Alias(m, _) => *m,
        _ => return None,
    })
}
