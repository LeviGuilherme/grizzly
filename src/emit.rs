//! Phase 4: C emission. One `.c` file per module, an internal header with
//! every type and prototype, and the runtime. Emission only reads the typed
//! tree and follows the emission profile of FR-053: every operation that can
//! fail goes through the runtime, every subexpression with an effect is
//! stored in its own temporary (so evaluation is left to right), and every
//! statement carries a `#line` that points to the Grizzly source.

mod alive;
mod board;
mod crossing;
mod ends;
mod entries;
mod expressions;
mod flash;
mod header;
mod indirect;
mod interrupts;
mod maps;
mod names;
mod statements;
mod tasks;
mod values;

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::ast::ParamMode;
use crate::ast::{ArithMode, BinOp, UnOp};
use crate::check::c_ident;
use crate::depth::Depth;
use crate::fields::FieldRanges;
use crate::pools::USES;
use crate::sigs::{ConstVal, FieldInfo, ParamInfo, Sigs};
use crate::span::{SourceMap, Span};
use crate::tast::*;
use crate::temps;
use crate::types::{FloatTy, FnTy, IntTy, RangeId, StructId, Ty};

use alive::*;
pub use board::{is_small, BOARD, BOARD_MAIN, BOARD_MEMORY, BOARD_TRAP, KINDS, TRAPS};
pub use crossing::{outward, Asked, Outward, Shim};
use ends::*;
use expressions::*;
use header::*;
use indirect::*;
pub use names::*;
use statements::*;
use tasks::*;
pub use tasks::{sizes_file, Stacks, Task, NEED, ROOM, SIZES, STACK_RUNTIME, TASK_RUNTIME};
use values::*;

pub const RUNTIME: &str = include_str!("rt/grz_rt.h");

/// The search of `grizzly test --fuzz`, in the test program of a package
/// with a test that receives bytes (Chapter 20).
pub const FUZZ: &str = include_str!("rt/grz_fuzz.h");

/// The check of a program built with `--cpu`. It is compiled on its own.
const CPU_SOURCE: &str = include_str!("rt/grz_cpu.c");
const CPU_CHECK: &str = "grz_cpu.c";

/// The conversions of `std.quant`, for a program that loads it.
const QUANT: &str = include_str!("rt/grz_quant.h");

fn uses_quant(sigs: &Sigs) -> bool {
    sigs.modules.iter().any(|m| m.key == "std.quant")
}

/// The operators of `std.vector`, for a program that loads it.
const LANES: &str = include_str!("rt/grz_lanes.h");

fn uses_lanes(sigs: &Sigs) -> bool {
    sigs.modules.iter().any(|m| m.key == "std.vector")
}

/// Where the file of the program is (`std.process`), for a program that loads
/// the module. The C file is compiled on its own, as the scheduler.
const EXE_HEADER: &str = include_str!("rt/grz_exe.h");
const EXE_SOURCE: &str = include_str!("rt/grz_exe.c");
const PROGRAM_FILE: &str = "grz_exe.c";

fn uses_process(sigs: &Sigs) -> bool {
    sigs.modules.iter().any(|m| m.key == "std.process")
}

/// What a library does when the program that has it starts, or loads it. What
/// that program reads and writes is its own.
fn library_start(maps_start: bool) -> String {
    let maps = match maps_start {
        true => format!("    {}();\n", maps::START),
        false => String::new(),
    };
    format!(
        "\n__attribute__((constructor)) static void grz_library_start(void) {{\n    \
         grz_draw_key();\n{maps}}}\n"
    )
}

/// Whether the C file is one of the runtime, and no part of the program.
pub fn of_the_runtime(name: &str) -> bool {
    name == TASK_RUNTIME
        || name == STACK_RUNTIME
        || name == PROGRAM_FILE
        || name == CPU_CHECK
        || name == BOARD
}

pub const PROGRAM_HEADER: &str = "grz_program.h";

/// A generated C file.
pub struct CFile {
    pub name: String,
    pub text: String,
}

/// The option that lets Clang read what [`is_nested`] finds. Without it, it
/// stops at 256 brackets of a kind, one inside the other, and the C has a few
/// for each level of the program, which are 256 at most (`E0005`).
pub const NESTED_FLAG: &str = "-fbracket-depth=8192";

/// Whether the C may have more brackets inside one another than Clang takes.
/// The ones in a text count too, which at worst gives the option for nothing.
pub fn is_nested(files: &[CFile]) -> bool {
    files.iter().any(|f| {
        let (mut depth, mut most) = (0i32, 0);
        for b in f.text.bytes() {
            match b {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth -= 1,
                _ => {}
            }
            most = most.max(depth);
        }
        most > 200
    })
}

/// One unit that includes every module, with the program's functions
/// internal, so the C compiler can inline across modules.
pub fn single_unit(files: &[CFile]) -> CFile {
    let mut text = String::from("#define GRZ_SINGLE_UNIT 1\n");
    let modules = files.iter().filter(|f| f.name.ends_with(".c"));
    for f in modules.filter(|f| !of_the_runtime(&f.name)) {
        text += &format!("#include \"{}\"\n", f.name);
    }
    CFile {
        name: "grz_unit.c".into(),
        text,
    }
}

/// `tests` makes the program of `grizzly test`: its entry point runs the test
/// named by its argument, or lists them with `--grz-list`, instead of `main`.
pub fn emit_program(
    sigs: &Sigs,
    fns: &[TFn],
    fields: &FieldRanges,
    sources: &SourceMap,
    tests: bool,
) -> (Vec<CFile>, Stacks) {
    let board = crate::target::current().is_board();
    let mut depth = match board || uses_tasks(sigs) {
        true => Depth::find(sigs, fns),
        false => Depth::default(),
    };
    if board {
        sigs.chip.set(chip_uses(sigs, fns, &depth));
        if !uses_tasks(sigs) {
            depth = Depth::default();
        }
    } else {
        sigs.chip.set(crate::sigs::ChipUses {
            traps: sigs.on_trap().is_some() && !tests,
            deep: crate::depth::may_end(sigs, fns),
            ..Default::default()
        });
    }
    let packed = match board {
        true => uses_tasks(sigs),
        false => crate::depth::packed(sigs, fns),
    };
    let live = crate::depth::supervised(sigs, fns);
    let mut files = vec![CFile {
        name: "grz_rt.h".into(),
        text: RUNTIME.to_string(),
    }];
    let target = crate::target::current();
    files.extend(board::files(
        target,
        sigs.chip.get(),
        &sigs.direct.borrow(),
        sigs.library.get(),
    ));
    if tasks::tells_end(sigs) {
        files.push(tasks::stack_file());
    }
    if uses_tasks(sigs) && !target.is_board() {
        let called = sigs.exported().next().is_some();
        files.extend(runtime_files(packed, live, sigs.chip.get().traps, called));
    }
    if let (Some(cpu), true) = (
        crate::target::cpu(),
        !target.is_board() && !sigs.library.get(),
    ) {
        files.push(CFile {
            name: CPU_CHECK.into(),
            text: format!("#define GRZ_CPU \"{cpu}\"\n{CPU_SOURCE}"),
        });
    }
    if uses_quant(sigs) {
        files.push(CFile {
            name: "grz_quant.h".into(),
            text: QUANT.to_string(),
        });
    }
    if uses_lanes(sigs) {
        files.push(CFile {
            name: "grz_lanes.h".into(),
            text: LANES.to_string(),
        });
    }
    if uses_process(sigs) {
        let texts = [("grz_exe.h", EXE_HEADER), (PROGRAM_FILE, EXE_SOURCE)];
        files.extend(texts.map(|(name, text)| CFile {
            name: name.into(),
            text: text.into(),
        }));
    }
    if tests
        && sigs
            .tests()
            .iter()
            .any(|(id, _)| sigs.fns[*id].test.as_ref().is_some_and(|t| t.bytes))
    {
        files.push(CFile {
            name: "grz_fuzz.h".into(),
            text: FUZZ.to_string(),
        });
    }
    let flash = flash::in_flash(sigs, fns);
    let mut head = header(sigs, fns, packed, live, &flash);
    let mut sites = sites(sigs, fns, fields, sources, &head);
    sites.empties = empties(sigs, fns);
    sites.leaves = leaves(sigs, fns);
    sites.flash = flash;
    sites.packed = packed;
    sites.tests = tests;
    sites.live = live;
    sites.loud = live && loud(sigs, fns);
    if packed && depth.tasks.iter().any(|t| depth.endless(t.f).is_some()) {
        let ids = fns.iter().map(|f| f.id);
        sites.rooms = ids.filter(|f| depth.again(*f)).collect();
    }
    head += &crossing::declarations(sigs, fns, &head, packed && !board);
    head += &entries::prototypes(sigs);
    for f in fns.iter().filter(|f| sites.placed.contains(&f.id)) {
        let _ = writeln!(head, "{};", placed_prototype(sigs, &sigs.fns[f.id]));
    }
    if sites.live {
        head += &ends_of_values(&head);
    }
    let bodies: Vec<String> = fns
        .iter()
        .map(|f| {
            let mut text = function(sigs, f, fields, sources, &sites);
            if let Some(c) = &f.contract {
                text.push('\n');
                text += &contract_fn(sigs, f, c, sources, &sites);
            }
            text
        })
        .collect();
    let ends = pool_ends(sigs);
    let used = used(sigs, fns, &head, &bodies, &ends);
    // What is left out has no prototype either: C compilers warn about one
    // whose function never comes.
    let left_out: HashSet<&str> = fns
        .iter()
        .filter(|f| !used.contains(&f.id))
        .map(|f| sigs.fns[f.id].c_name.as_str())
        .collect();
    let maps_start = head.contains(maps::START);
    let mut head: String = head
        .split_inclusive('\n')
        .filter(|l| {
            let name = l
                .strip_prefix("GRZ_FN ")
                .and_then(|l| c_words(l.split('(').next()?).last());
            name.is_none_or(|n| {
                let of = |end| left_out.contains(n.strip_suffix(end).unwrap_or(n));
                !of("_at") && !of("_where")
            })
        })
        .collect();
    head += "\n#endif\n";
    files.push(CFile {
        name: PROGRAM_HEADER.into(),
        text: head,
    });
    for (mi, m) in sigs.modules.iter().enumerate() {
        if sigs.left_out.contains(&mi) {
            continue;
        }
        let mut text = String::new();
        let _ = writeln!(
            text,
            "/* Generated from {} */",
            sources.file(m.file).display
        );
        let _ = writeln!(text, "#include \"{PROGRAM_HEADER}\"");
        // The C entry point comes before any `#line`, so a debugger shows it
        // in the generated file and not on a line of the Grizzly source.
        if mi == sigs.entry && (tests || sigs.main_fn.is_some() || sigs.library.get()) {
            // With tasks, the others belong to each task.
            let own = if uses_tasks(sigs) && target.is_board() {
                ""
            } else if uses_tasks(sigs) {
                "atomic_bool grz_out_pending = false;\n"
            } else {
                "GRZ_HERE bool grz_out_pending = false;\nGRZ_HERE grz_sink_t *grz_sink = NULL;\nGRZ_HERE grz_site_t grz_site;\n#ifdef GRZ_ERROR_PATH\nGRZ_HERE grz_err_place grz_err_ring[GRZ_ERR_RING];\nGRZ_HERE unsigned grz_err_count;\n#endif\n"
            };
            let _ = write!(
                text,
                "\n{own}GRZ_HERE uint64_t grz_key[2] = GRZ_KEY;\n#ifdef GRZ_CONSOLE\nGRZ_HERE grz_console_t grz_console;\n#endif\n"
            );
            if !target.is_board() && !uses_tasks(sigs) {
                text += "#ifdef GRZ_EXPORTS\nGRZ_HERE _Atomic(const void *) grz_inside;\nGRZ_HERE _Thread_local char grz_thread;\n#endif\n";
            }
            text += &on_trap(sigs, tests);
            if target.is_board() && sigs.library.get() {
                // The program that has it starts the chip.
            } else if target.is_board() {
                text += &board_main(sigs, sources, &ends);
                text += &board::of_the_chip(sigs);
            } else {
                text += &gdb_script();
            }
        }
        if target.is_board() {
            // Its entry point is `grz_board_main`.
        } else if mi == sigs.entry && tests {
            text += &test_main(sigs, sources, &ends, live);
        } else if mi == sigs.entry && sigs.library.get() {
            text += &library_start(maps_start);
        } else if mi == sigs.entry {
            if let Some(main) = sigs.main_fn {
                let info = &sigs.fns[main];
                // Only a program whose `main` takes the arguments reads
                // them (Chapter 21).
                let (takes, read, args) = match info.params.first() {
                    Some(p) => (
                        "int argc, char **argv",
                        format!(
                            "    size_t n;\n    grz_sl_u8 *all = grz_args(argc, argv, &n);\n    {} args = {{all, n}};\n",
                            c_type(sigs, &p.ty)
                        ),
                        "args",
                    ),
                    None => ("void", String::new(), ""),
                };
                let task = main_task(sigs, sources, info.span, live);
                match &info.ret {
                    // An error that reaches `main`: written to standard
                    // error with its path, and exit code 1 (Chapter 12).
                    Ty::Res(_, err) => {
                        let _ = write!(
                            text,
                            "\nint main({takes}) {{\n    grz_start();\n{task}{read}    {} r = {}({args});\n    if (r.is_err) {{\n        fflush(stdout);\n        fputs(\"error: \", stderr);\n        grz_eprint_{}(r.as.err);\n        fputc('\\n', stderr);\n        grz_err_report();\n        fflush(stderr);\n    {ends}    return 1;\n    }}\n{ends}    return 0;\n}}\n",
                            c_type(sigs, &info.ret),
                            info.c_name,
                            c_type(sigs, err)
                        );
                    }
                    _ => {
                        let _ = write!(
                            text,
                            "\nint main({takes}) {{\n    grz_start();\n{task}{read}    {}({args});\n{ends}    return 0;\n}}\n",
                            info.c_name
                        );
                    }
                }
            }
        }
        if maps_start {
            let start = "    grz_start();\n";
            text = text.replace(start, &format!("{start}    {}();\n", maps::START));
        }
        for (c, info) in sigs.consts.iter().enumerate() {
            if info.module == mi && const_in_memory(sigs, c) {
                let _ = writeln!(
                    text,
                    "\nGRZ_HERE {}{} {} = {};",
                    kept(
                        info.global || maps::written(sigs, c),
                        sites.flash.contains(&c)
                    ),
                    c_type(sigs, &info.ty),
                    const_c_name(sigs, c),
                    const_init(sigs, &info.ty, &info.value)
                );
            }
        }
        for (s, info) in sigs.structs.iter().enumerate() {
            if info.pool && info.module == mi {
                let name = sigs.pool_c_name(StructId(s));
                let _ = writeln!(text, "\nGRZ_HERE {} {name};", info.c_name);
            }
        }
        for (f, body) in fns.iter().zip(&bodies) {
            if sigs.fns[f.id].module == mi && used.contains(&f.id) {
                text.push('\n');
                text += body;
                if sigs.fns[f.id].export.is_some() {
                    text += &entries::body(sigs, f.id, sources);
                }
            }
        }
        files.push(CFile {
            name: format!("{}.c", m.c_prefix),
            text,
        });
    }
    if board::is_small(target) {
        if let Some(entry) = files.last_mut() {
            entry.text += &sites.places.table();
        }
    }
    let stacks = stacks(sigs, sources, &depth, packed);
    (files, stacks)
}

/// What the runtime calls after the message of a trap: `on_trap` of the
/// program with the trap (Chapter 12), when there is one.
fn on_trap(sigs: &Sigs, tests: bool) -> String {
    let Some(f) = sigs.on_trap().filter(|_| !tests) else {
        return String::new();
    };
    let (small, board) = {
        let target = crate::target::current();
        (is_small(target), target.is_board())
    };
    let f = &sigs.fns[f];
    let info = c_type(sigs, &f.params[0].ty);
    let mut own = "    grz_sink = NULL;\n".to_string();
    if uses_tasks(sigs) {
        own = "    static grz_own_t own;\n    grz_sched_alone(&own);\n".into();
    }
    let mut text = String::from("\n");
    if !board {
        text +=
            "GRZ_HERE const char *grz_trap_kind, *grz_trap_file;\nGRZ_HERE int grz_trap_line;\n";
        own.insert_str(
            0,
            "    static bool again;\n    if (again) grz_trap_over();\n    again = true;\n",
        );
    }
    let given = match small {
        true => "    info.number = grz_board_state;\n    info.kind = (uint8_t)((info.number >> 12) - 1);\n".to_string(),
        false => {
            let names: Vec<String> = kinds_of_trap(sigs)
                .iter()
                .map(|k| format!("\"{k}\""))
                .collect();
            format!(
                "    static const char *const kinds[] = {{{}}};\n    \
                 for (unsigned k = 0; k < sizeof kinds / sizeof *kinds; k++) {{\n        \
                 const char *a = kinds[k], *b = grz_trap_kind;\n        \
                 while (*a && *a == *b) a++, b++;\n        \
                 if (*a == *b) info.kind = (uint8_t)k;\n    }}\n    \
                 size_t len = 0;\n    while (grz_trap_file[len]) len++;\n    \
                 info.file = (grz_sl_u8){{(uint8_t *)(uintptr_t)grz_trap_file, len}};\n    \
                 info.line = (uint32_t)grz_trap_line;\n",
                names.join(", ")
            )
        }
    };
    let call = &f.c_name;
    // The start of a chip, which calls it, is another file.
    let here = if board { "" } else { "GRZ_HERE " };
    let _ = write!(
        text,
        "{here}_Noreturn void grz_on_trap(void) {{\n{own}    {info} info = {{0}};\n{given}    {call}(info);\n    grz_trap_over();\n}}\n"
    );
    text
}

/// The names of the traps, in the order of `trap.Kind`.
fn kinds_of_trap(sigs: &Sigs) -> Vec<String> {
    let mut all = sigs.enums.iter();
    let kind = all.find(|e| sigs.is_of_trap(e.module, &e.name, "Kind"));
    let variants = kind.map(|e| &e.variants[..]).unwrap_or_default();
    variants.iter().map(|v| v.name.to_lowercase()).collect()
}

/// What the start of a chip calls. A `main` with no operating system never
/// returns; the one of a case of the acceptance suite does
/// (`tests/README.md`), and ends with a code as in a computer.
fn board_main(sigs: &Sigs, sources: &SourceMap, ends: &str) -> String {
    let Some(main) = sigs.main_fn else {
        return String::new();
    };
    let info = &sigs.fns[main];
    let call = &info.c_name;
    let body = match &info.ret {
        _ if !crate::target::in_the_suite() => {
            format!("    {call}();\n    __builtin_unreachable();\n")
        }
        Ty::Res(_, err) => format!(
            "    {} r = {call}();\n    if (r.is_err) {{\n        grz_board_text(\"error: \");\n        grz_eprint_{}(r.as.err);\n        grz_board_text(\"\\n\");\n    {ends}    grz_board_stop(0x101);\n    }}\n{ends}    grz_board_stop(0x100);\n",
            c_type(sigs, &info.ret),
            c_type(sigs, err)
        ),
        _ => format!("    {call}();\n{ends}    grz_board_stop(0x100);\n"),
    };
    let task = match uses_tasks(sigs) {
        true => tasks::board_main_task(sources, info.span),
        false => String::new(),
    };
    format!("\nvoid {BOARD_MAIN}(void);\nvoid {BOARD_MAIN}(void) {{\n{task}{body}}}\n")
}

/// The end of the values still in the pools, when `main` ends: the pools of a
/// module before the ones of the modules it imports, and in a module the last
/// one declared first (Chapter 24).
fn pool_ends(sigs: &Sigs) -> String {
    fn visit(sigs: &Sigs, m: usize, seen: &mut HashSet<usize>, out: &mut Vec<usize>) {
        if !seen.insert(m) {
            return;
        }
        for t in sigs.modules[m].imports.values() {
            if let crate::modules::Target::Module(t) = t {
                visit(sigs, *t, seen, out);
            }
        }
        out.push(m);
    }
    if !sigs.structs.iter().any(|s| s.pool) {
        return String::new();
    }
    let (mut seen, mut order) = (HashSet::new(), Vec::new());
    visit(sigs, sigs.entry, &mut seen, &mut order);
    (0..sigs.modules.len()).for_each(|m| visit(sigs, m, &mut seen, &mut order));
    let mut out = String::new();
    for m in order.into_iter().rev() {
        let pools: Vec<_> = sigs.structs.iter().collect();
        for s in pools
            .into_iter()
            .rev()
            .filter(|s| s.pool && s.module == m && !sigs.left_out.contains(&m))
        {
            let values = s.fields.iter().find(|f| f.name == crate::pools::VALUES);
            if values.is_some_and(|f| sigs.is_resource(s.held(f))) {
                if let Some(f) = s.fns.get(crate::pools::CLEAR) {
                    let _ = writeln!(out, "    {}();", sigs.fns[*f].c_name);
                }
            }
        }
    }
    out
}

/// The functions that go into the C: every one of the program and of its
/// packages, and those of the library that some of them reaches, so a program
/// does not wait for the C compiler to read what it does not call. What
/// reaches a function has its name in its own C, or in the header, where only
/// the prototypes name the ones that nothing reaches.
fn used(sigs: &Sigs, fns: &[TFn], header: &str, bodies: &[String], ends: &str) -> HashSet<usize> {
    let library: HashMap<&str, usize> = fns
        .iter()
        .enumerate()
        .filter(|(_, f)| in_std(sigs, f.id))
        .map(|(k, f)| (sigs.fns[f.id].c_name.as_str(), k))
        .collect();
    let mut used = HashSet::new();
    let mut left: Vec<&str> = header
        .lines()
        .filter(|l| !l.starts_with("GRZ_FN "))
        .collect();
    left.push(ends);
    for (f, body) in fns.iter().zip(bodies) {
        if !in_std(sigs, f.id) {
            used.insert(f.id);
            left.push(body);
        }
    }
    while let Some(text) = left.pop() {
        for w in c_words(text) {
            let name = w.strip_suffix("_at").unwrap_or(w);
            let found = library.get(w).or_else(|| library.get(name));
            if let Some(&k) = found.filter(|k| !used.contains(&fns[**k].id)) {
                used.insert(fns[k].id);
                left.push(&bodies[k]);
            }
        }
    }
    used
}

/// Which functions of the library receive the line of the program that calls
/// them, and what reaches them with no parameter to carry it.
#[derive(Default)]
struct Sites {
    /// The functions of the library that report a trap at that line,
    /// themselves or through the ones they call. Each has a form that takes
    /// the line as a parameter, `<name>_at`, and one that reads it from
    /// `grz_site`, for a call through an address, a drop or a derived `==`
    /// or hash.
    placed: HashSet<usize>,
    /// The functions of the header that reach one of them.
    helpers: HashSet<String>,
    /// Whether a call through an address may reach one of them.
    indirect: bool,
    /// The structs with `Drop` of which the program may leave an empty
    /// place: each use of a place of theirs is checked (Chapter 24).
    empties: HashSet<usize>,
    /// The pools whose values the program takes out: a handle of any other
    /// is good for the whole program, and is not checked.
    leaves: HashSet<usize>,
    /// Whether the program has a stack that does not grow, and the functions
    /// that may reach themselves there: each one asks for its room.
    packed: bool,
    rooms: HashSet<usize>,
    /// Whether it is the program of `grizzly test`, whose tasks may run in a
    /// chosen order.
    tests: bool,
    /// Whether a trap may end one task: what each one owns is listed
    /// (`emit/alive.rs`).
    live: bool,
    /// Whether an allocator of the program may trap when it gives memory
    /// back.
    loud: bool,
    /// The constants that stay in the program memory (`emit/flash.rs`).
    flash: HashSet<usize>,
    /// The places of the traps that are numbers.
    places: board::Places,
}

impl Sites {
    /// Whether a line of C needs `grz_site` written before it.
    fn reads(&self, line: &str) -> bool {
        (self.indirect && [".call(", ".vt->"].iter().any(|w| line.contains(w)))
            || (!self.helpers.is_empty() && c_words(line).any(|w| self.helpers.contains(w)))
    }
}

/// The structs with `Drop` of which a zero may be left where the program can
/// reach it: by `take`, or by a `{}` or a field left out of a value that
/// holds one. The library never reads again a place it empties.
fn empties(sigs: &Sigs, fns: &[TFn]) -> HashSet<usize> {
    fn zero(sigs: &Sigs, ty: &Ty, out: &mut HashSet<usize>) {
        match ty {
            Ty::Array(t, _) => zero(sigs, t, out),
            Ty::Struct(s) => {
                let info = &sigs.structs[s.0];
                if info.drops && !out.insert(s.0) {
                    return;
                }
                if !crate::modules::is_std(&sigs.modules[info.module].key) {
                    info.fields.iter().for_each(|f| zero(sigs, &f.ty, out));
                }
            }
            Ty::Enum(e) => {
                let first = sigs.enums[e.0].variants.iter().find(|v| v.value == 0);
                for f in first.into_iter().flat_map(|v| &v.fields) {
                    zero(sigs, &f.ty, out);
                }
            }
            _ => {}
        }
    }
    let mut out = HashSet::new();
    if !sigs.structs.all().any(|(_, s)| s.drops) {
        return out;
    }
    for f in fns.iter().filter(|f| !in_std(sigs, f.id)) {
        each_expr(&f.body, &mut |e| match &e.kind {
            TExprKind::Take(_) | TExprKind::Zero => zero(sigs, &e.ty, &mut out),
            TExprKind::InitStruct(s, given) => {
                let info = &sigs.structs[s.0];
                if !crate::modules::is_std(&sigs.modules[info.module].key) {
                    let left = info.fields.iter().enumerate();
                    left.filter(|(i, _)| given.iter().all(|(k, _)| k != i))
                        .for_each(|(_, f)| zero(sigs, &f.ty, &mut out));
                }
            }
            _ => {}
        });
    }
    out
}

/// The pools that may be asked for a value they do not have: a function of
/// the program calls `remove` or `clear` of them, or leaves zeros in the
/// place of a handle.
fn leaves(sigs: &Sigs, fns: &[TFn]) -> HashSet<usize> {
    let mut out = HashSet::new();
    if !sigs.structs.iter().any(|s| s.pool) {
        return out;
    }
    for f in fns.iter().filter(|f| !sigs.of_pool(f.id)) {
        each_expr(&f.body, &mut |e| {
            if let TExprKind::Call(g, _) = &e.kind {
                let info = &sigs.fns[*g];
                let takes = info.name == "remove" || info.name == crate::pools::CLEAR;
                if let (true, Some(Ty::Struct(s))) = (takes && sigs.of_pool(*g), &info.owner) {
                    out.insert(s.0);
                }
            }
            if let (TExprKind::Take(_), false) = (&e.kind, sigs.in_library(f.id)) {
                let parts = sigs.owned_parts(&e.ty);
                out.extend(
                    parts
                        .iter()
                        .filter_map(|t| sigs.pool_of_handle(t))
                        .map(|s| s.0),
                );
            }
        });
    }
    out
}

/// The field of a pool that an expression names.
fn pool_field<'a>(sigs: &'a Sigs, e: &TExpr) -> Option<&'a str> {
    let TExprKind::Field(b, i) = &e.kind else {
        return None;
    };
    match &b.ty {
        Ty::Struct(s) if sigs.structs[s.0].pool => Some(&sigs.structs[s.0].fields[*i].name),
        _ => None,
    }
}

/// Looks for the functions of `Sites` in the C of the library, written once
/// as if every function took the line, and of the header.
fn sites(
    sigs: &Sigs,
    fns: &[TFn],
    fields: &FieldRanges,
    sources: &SourceMap,
    header: &str,
) -> Sites {
    const ADDRESS: &str = ".call";
    let all = Sites {
        placed: fns
            .iter()
            .filter(|f| in_std(sigs, f.id))
            .map(|f| f.id)
            .collect(),
        ..Sites::default()
    };
    // Each function, what its C names and whether it reports a line.
    let mut names: Vec<(String, String)> = Vec::new();
    let mut ids: HashMap<String, usize> = HashMap::new();
    for f in fns.iter().filter(|f| all.placed.contains(&f.id)) {
        let name = sigs.fns[f.id].c_name.clone();
        ids.insert(name.clone(), f.id);
        names.push((name, function(sigs, f, fields, sources, &all)));
    }
    let mut thunks = Vec::new();
    for line in header.lines().filter(|l| l.starts_with("static inline ")) {
        let Some((head, body)) = line.split_once('(') else {
            continue;
        };
        let Some(name) = c_words(head).last() else {
            continue;
        };
        if name.starts_with("grz_th_") || name.ends_with("_call") {
            thunks.push(name.to_string());
        }
        names.push((name.to_string(), body.to_string()));
    }
    let known: HashSet<&str> = names.iter().map(|(n, _)| n.as_str()).collect();
    let mut callers: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut reached: Vec<&str> = Vec::new();
    for (name, text) in &names {
        if text.contains("grz_here.") {
            reached.push(name);
        }
        if text.contains(".call(") || text.contains("->call(") || text.contains(".vt->") {
            callers.entry(ADDRESS).or_default().push(name);
        }
        for w in c_words(text) {
            let w = w
                .strip_suffix("_at")
                .filter(|w| known.contains(w))
                .unwrap_or(w);
            if known.contains(w) && w != name {
                callers.entry(w).or_default().push(name);
            }
        }
    }
    for t in &thunks {
        callers.entry(t.as_str()).or_default().push(ADDRESS);
    }
    let mut found: HashSet<&str> = HashSet::new();
    while let Some(name) = reached.pop() {
        if found.insert(name) {
            reached.extend(callers.get(name).into_iter().flatten());
        }
    }
    let mut out = Sites {
        indirect: found.remove(ADDRESS),
        ..Sites::default()
    };
    for name in found {
        match ids.get(name) {
            Some(&f) => {
                out.placed.insert(f);
            }
            None => {
                out.helpers.insert(name.to_string());
            }
        }
    }
    out
}

/// Whether a function belongs to the standard library written in Grizzly.
fn in_std(sigs: &Sigs, f: usize) -> bool {
    // The functions made from a description are of C, and the program has the
    // line of the call.
    if sigs.modules[sigs.fns[f].module].side.is_some() {
        return true;
    }
    sigs.in_library(f)
}

/// The script of `src/rt/debug/grizzly_gdb.py` in the program's
/// `.debug_gdb_scripts` section, for the development build on ELF systems
/// (research.md R6): GDB runs it when it loads the program.
fn gdb_script() -> String {
    const SCRIPT: &str = include_str!("rt/debug/grizzly_gdb.py");
    // Each line of the script is an `.ascii` string of the assembler, inside
    // a string of C: both escape `\\` and `"` the same way. The lines go in
    // pieces, each its own `__asm__`, so no string of C is longer than the
    // 4095 characters every C compiler takes.
    let escape = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let mut lines = vec![
        ".byte 4".to_string(),
        ".ascii \"gdb.inlined-script.grizzly\\n\"".to_string(),
    ];
    for line in SCRIPT.lines() {
        if line.trim_start().starts_with('#') || line.trim().is_empty() {
            continue;
        }
        lines.push(format!(".ascii \"{}\\n\"", escape(line)));
    }
    lines.push(".byte 0".to_string());
    let mut out = String::from("\n#if defined(GRZ_DEBUG) && defined(__ELF__)\n");
    for piece in lines.chunks(40) {
        out.push_str("__asm__(\n    \".pushsection \\\".debug_gdb_scripts\\\", \\\"MS\\\",%progbits,1\\n\"\n");
        for l in piece {
            out.push_str(&format!("    \"{}\\n\"\n", escape(l)));
        }
        out.push_str("    \".popsection\\n\");\n");
    }
    out.push_str("#endif\n");
    out
}

/// The entry point of the test program (research.md R1): `--grz-list` writes
/// the full name of every test, one per line, and a full name runs that test.
/// A `void!E` test that fails writes `returned` and the error, and exits with
/// 1; a trap or a false `assert` exits with 101 on its own. A test that
/// receives bytes runs through a function of one slice, with the input of the
/// file named after it, or under the search of `--fuzz` (Chapter 20).
fn test_main(sigs: &Sigs, sources: &SourceMap, ends: &str, live: bool) -> String {
    let tests = sigs.tests();
    let is_bytes = |id: usize| sigs.fns[id].test.as_ref().is_some_and(|t| t.bytes);
    let mut out = String::new();
    let bytes: Vec<(usize, &String)> = tests
        .iter()
        .filter(|(id, _)| is_bytes(*id))
        .map(|(id, name)| (*id, name))
        .collect();
    if !bytes.is_empty() {
        out += "\n#ifdef GRZ_FUZZ\n#include \"grz_fuzz.h\"\n#endif\n";
    }
    for (id, _) in &bytes {
        let _ = writeln!(out, "\nstatic void grz_bytes_{id}(grz_sl_u8 data) {{");
        out += &test_call(sigs, *id, "data", "exit(1);");
        out += "}\n";
    }
    out += "\nint main(int argc, char **argv) {\n    grz_start();\n";
    if !bytes.is_empty() {
        out += "#ifdef GRZ_FUZZ\n    if (argc == 6 && strcmp(argv[1], \"--grz-fuzz\") == 0) {\n";
        for (id, name) in &bytes {
            let _ = writeln!(
                out,
                "        if (strcmp(argv[2], {}) == 0) {{\n    {}        return grz_fuzz_main(grz_bytes_{id}, argv);\n        }}",
                c_string(name.as_bytes()),
                main_task(sigs, sources, sigs.fns[*id].span, live)
            );
        }
        out += "        fprintf(stderr, \"no test named `%s`\\n\", argv[2]);\n        return 2;\n    }\n#endif\n";
    }
    out += "    if (argc < 2 || argc > 3) {\n        fputs(\"usage: <program> --grz-list | <test> [input]\\n\", stderr);\n        return 2;\n    }\n    if (strcmp(argv[1], \"--grz-list\") == 0) {\n";
    for (_, name) in &tests {
        let _ = writeln!(out, "        puts({});", c_string(name.as_bytes()));
    }
    out += "        return 0;\n    }\n";
    for (id, name) in &tests {
        let _ = writeln!(
            out,
            "    if (strcmp(argv[1], {}) == 0) {{",
            c_string(name.as_bytes())
        );
        out += &main_task(sigs, sources, sigs.fns[*id].span, live);
        if is_bytes(*id) {
            let _ = writeln!(out, "        grz_bytes_{id}(grz_test_input(argc, argv));");
        } else {
            out += &test_call(sigs, *id, "", "return 1;");
        }
        out += ends;
        out += "        return 0;\n    }\n";
    }
    out += "    fprintf(stderr, \"no test named `%s`\\n\", argv[1]);\n    return 2;\n}\n";
    out
}

/// The call of a test with its argument; a returned error writes `returned`
/// and the error, then runs `fail`.
fn test_call(sigs: &Sigs, id: usize, arg: &str, fail: &str) -> String {
    let info = &sigs.fns[id];
    match &info.ret {
        Ty::Res(_, err) => format!(
            "        {} r = {}({arg});\n        if (r.is_err) {{\n            fflush(stdout);\n            fputs(\"returned \", stderr);\n            grz_eprint_{}(r.as.err);\n            fputc('\\n', stderr);\n            grz_err_report();\n            fflush(stderr);\n            {fail}\n        }}\n",
            c_type(sigs, &info.ret),
            info.c_name,
            c_type(sigs, err)
        ),
        _ => format!("        {}({arg});\n", info.c_name),
    }
}

fn function(
    sigs: &Sigs,
    f: &TFn,
    fields: &FieldRanges,
    sources: &SourceMap,
    sites: &Sites,
) -> String {
    let info = &sigs.fns[f.id];
    let head = format!(
        "#line {} {}",
        sources.line_col(info.span.file, info.span.lo).0,
        c_string(sources.file(info.span.file).display.as_bytes())
    );
    let mut e = FnEmitter::new(sigs, f, sources, sites, head.clone());
    e.here = sites.placed.contains(&f.id);
    let mut kind = "";
    // What runs before the variables of the function have their place.
    let mut first = String::new();
    if sites.rooms.contains(&f.id) {
        let need = format!("{NEED}{}", info.c_name);
        let of = tasks::stack_size(&need);
        let loc = e.loc(info.span);
        let _ = writeln!(first, "    {}", tasks::size_of_stack(&need));
        let _ = writeln!(first, "    GRZ_ROOM({of}, {loc});");
        kind = "__attribute__((noinline)) ";
    }
    let size = crate::depth::size_of_locals(sigs, f);
    // Only in macOS: the C compiler does it in the other systems, and two
    // functions have two places for a large result.
    let here = cfg!(target_os = "macos") && !crate::target::current().is_board();
    let large = size > crate::depth::PART && here;
    if large {
        let _ = writeln!(first, "    GRZ_TOUCH(UINT64_C({size}));");
    }
    if e.here {
        e.line("(void)grz_here;");
    }
    for (&p, info) in f.params.iter().zip(&info.params) {
        let l = &f.locals[p];
        let name = l.c_name.clone();
        e.line(&format!("(void){name};"));
        if !l.by_ref && info.mode == ParamMode::Value && sigs.is_resource(&l.ty) {
            e.own(name, &l.ty);
        }
    }
    if ASSUME_FIELDS {
        e.assume_fields(fields);
    }
    e.stmts(&f.body);
    if !matches!(f.body.last(), Some(TStmt::Return(..))) {
        e.after();
    }
    e.leave(0, None);
    // A `void!E` function that reaches its end succeeded.
    if let Ty::Res(ok, _) = &info.ret {
        if **ok == Ty::Void && !matches!(f.body.last(), Some(TStmt::Return(..))) {
            let t = c_type(sigs, &info.ret);
            e.line(&format!("return grz_zero_{t}();"));
        }
    }
    let params = if f.params.is_empty() {
        "void".to_string()
    } else {
        f.params
            .iter()
            .zip(&info.params)
            .map(|(&p, pi)| param_c(sigs, pi, &f.locals[p].c_name))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let ret = c_type(sigs, &info.ret);
    let name = &info.c_name;
    let names: Vec<&str> = f
        .params
        .iter()
        .map(|&p| f.locals[p].c_name.as_str())
        .collect();
    let names = names.join(", ");
    let back = if info.ret == Ty::Void { "" } else { "return " };
    // A function with large variables is two, so that the first one looks for
    // the end of the stack while it still has room of its own.
    let form = |name: &str, params: &str, names: &str| {
        let (before, body) = (&e.before, &e.out);
        if !large {
            return format!(
                "{before}{head}\nGRZ_FN {kind}{ret} {name}({params}) {{\n{first}{body}}}\n"
            );
        }
        format!(
            "{before}{head}\nGRZ_LARGE GRZ_FN {ret} grz_large_{name}({params}) {{\n{body}}}\n\
             {head}\nGRZ_FN {kind}{ret} {name}({params}) {{\n{first}    {back}grz_large_{name}({names});\n}}\n"
        )
    };
    if !sites.placed.contains(&f.id) {
        return form(name, &params, &names);
    }
    // Two forms: with the line of the call, and with the one `grz_site` has.
    let (of_place, given) = match f.params.is_empty() {
        true => (String::new(), String::new()),
        false => (format!(", {params}"), format!(", {names}")),
    };
    let placed = form(
        &format!("{name}_at"),
        &format!("grz_site_t grz_here{of_place}"),
        &format!("grz_here{given}"),
    );
    format!("{placed}GRZ_FN {ret} {name}({params}) {{ {back}{name}_at(grz_site{given}); }}\n")
}

fn contract_fn(
    sigs: &Sigs,
    f: &TFn,
    contract: &TExpr,
    sources: &SourceMap,
    sites: &Sites,
) -> String {
    let info = &sigs.fns[f.id];
    let head = format!(
        "#line {} {}",
        sources.line_col(contract.span.file, contract.span.lo).0,
        c_string(sources.file(contract.span.file).display.as_bytes())
    );
    let mut e = FnEmitter::new(sigs, f, sources, sites, head.clone());
    for &p in &f.params {
        let name = f.locals[p].c_name.clone();
        e.line(&format!("(void){name};"));
    }
    let v = e.expr(contract);
    e.line(&format!("return {v};"));
    let params = if f.params.is_empty() {
        "void".to_string()
    } else {
        f.params
            .iter()
            .zip(&info.params)
            .map(|(&p, pi)| param_c(sigs, pi, &f.locals[p].c_name))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "{head}\nGRZ_FN bool {}_where({params}) {{\n{}}}\n",
        info.c_name, e.out
    )
}

/// What runs when a block is left: a resource cleaned up, or a statement
/// registered with `defer`.
#[derive(Clone)]
enum Exit {
    Drop(String, Ty, Option<String>),
    /// A resource that an expression being computed has not taken yet.
    Part(String, Ty, Option<String>),
    Defer(Box<TStmt>, Option<String>),
}

/// A `try` whose `else` handles the error: how many exits its block had when
/// it began.
#[derive(Clone)]
struct Handled {
    exits: usize,
}

struct FnEmitter<'a> {
    /// The functions written for this one, which come before it.
    before: String,
    sigs: &'a Sigs,
    f: &'a TFn,
    sources: &'a SourceMap,
    sites: &'a Sites,
    /// The parameter `grz_here` is in reach: a function of the library that
    /// receives the line of the program that called it.
    here: bool,
    out: String,
    indent: usize,
    tmp: usize,
    /// The `#line` in force. C counts the lines after a `#line` upwards, so
    /// it is repeated before every C line that is not the first after it:
    /// otherwise a statement that takes several C lines would run into the
    /// lines of the Grizzly statements that follow it.
    at: String,
    fresh_at: bool,
    /// The C blocks open, innermost last: whether the block is the body of
    /// a loop, and the resources declared in it, cleaned up when it ends.
    scopes: Vec<(bool, Vec<Exit>)>,
    /// The `try` expressions open, innermost last: `None` when an error
    /// returns from the function, otherwise the `else` that handles it (the
    /// error leaves the `do { } while (0)` around it).
    tries: Vec<Option<Handled>>,
    /// The overflow flags of the `checked(...)` open, innermost last.
    report: Vec<String>,
    /// While a side of a choice without a jump is written: the flag of each
    /// checked operation and the place it traps at, in evaluation order.
    spec: Option<Vec<(String, String)>>,
    /// The sums with room for every turn of the loop being written, which
    /// need no overflow check (`bounds::sums`).
    roomy: HashSet<LocalId>,
    /// The C temporaries of the `Shared` values computed so far.
    shared: HashMap<u32, String>,
    /// For `Text.format`: the line that points the output at the text's
    /// buffer, written once the values of the format are taken, so that what
    /// computing them prints still reaches standard output.
    sink_on: Option<String>,
    /// For the text being written into: the C variable that says whether a
    /// value is a part of it, and its block.
    sink_own: Option<(String, String)>,
    /// The sink of the `format` being written, when every piece of it is
    /// the runtime's and goes to that sink by name.
    sink_direct: Option<String>,
}

/// Where a choice without a jump puts its value.
enum ChoiceTo<'t> {
    Assign(&'t TExpr),
    Return,
}

/// An `if` whose two sides only compute a value (specs/011-branchless-checks).
struct Choice<'t> {
    cond: &'t TExpr,
    then: &'t TExpr,
    els: &'t TExpr,
    to: ChoiceTo<'t>,
    /// The statements it replaces: the `if`, and the `return` after it.
    stmts: usize,
    span: Span,
}

/// How a `for` goes from one turn to the next.
struct Walk<'a> {
    /// The C type of the position.
    ty: &'a str,
    first: &'a str,
    end: &'a str,
    /// The variable with the position of the next turn, when it is not the
    /// one after this.
    next: Option<&'a str>,
    /// Known to have only a few turns.
    few: bool,
}

impl<'a> Walk<'a> {
    fn from_zero(ty: &'a str, end: &'a str, few: bool) -> Walk<'a> {
        Walk {
            ty,
            first: "0",
            end,
            next: None,
            few,
        }
    }
}

impl<'a> FnEmitter<'a> {
    fn new(
        sigs: &'a Sigs,
        f: &'a TFn,
        sources: &'a SourceMap,
        sites: &'a Sites,
        at: String,
    ) -> FnEmitter<'a> {
        FnEmitter {
            before: String::new(),
            sigs,
            f,
            sources,
            sites,
            out: String::new(),
            indent: 1,
            tmp: 0,
            at,
            fresh_at: false,
            scopes: vec![(false, Vec::new())],
            tries: Vec::new(),
            report: Vec::new(),
            spec: None,
            roomy: HashSet::new(),
            shared: HashMap::new(),
            sink_on: None,
            sink_own: None,
            sink_direct: None,
            here: false,
        }
    }
}

impl FnEmitter<'_> {
    fn line(&mut self, s: &str) {
        if !self.fresh_at {
            self.out += &self.at;
            self.out.push('\n');
        }
        self.fresh_at = false;
        for _ in 0..self.indent {
            self.out += "    ";
        }
        if self.sites.reads(s) {
            self.out += &self.write_site();
        }
        self.out += s;
        self.out.push('\n');
    }

    fn file_lit(&self, span: Span) -> String {
        c_string(self.sources.file(span.file).display.as_bytes())
    }

    fn line_no(&self, span: Span) -> usize {
        self.sources.line_col(span.file, span.lo).0
    }

    /// The location a trap reports. Inside the standard library it is the
    /// call from the program that led there.
    fn loc(&self, span: Span) -> String {
        if self.here {
            return "grz_here.file, grz_here.line".into();
        }
        if in_std(self.sigs, self.f.id) {
            return "grz_site.file, grz_site.line".into();
        }
        if board::is_small(crate::target::current()) {
            let file = &self.sources.file(span.file).display;
            return format!("0, {}", self.sites.places.number(file, self.line_no(span)));
        }
        format!("{}, {}", self.file_lit(span), self.line_no(span))
    }

    /// The name and the first argument of a call to a function: one of the
    /// library that reports a trap receives the line of the program.
    fn callee(&self, f: usize, span: Span) -> (String, Option<String>) {
        let name = &self.sigs.fns[f].c_name;
        if !self.sites.placed.contains(&f) {
            return (name.clone(), None);
        }
        let place = if self.here {
            "grz_here".to_string()
        } else {
            format!("(grz_site_t){{ {} }}", self.loc(span))
        };
        (format!("{name}_at"), Some(place))
    }

    /// The call of a function with the values of its arguments.
    fn call_c(&self, f: usize, vals: &[String], span: Span) -> String {
        let (name, place) = self.callee(f, span);
        let all: Vec<&str> = place.iter().chain(vals).map(String::as_str).collect();
        format!("{name}({})", all.join(", "))
    }

    /// The statement that writes `grz_site`, before a line of C that reads
    /// it.
    fn write_site(&self) -> String {
        if self.here {
            return "grz_site = grz_here; ".into();
        }
        if in_std(self.sigs, self.f.id) {
            return String::new();
        }
        // `#line <n> <file>`, the place in force.
        let mut at = self.at.splitn(3, ' ').skip(1);
        match (at.next(), at.next()) {
            (Some(line), Some(file)) => format!("grz_site = (grz_site_t){{ {file}, {line} }}; "),
            _ => String::new(),
        }
    }

    fn directive(&mut self, span: Span) {
        let d = format!("#line {} {}", self.line_no(span), self.file_lit(span));
        self.out += &d;
        self.out.push('\n');
        self.at = d;
        self.fresh_at = true;
    }

    fn temp(&mut self, ty: &Ty, value: &str) -> String {
        self.tmp += 1;
        let name = format!("grz_t{}", self.tmp);
        let t = c_type(self.sigs, ty);
        self.line(&format!("{t} {name} = {value};"));
        name
    }

    /// The value of an operand read before a later one that may change
    /// memory, as `r.head + r.step()`: kept in a temporary first, so the
    /// parts of an expression are computed from left to right (Chapter 4)
    /// even though the later call is written before the C expression.
    fn hold<'e>(
        &mut self,
        v: String,
        operand: &TExpr,
        later: impl IntoIterator<Item = &'e TExpr>,
    ) -> String {
        // The address of a place, a text of the program and a call that gives
        // nothing do not change.
        let constant = operand.ty == Ty::Void
            || operand.cval.is_some()
            || matches!(
                operand.kind,
                TExprKind::Int(_)
                    | TExprKind::Bool(_)
                    | TExprKind::Float(_)
                    | TExprKind::Str(_)
                    | TExprKind::Global(_)
                    | TExprKind::Zero
                    | TExprKind::NoneValue
                    | TExprKind::Borrow(_)
                    | TExprKind::ToDyn(_)
            );
        let temp = v
            .strip_prefix("grz_t")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()));
        if !constant && !temp && later.into_iter().any(|e| !calm(e)) {
            self.temp(&operand.ty, &v)
        } else {
            v
        }
    }

    /// The values an expression takes one after the other, from left to right.
    fn in_order(&mut self, values: &[&TExpr]) -> Vec<String> {
        let mut out = Vec::new();
        let mut parts = 0;
        for (k, a) in values.iter().enumerate() {
            let v = self.expr(a);
            let later = values[k + 1..].iter().copied();
            let mut v = self.hold(v, a, later.clone());
            if self.sigs.is_resource(&a.ty)
                && later.clone().any(|e| self.stops(e))
                && !owns_nothing(a)
            {
                if self.sites.live && !v.starts_with("grz_t") {
                    v = self.temp(&a.ty, &v);
                }
                self.part(&a.ty, &v);
                parts += 1;
            }
            out.push(v);
        }
        self.parts_given(parts);
        out
    }

    /// A resource made for an expression that a later `try` may leave: until
    /// the expression takes it, every way out ends it as it does a variable.
    fn part(&mut self, ty: &Ty, value: &str) {
        let last = self.scopes.len() - 1;
        let node = self.alive(value, ty);
        let part = Exit::Part(value.to_string(), ty.clone(), node);
        self.scopes[last].1.push(part);
    }

    /// The last `n` parts have an owner now.
    fn parts_given(&mut self, n: usize) {
        let last = self.scopes.len() - 1;
        let exits = &mut self.scopes[last].1;
        let mut first = None;
        for _ in 0..n {
            let at = exits.iter().rposition(|e| matches!(e, Exit::Part(..)));
            if let Exit::Part(_, _, node) = exits.remove(at.expect("a part given was made")) {
                first = node.or(first);
            }
        }
        self.gone(first);
    }

    fn fresh(&mut self, base: &str) -> String {
        self.tmp += 1;
        format!("grz_{base}{}", self.tmp)
    }

    fn local(&self, id: LocalId) -> &Local {
        &self.f.locals[id]
    }
}

/// The kinds of facts given to the C compiler (R5), each kept only while
/// `bench/run.py` shows no program slower with it. The range of every field
/// is off: it made `ring_buffer` about 18% faster and `generic_queue` 25% to
/// 45% slower (`specs/016-proofs-and-references/performance.md`). A position
/// is given where a value is read by the field that keeps it, as in
/// `ring.data[ring.head]`, and nowhere else: without it, the C compiler takes
/// the read for one of any part of the struct, and writes every field in
/// memory at each turn of a loop.
const ASSUME_FIELDS: bool = false;

const ASSUME_INDEXES: bool = true;
