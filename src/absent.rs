//! What a program uses and its target does not have: `std.io` on a chip with
//! no operating system, `std.hardware` on a computer (`E0305`, Chapters 29
//! and 31). The modules are read and checked as in any target; the uses are
//! the names the checks recorded, so an import alone is no error.

use std::collections::{HashMap, HashSet};

use crate::diag::Diagnostic;
use crate::modules::{Program, Target as Module, STD};
use crate::names::Def;
use crate::sigs::Sigs;
use crate::span::{SourceMap, Span};
use crate::target::Target;
use crate::tast::{TExprKind, TFn};

/// Whether the names must be recorded: the program may use what its target
/// does not have, or leave out a module.
pub fn may_use(program: &Program, target: Target) -> bool {
    let chooses = |m: &crate::modules::LoadedModule| {
        matches!(m.key.as_str(), "std.hardware" | "std.target" | "std.build")
            || m.imports.iter().any(|(_, t, _)| *t == Module::Options)
    };
    target.is_board() || program.modules.iter().any(chooses)
}

/// Whether the names must be recorded after all: a condition known while
/// compiling left out a side of one of several modules.
pub fn may_leave(sigs: &Sigs, program: &Program) -> bool {
    let own = || program.modules.iter().filter(|m| m.package != STD);
    let sides = sigs.sides.borrow();
    own().count() > 1 && sides.left.iter().any(|s| own().any(|m| m.file == s.file))
}

/// What the conditions known while compiling leave out of the program.
#[derive(Default)]
pub struct Left {
    /// The sides that nothing keeps.
    sides: Vec<Span>,
    /// The modules that only those sides use.
    pub modules: HashSet<usize>,
}

impl Left {
    /// The sides alone.
    pub fn of(sigs: &Sigs) -> Left {
        Left {
            sides: sigs.sides.borrow().out(),
            modules: HashSet::new(),
        }
    }

    /// Whether a place is in one of the sides.
    pub fn has(&self, at: Span) -> bool {
        let inside = |s: &Span| s.file == at.file && s.lo <= at.lo && at.hi <= s.hi;
        self.sides.iter().any(inside)
    }

    /// Whether an error stays: the ones of a module that leaves do, when they
    /// are of its text or of its names.
    pub fn keeps(&self, program: &Program, d: &Diagnostic) -> bool {
        let of = |m: &usize| program.modules[*m].file == d.span.file;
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
        let imports = &program.modules[from].ast.imports;
        if imports
            .iter()
            .any(|i| i.span.lo <= at.lo && at.hi <= i.span.hi)
        {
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
    let own = |m: &usize| program.modules[*m].package != STD;
    let all = 0..program.modules.len();
    left.modules = all.filter(|m| !stays.contains(m) && own(m)).collect();
    left
}

/// Why a module of the library does not exist for a target.
fn why(target: Target, module: &str) -> Option<&'static str> {
    match (target.is_board(), module) {
        (true, "std.io") if crate::target::in_the_suite() => None,
        (true, "std.io" | "std.fs" | "std.process") => Some("this target has no operating system"),
        (true, "std.task" | "std.sync" | "std.time") => {
            Some("tasks and time on a chip come in a later version of Grizzly")
        }
        (false, "std.hardware") => {
            Some("the operating system does not let a program reach the hardware")
        }
        _ => None,
    }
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
        let imports = &program.modules[m].ast.imports;
        if imports
            .iter()
            .any(|i| i.span.lo <= at.lo && at.hi <= i.span.hi)
        {
            continue;
        }
        let text = &sources.file(at.file).text;
        let key = match def {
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
            out.push(error(target, &key, *at, why));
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
        _ => return None,
    })
}
