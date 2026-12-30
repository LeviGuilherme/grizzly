//! What a program uses and its target does not have: `std.io` on a chip with
//! no operating system, `std.hardware` on a computer (`E0305`, Chapters 29
//! and 31). The modules are read and checked as in any target; the uses are
//! the names the checks recorded, so an import alone is no error.

use std::collections::HashMap;

use crate::diag::Diagnostic;
use crate::modules::{Program, Target as Module, STD};
use crate::names::Def;
use crate::sigs::Sigs;
use crate::span::{SourceMap, Span};
use crate::target::Target;

/// Whether the names must be recorded: the program may use what its target
/// does not have.
pub fn may_use(program: &Program, target: Target) -> bool {
    let hardware = |m: &crate::modules::LoadedModule| m.key == "std.hardware";
    target.is_board() || program.modules.iter().any(hardware)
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
                None => continue,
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
