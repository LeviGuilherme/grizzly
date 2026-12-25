//! Phase 4: C emission. One `.c` file per module, an internal header with
//! every type and prototype, and the runtime. Emission only reads the typed
//! tree and follows the emission profile of FR-053: every operation that can
//! fail goes through the runtime, every subexpression with an effect is
//! stored in its own temporary (so evaluation is left to right), and every
//! statement carries a `#line` that points to the Grizzly source.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::ast::ParamMode;
use crate::ast::{ArithMode, BinOp, UnOp};
use crate::check::c_ident;
use crate::fields::FieldRanges;
use crate::pools::USES;
use crate::sigs::{ConstVal, ParamInfo, Sigs};
use crate::span::{SourceMap, Span};
use crate::tast::*;
use crate::temps;
use crate::types::{FloatTy, FnTy, IntTy, RangeId, StructId, Ty};

pub const RUNTIME: &str = include_str!("rt/grz_rt.h");
/// The search of `grizzly test --fuzz`, in the test program of a package
/// with a test that receives bytes (Chapter 20).
pub const FUZZ: &str = include_str!("rt/grz_fuzz.h");
pub const PROGRAM_HEADER: &str = "grz_program.h";

/// A generated C file.
pub struct CFile {
    pub name: String,
    pub text: String,
}

/// `tests` makes the program of `grizzly test`: its entry point runs the test
/// named by its argument, or lists them with `--grz-list`, instead of `main`.
pub fn emit_program(
    sigs: &Sigs,
    fns: &[TFn],
    fields: &FieldRanges,
    sources: &SourceMap,
    tests: bool,
) -> Vec<CFile> {
    let mut files = vec![CFile {
        name: "grz_rt.h".into(),
        text: RUNTIME.to_string(),
    }];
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
    let mut head = header(sigs, fns);
    let mut sites = sites(sigs, fns, fields, sources, &head);
    sites.empties = empties(sigs, fns);
    sites.leaves = leaves(sigs, fns);
    for f in fns.iter().filter(|f| sites.placed.contains(&f.id)) {
        let _ = writeln!(head, "{};", placed_prototype(sigs, &sigs.fns[f.id]));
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
    let mut head: String = head
        .split_inclusive('\n')
        .filter(|l| {
            let name = l
                .strip_prefix("GRZ_FN ")
                .and_then(|l| c_words(l.split('(').next()?).last());
            name.is_none_or(|n| {
                !left_out.contains(n) && !left_out.contains(n.strip_suffix("_at").unwrap_or(n))
            })
        })
        .collect();
    head += "\n#endif\n";
    files.push(CFile {
        name: PROGRAM_HEADER.into(),
        text: head,
    });
    for (mi, m) in sigs.modules.iter().enumerate() {
        let mut text = String::new();
        let _ = writeln!(
            text,
            "/* Generated from {} */",
            sources.file(m.file).display
        );
        let _ = writeln!(text, "#include \"{PROGRAM_HEADER}\"");
        // The C entry point comes before any `#line`, so a debugger shows it
        // in the generated file and not on a line of the Grizzly source.
        if mi == sigs.entry && (tests || sigs.main_fn.is_some()) {
            let _ = write!(
                text,
                "\nbool grz_out_pending = false;\ngrz_sink_t *grz_sink = NULL;\ngrz_site_t grz_site;\nuint64_t grz_key[2] = GRZ_KEY;\n#ifdef GRZ_ERROR_PATH\ngrz_err_place grz_err_ring[GRZ_ERR_RING];\nunsigned grz_err_count;\n#endif\n#ifdef GRZ_CONSOLE\ngrz_console_t grz_console;\n#endif\n"
            );
            text += &gdb_script();
        }
        if mi == sigs.entry && tests {
            text += &test_main(sigs, &ends);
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
                match &info.ret {
                    // An error that reaches `main`: written to standard
                    // error with its path, and exit code 1 (Chapter 12).
                    Ty::Res(_, err) => {
                        let _ = write!(
                            text,
                            "\nint main({takes}) {{\n    grz_start();\n{read}    {} r = {}({args});\n    if (r.is_err) {{\n        fflush(stdout);\n        fputs(\"error: \", stderr);\n        grz_eprint_{}(r.as.err);\n        fputc('\\n', stderr);\n        grz_err_report();\n        fflush(stderr);\n    {ends}    return 1;\n    }}\n{ends}    return 0;\n}}\n",
                            c_type(sigs, &info.ret),
                            info.c_name,
                            c_type(sigs, err)
                        );
                    }
                    _ => {
                        let _ = write!(
                            text,
                            "\nint main({takes}) {{\n    grz_start();\n{read}    {}({args});\n{ends}    return 0;\n}}\n",
                            info.c_name
                        );
                    }
                }
            }
        }
        for (c, info) in sigs.consts.iter().enumerate() {
            if info.module == mi && const_in_memory(sigs, c) {
                let _ = writeln!(
                    text,
                    "\nconst {} {} = {};",
                    c_type(sigs, &info.ty),
                    const_c_name(sigs, c),
                    const_init(sigs, &info.ty, &info.value)
                );
            }
        }
        for (s, info) in sigs.structs.iter().enumerate() {
            if info.pool && info.module == mi {
                let name = sigs.pool_c_name(StructId(s));
                let _ = writeln!(text, "\n{} {name};", info.c_name);
            }
        }
        for (f, body) in fns.iter().zip(&bodies) {
            if sigs.fns[f.id].module == mi && used.contains(&f.id) {
                text.push('\n');
                text += body;
            }
        }
        files.push(CFile {
            name: format!("{}.c", m.c_prefix),
            text,
        });
    }
    files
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
        for s in pools.into_iter().rev().filter(|s| s.pool && s.module == m) {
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
}

impl Sites {
    /// Whether a line of C needs `grz_site` written before it.
    fn reads(&self, line: &str) -> bool {
        (self.indirect && [".call(", ".vt->"].iter().any(|w| line.contains(w)))
            || (!self.helpers.is_empty() && c_words(line).any(|w| self.helpers.contains(w)))
    }
}

/// The identifiers and the numbers of a piece of C.
fn c_words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty())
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

fn int_c(it: IntTy) -> &'static str {
    match it {
        IntTy::I8 => "int8_t",
        IntTy::I16 => "int16_t",
        IntTy::I32 => "int32_t",
        IntTy::I64 => "int64_t",
        IntTy::U8 => "uint8_t",
        IntTy::U16 => "uint16_t",
        IntTy::U32 => "uint32_t",
        IntTy::U64 => "uint64_t",
        IntTy::Usize => "size_t",
    }
}

fn uint_c(it: IntTy) -> &'static str {
    match it {
        IntTy::I8 | IntTy::U8 => "uint8_t",
        IntTy::I16 | IntTy::U16 => "uint16_t",
        IntTy::I32 | IntTy::U32 => "uint32_t",
        IntTy::I64 | IntTy::U64 => "uint64_t",
        IntTy::Usize => "size_t",
    }
}

fn mangle(sigs: &Sigs, ty: &Ty) -> String {
    match ty {
        Ty::Int(i) => i.name().into(),
        Ty::Float(FloatTy::F32) => "f32".into(),
        Ty::Float(FloatTy::F64) => "f64".into(),
        Ty::Bool => "bool".into(),
        Ty::Rune => "rune".into(),
        Ty::Struct(s) => sigs.structs[s.0].c_name.clone(),
        Ty::Array(t, n) => format!("arr_{}_{n}", mangle(sigs, t)),
        Ty::Slice(t, _) => format!("sl_{}", mangle(sigs, t)),
        Ty::File => "file".into(),
        Ty::Enum(e) => sigs.enums[e.0].c_name.clone(),
        Ty::Ranged(r) => sigs.ranges[r.0].base.name().into(),
        Ty::Opt(t) => format!("opt_{}", mangle(sigs, t)),
        Ty::Ref(t, m) => format!("ref{}_{}", if *m { "" } else { "c" }, mangle(sigs, t)),
        Ty::Res(t, e) => format!("res_{}_{}", mangle(sigs, t), mangle(sigs, e)),
        Ty::Dyn(i, _) => format!("dyn_{}", sigs.iface_c(*i)),
        Ty::Fn(f) => {
            let mode = |m: &ParamMode| match m {
                ParamMode::Value => "",
                ParamMode::Ref => "r_",
                ParamMode::ConstRef => "c_",
            };
            let ps: String = f
                .params
                .iter()
                .map(|(m, t)| format!("_{}{}", mode(m), mangle(sigs, t)))
                .collect();
            format!("fn{}{ps}_{}", f.params.len(), mangle(sigs, &f.ret))
        }
        Ty::Void | Ty::Error | Ty::Param(..) => "void".into(),
    }
}

pub fn c_type(sigs: &Sigs, ty: &Ty) -> String {
    match ty {
        // Their own names, so a debugger shows them as numbers and not as
        // characters (research.md R6).
        Ty::Int(IntTy::U8) => "grz_u8".into(),
        Ty::Int(IntTy::I8) => "grz_i8".into(),
        Ty::Int(i) => int_c(*i).into(),
        Ty::Float(FloatTy::F32) => "float".into(),
        Ty::Float(FloatTy::F64) => "double".into(),
        Ty::Bool => "bool".into(),
        // A name of its own, so a debugger shows the letter.
        Ty::Rune => "grz_rune".into(),
        Ty::Struct(s) => sigs.structs[s.0].c_name.clone(),
        Ty::Array(..) | Ty::Slice(..) => format!("grz_{}", mangle(sigs, ty)),
        Ty::File => "grz_file".into(),
        Ty::Enum(e) => sigs.enums[e.0].c_name.clone(),
        Ty::Ranged(r) => int_c(sigs.ranges[r.0].base).into(),
        // `none` of a reference is the null address (FR-013).
        Ty::Opt(t) if t.is_slice() || matches!(**t, Ty::Ref(..)) => c_type(sigs, t),
        Ty::Ref(t, true) => format!("{} *", c_type(sigs, t)),
        Ty::Ref(t, false) => format!("const {} *", c_type(sigs, t)),
        Ty::Opt(t) => format!("grz_opt_{}", mangle(sigs, t)),
        Ty::Res(..) | Ty::Dyn(..) | Ty::Fn(_) => format!("grz_{}", mangle(sigs, ty)),
        Ty::Void | Ty::Error | Ty::Param(..) => "void".into(),
    }
}

/// Types whose zero value comes from a `grz_zero_` function.
fn is_aggregate(ty: &Ty) -> bool {
    match ty {
        Ty::Struct(_) | Ty::Array(..) | Ty::Enum(_) | Ty::Res(..) => true,
        Ty::Opt(t) => !t.is_slice() && !matches!(**t, Ty::Ref(..)),
        _ => false,
    }
}

/// The statements that turn the all-zero bytes at `lv` into the zero value
/// of the type, when the two differ: an enum whose first variant is not 0.
fn zero_fix(sigs: &Sigs, ty: &Ty, lv: &str, out: &mut Vec<String>) {
    match ty {
        Ty::Enum(e) => {
            let info = &sigs.enums[e.0];
            let first = info.variants.first().map_or(0, |v| v.value);
            if first != 0 {
                let tag = int_lit(info.tag_ty(), first);
                if info.has_data() {
                    out.push(format!("{lv}.tag = {tag};"));
                } else {
                    out.push(format!("{lv} = {tag};"));
                }
            }
        }
        Ty::Struct(s) => {
            for f in &sigs.structs[s.0].fields {
                zero_fix(sigs, &f.ty, &format!("{lv}.{}", c_ident(&f.name)), out);
            }
        }
        Ty::Array(elem, n) => {
            let mut inner = Vec::new();
            zero_fix(sigs, elem, &format!("{lv}.data[i]"), &mut inner);
            if !inner.is_empty() {
                out.push(format!(
                    "for (size_t i = 0; i < {n}; i++) {{ {} }}",
                    inner.join(" ")
                ));
            }
        }
        _ => {}
    }
}

/// The C name of the union member of a variant.
fn variant_c(name: &str) -> String {
    c_ident(name)
}

/// Whether a type is the handle of a pool. No handle is made of zeros, since
/// the uses of a place are counted from one, so its optional is the handle
/// itself, with zeros for `none`.
fn is_handle(sigs: &Sigs, ty: &Ty) -> bool {
    matches!(ty, Ty::Struct(s) if sigs.structs[s.0].handle)
}

/// The C name of the field of a handle with its place and its use.
fn handle_bits(sigs: &Sigs, ty: &Ty) -> String {
    let Ty::Struct(s) = ty else {
        unreachable!("a handle is a struct")
    };
    c_ident(&sigs.structs[s.0].fields[0].name)
}

/// The C of an optional with a value.
fn some_value(sigs: &Sigs, inner: &Ty, opt: &str, v: &str) -> String {
    match is_handle(sigs, inner) {
        true => format!("(({opt}){{ .value = {v} }})"),
        false => format!("(({opt}){{ .some = true, .value = {v} }})"),
    }
}

/// Pure C tests and accesses for the patterns of the optionals.
fn opt_test(sigs: &Sigs, ty: &Ty, v: &str, some: bool) -> String {
    match ty {
        // `none` of a reference to one value is the null address.
        Ty::Opt(t) if matches!(**t, Ty::Ref(..)) => {
            if some {
                format!("{v} != NULL")
            } else {
                format!("{v} == NULL")
            }
        }
        Ty::Opt(t) if t.is_slice() => {
            if some {
                format!("{v}.ptr != NULL")
            } else {
                format!("{v}.ptr == NULL")
            }
        }
        Ty::Opt(t) if is_handle(sigs, t) => {
            let sign = if some { "!=" } else { "==" };
            format!("{v}.value.{} {sign} 0", handle_bits(sigs, t))
        }
        _ => {
            if some {
                format!("{v}.some")
            } else {
                format!("!{v}.some")
            }
        }
    }
}

fn opt_value(ty: &Ty, v: &str) -> String {
    match ty {
        Ty::Opt(t) if t.is_slice() || matches!(**t, Ty::Ref(..)) => v.to_string(),
        _ => format!("{v}.value"),
    }
}

/// A pure C condition that is true when the value at `v` matches `p`.
fn pat_test(sigs: &Sigs, ty: &Ty, p: &TPat, v: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    match p {
        TPat::Wild | TPat::Bind(_) => {}
        TPat::Int(n) => {
            let lit = match ty {
                Ty::Int(it) => int_lit(*it, *n),
                _ => n.to_string(),
            };
            parts.push(format!("{v} == {lit}"));
        }
        TPat::Str(bytes) => parts.push(format!(
            "grz_eq_grz_sl_u8({v}, ((grz_sl_u8){{ (uint8_t *){}, {} }}))",
            c_string(bytes),
            bytes.len()
        )),
        TPat::Variant(e, i, subs) => {
            let info = &sigs.enums[e.0];
            let tag = int_lit(info.tag_ty(), info.variants[*i].value);
            if info.has_data() {
                parts.push(format!("{v}.tag == {tag}"));
                let vn = variant_c(&info.variants[*i].name);
                for (f, sp) in info.variants[*i].fields.iter().zip(subs) {
                    let t = pat_test(
                        sigs,
                        &f.ty,
                        sp,
                        &format!("{v}.as.{vn}.{}", c_ident(&f.name)),
                    );
                    if t != "1" {
                        parts.push(t);
                    }
                }
            } else {
                parts.push(format!("{v} == {tag}"));
            }
        }
        TPat::Some(inner) => {
            parts.push(opt_test(sigs, ty, v, true));
            if let Ty::Opt(t) = ty {
                let t = pat_test(sigs, t, inner, &opt_value(ty, v));
                if t != "1" {
                    parts.push(t);
                }
            }
        }
        TPat::None => parts.push(opt_test(sigs, ty, v, false)),
        TPat::Ok(inner) => {
            parts.push(format!("!{v}.is_err"));
            if let Ty::Res(t, _) = ty {
                if **t != Ty::Void {
                    let t = pat_test(sigs, t, inner, &format!("{v}.as.ok"));
                    if t != "1" {
                        parts.push(t);
                    }
                }
            }
        }
        TPat::Err(inner) => {
            parts.push(format!("{v}.is_err"));
            if let Ty::Res(_, e) = ty {
                let t = pat_test(sigs, e, inner, &format!("{v}.as.err"));
                if t != "1" {
                    parts.push(t);
                }
            }
        }
    }
    match parts.len() {
        0 => "1".into(),
        1 => parts.pop().unwrap_or_default(),
        _ => parts
            .iter()
            .map(|p| format!("({p})"))
            .collect::<Vec<_>>()
            .join(" && "),
    }
}

/// The variables a pattern declares, with the C expression of the part of
/// `v` each one takes.
fn pat_binds(sigs: &Sigs, ty: &Ty, p: &TPat, v: &str, out: &mut Vec<(LocalId, String)>) {
    match p {
        TPat::Bind(id) => out.push((*id, v.to_string())),
        TPat::Variant(e, i, subs) => {
            let info = &sigs.enums[e.0];
            let vn = variant_c(&info.variants[*i].name);
            for (f, sp) in info.variants[*i].fields.iter().zip(subs) {
                pat_binds(
                    sigs,
                    &f.ty,
                    sp,
                    &format!("{v}.as.{vn}.{}", c_ident(&f.name)),
                    out,
                );
            }
        }
        TPat::Some(inner) => {
            if let Ty::Opt(t) = ty {
                pat_binds(sigs, t, inner, &opt_value(ty, v), out);
            }
        }
        TPat::Ok(inner) => {
            if let Ty::Res(t, _) = ty {
                pat_binds(sigs, t, inner, &format!("{v}.as.ok"), out);
            }
        }
        TPat::Err(inner) => {
            if let Ty::Res(_, e) = ty {
                pat_binds(sigs, e, inner, &format!("{v}.as.err"), out);
            }
        }
        _ => {}
    }
}

/// The C name of a module constant.
fn const_c_name(sigs: &Sigs, c: usize) -> String {
    let info = &sigs.consts[c];
    format!("{}_{}", sigs.modules[info.module].c_prefix, info.name)
}

/// Whether a module constant is kept in memory (a struct, an array or a
/// `str`) rather than written where it is used.
fn const_in_memory(sigs: &Sigs, c: usize) -> bool {
    matches!(
        sigs.consts[c].value,
        ConstVal::Str(_)
            | ConstVal::Zero
            | ConstVal::Struct(_)
            | ConstVal::Array(_)
            | ConstVal::Fn(_)
    )
}

/// The C initializer of a constant value of type `ty`.
fn const_init(sigs: &Sigs, ty: &Ty, v: &ConstVal) -> String {
    match (v, ty) {
        (ConstVal::Int(i), Ty::Int(it)) => int_lit(*it, *i),
        (ConstVal::Int(i), _) => format!("{i}"),
        (ConstVal::Float(f), Ty::Float(ft)) => float_lit(*ft, *f),
        (ConstVal::Float(f), _) => format!("{f:?}"),
        (ConstVal::Bool(b), _) => (if *b { "true" } else { "false" }).into(),
        (ConstVal::Str(bytes), _) => {
            format!("{{ (uint8_t *){}, {} }}", c_string(bytes), bytes.len())
        }
        (ConstVal::Fn(id), _) => format!("{{ {}, NULL }}", fn_thunk(sigs, *id)),
        (ConstVal::Struct(fields), Ty::Struct(s)) => {
            let info = &sigs.structs[s.0];
            let parts: Vec<String> = info
                .fields
                .iter()
                .zip(fields)
                .map(|(f, v)| match v {
                    Some(v) => const_init(sigs, &f.ty, v),
                    None => zero_init(&f.ty),
                })
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
        (ConstVal::Array(items), Ty::Array(elem, _)) => {
            let parts: Vec<String> = items.iter().map(|v| const_init(sigs, elem, v)).collect();
            format!("{{ {{ {} }} }}", parts.join(", "))
        }
        _ => zero_init(ty),
    }
}

fn zero_init(ty: &Ty) -> String {
    match ty {
        Ty::Struct(_)
        | Ty::Array(..)
        | Ty::Slice(..)
        | Ty::File
        | Ty::Opt(_)
        | Ty::Fn(_)
        | Ty::Dyn(..) => "{0}".into(),
        Ty::Bool => "false".into(),
        _ => "0".into(),
    }
}

/// The C expression that compares two values of the type (FR-038).
fn eq_expr(sigs: &Sigs, ty: &Ty, a: &str, b: &str) -> String {
    match ty {
        Ty::Enum(e) if !sigs.enums[e.0].has_data() => format!("({a} == {b})"),
        Ty::Opt(t) if t.is_slice() => format!(
            "(({a}.ptr == NULL) == ({b}.ptr == NULL) && {})",
            eq_expr(sigs, t, a, b)
        ),
        // Two references to the same value.
        Ty::Dyn(..) => format!("({a}.self == {b}.self)"),
        Ty::Struct(_) | Ty::Array(..) | Ty::Slice(..) | Ty::Enum(_) | Ty::Opt(_) => {
            format!("grz_eq_{}({a}, {b})", c_type(sigs, ty))
        }
        _ => format!("({a} == {b})"),
    }
}

/// Whether `grz_eq_<type>` is written for the type: never for a resource,
/// nor for a value that holds a view of resources, which no program can
/// compare either.
fn has_c_eq(sigs: &Sigs, ty: &Ty) -> bool {
    fn walk(sigs: &Sigs, ty: &Ty, seen: &mut Vec<Ty>) -> bool {
        if sigs.is_resource(ty) {
            return false;
        }
        match ty {
            Ty::Fn(_) => false,
            Ty::Slice(t, _) | Ty::Array(t, _) | Ty::Opt(t) => walk(sigs, t, seen),
            // A type inside itself, through a slice, is looked at once.
            Ty::Struct(_) | Ty::Enum(_) if seen.contains(ty) => true,
            Ty::Struct(s) => {
                seen.push(ty.clone());
                let mut fields = sigs.structs[s.0].fields.iter();
                own_eq(sigs, ty).is_some() || fields.all(|f| walk(sigs, &f.ty, seen))
            }
            Ty::Enum(e) => {
                seen.push(ty.clone());
                let mut fields = sigs.enums[e.0].variants.iter().flat_map(|v| &v.fields);
                fields.all(|f| walk(sigs, &f.ty, seen))
            }
            _ => true,
        }
    }
    walk(sigs, ty, &mut Vec::new())
}

/// The bytes and the count of the text `v`, as C places, when `ty` is one of
/// the two forms of `Text`.
fn text_parts(sigs: &Sigs, ty: &Ty, v: &str) -> Option<(String, String)> {
    let Ty::Struct(s) = ty else { return None };
    let info = &sigs.structs[s.0];
    let (d, c) = info.sequence.filter(|_| info.text)?;
    let bytes = match info.fields[d].ty {
        Ty::Array(..) => "data",
        _ => "ptr",
    };
    let (d, c) = (c_ident(&info.fields[d].name), c_ident(&info.fields[c].name));
    Some((format!("{v}.{d}.{bytes}"), format!("{v}.{c}")))
}

/// The `eq` a struct declares, or an `extend` gives it, for `Eq`.
fn own_eq(sigs: &Sigs, ty: &Ty) -> Option<usize> {
    let eq = crate::ifaces::core_id(crate::ifaces::Core::Eq);
    let declared = match ty {
        Ty::Struct(s) => sigs.structs[s.0].ifaces.iter().any(|d| d.iface == eq),
        _ => false,
    } || sigs.extends.iter().any(|x| x.ty == *ty && x.iface == eq);
    if !declared {
        return None;
    }
    let f = sigs.method_of(ty, "eq")?;
    (sigs.fns[f].params.len() == 2 && sigs.fns[f].unmet.is_none()).then_some(f)
}

/// The C declaration of a parameter.
fn param_c(sigs: &Sigs, p: &ParamInfo, name: &str) -> String {
    let t = c_type(sigs, &p.ty);
    if !p.by_pointer() {
        return format!("{t} {name}");
    }
    match p.mode {
        ParamMode::Ref => format!("{t} *restrict {name}"),
        _ => format!("const {t} *{name}"),
    }
}

/// The hash of the value `v` of type `ty`, as a C expression.
fn hash_expr(sigs: &Sigs, ty: &Ty, v: &str) -> String {
    if let Some(f) = sigs.method_of(ty, "hash") {
        let ct = c_type(sigs, ty);
        return format!("{}(&(({ct}[1]){{{v}}})[0])", sigs.fns[f].c_name);
    }
    match ty {
        Ty::Slice(..) => format!("grz_hash_bytes({v}.ptr, {v}.len * sizeof *{v}.ptr)"),
        Ty::Struct(_) | Ty::Array(..) | Ty::Opt(_) => {
            format!("grz_hash_{}({v})", c_type(sigs, ty))
        }
        Ty::Enum(e) if sigs.enums[e.0].has_data() => format!("grz_hash_{}({v})", c_type(sigs, ty)),
        Ty::Int(_) | Ty::Ranged(_) | Ty::Bool | Ty::Rune | Ty::Enum(_) => {
            format!("grz_hash_int((uint64_t)({v}))")
        }
        _ => {
            let ct = c_type(sigs, ty);
            format!("grz_hash_bytes(&(({ct}[1]){{{v}}})[0], sizeof({ct}))")
        }
    }
}

/// The hash functions of the structs, arrays and optionals whose `hash`
/// the program asks, each after those of its parts.
fn hash_fns(sigs: &Sigs, fns: &[TFn]) -> String {
    fn one(sigs: &Sigs, ty: &Ty, done: &mut HashSet<String>, out: &mut String) {
        if sigs.method_of(ty, "hash").is_some() {
            return;
        }
        let name = c_type(sigs, ty);
        let parts: Vec<(Ty, String)> = match ty {
            Ty::Struct(s) => sigs.structs[s.0]
                .fields
                .iter()
                .map(|f| (f.ty.clone(), format!("v.{}", c_ident(&f.name))))
                .collect(),
            Ty::Array(t, _) => vec![((**t).clone(), String::new())],
            Ty::Opt(t) => vec![((**t).clone(), String::new())],
            // The tag, then the fields of the variant it names.
            Ty::Enum(e) if sigs.enums[e.0].has_data() => sigs.enums[e.0]
                .variants
                .iter()
                .flat_map(|v| {
                    v.fields.iter().map(|f| {
                        (
                            f.ty.clone(),
                            format!("v.as.{}.{}", variant_c(&v.name), c_ident(&f.name)),
                        )
                    })
                })
                .collect(),
            _ => return,
        };
        if !done.insert(name.clone()) {
            return;
        }
        for (t, _) in &parts {
            one(sigs, t, done, out);
        }
        let body = match ty {
            _ if text_parts(sigs, ty, "v").is_some() => {
                let (p, n) = text_parts(sigs, ty, "v").unwrap_or_default();
                format!("h = grz_hash_bytes({p}, {n});")
            }
            Ty::Struct(_) => parts
                .iter()
                .map(|(t, v)| format!("h = grz_hash_mix(h, {});", hash_expr(sigs, t, v)))
                .collect::<Vec<_>>()
                .join(" "),
            Ty::Array(t, n) => format!(
                "for (size_t i = 0; i < {n}; i++) h = grz_hash_mix(h, {});",
                hash_expr(sigs, t, "v.data[i]")
            ),
            Ty::Enum(e) => {
                let info = &sigs.enums[e.0];
                let mut cases = String::new();
                for v in &info.variants {
                    let body: Vec<String> = v
                        .fields
                        .iter()
                        .map(|f| {
                            let place = format!("v.as.{}.{}", variant_c(&v.name), c_ident(&f.name));
                            format!("h = grz_hash_mix(h, {});", hash_expr(sigs, &f.ty, &place))
                        })
                        .collect();
                    if !body.is_empty() {
                        cases += &format!(
                            "case {}: {} break; ",
                            int_lit(info.tag_ty(), v.value),
                            body.join(" ")
                        );
                    }
                }
                format!(
                    "h = grz_hash_mix(h, (uint64_t)v.tag); switch (v.tag) {{ {cases}default: break; }}"
                )
            }
            Ty::Opt(t) => format!(
                "h = grz_hash_mix(h, {}); if ({}) h = grz_hash_mix(h, {});",
                opt_test(sigs, ty, "v", true),
                opt_test(sigs, ty, "v", true),
                hash_expr(sigs, t, &opt_value(ty, "v"))
            ),
            _ => String::new(),
        };
        let _ = writeln!(
            out,
            "static inline uint64_t grz_hash_{name}({name} v) {{ uint64_t h = GRZ_HASH0; (void)v; {body} return h; }}"
        );
    }
    let mut done = HashSet::new();
    let mut out = String::new();
    for f in fns {
        for t in &f.hashed {
            one(sigs, t, &mut done, &mut out);
        }
    }
    out
}

/// The parameters of a function of an interface as reached through a table:
/// the value as `void *`, then the others as written.
fn thunk_params(sigs: &Sigs, g: &crate::ifaces::IfaceFn) -> String {
    let first = if g.params[0].mode == ParamMode::Ref {
        "void *self"
    } else {
        "const void *self"
    };
    let mut ps = vec![first.to_string()];
    ps.extend(
        g.params[1..]
            .iter()
            .map(|p| param_c(sigs, p, &c_ident(&p.name))),
    );
    ps.join(", ")
}

/// The table of the functions of interface `i` for type `ty`.
fn vtable_name(sigs: &Sigs, ty: &Ty, i: usize) -> String {
    format!("grz_vt_{}__{}", sigs.iface_c(i), mangle(sigs, ty))
}

/// One table per (type, interface) a program turns into a `dyn`, each entry
/// a small function that gives the value its own type back.
fn vtables(sigs: &Sigs, fns: &[TFn]) -> String {
    let mut seen: Vec<(Ty, usize)> = Vec::new();
    for f in fns {
        for u in &f.dyn_uses {
            if !seen.contains(u) {
                seen.push(u.clone());
            }
        }
    }
    let mut out = String::new();
    for (ty, i) in &seen {
        let ct = c_type(sigs, ty);
        let table = vtable_name(sigs, ty, *i);
        let mut entries = Vec::new();
        for g in sigs.table_fns(*i) {
            let thunk = format!(
                "grz_th_{}__{}_{}",
                sigs.iface_c(*i),
                mangle(sigs, ty),
                g.name
            );
            let konst = if g.params[0].mode == ParamMode::Ref {
                ""
            } else {
                "const "
            };
            let me = format!("(({konst}{ct} *)self)");
            let rest: Vec<String> = g.params[1..].iter().map(|p| c_ident(&p.name)).collect();
            let body = match sigs.table_fn(ty, *i, g) {
                Some(m) => {
                    let mine = &sigs.fns[m].params[0];
                    let mut args = vec![if mine.by_pointer() {
                        me
                    } else {
                        format!("(*{me})")
                    }];
                    args.extend(rest);
                    let call = format!("{}({})", sigs.fns[m].c_name, args.join(", "));
                    if g.ret == Ty::Void {
                        format!("{call};")
                    } else {
                        format!("return {call};")
                    }
                }
                // `Show` on a value the language writes by itself.
                None => format!("(void)out; {}", print_call(sigs, ty, &format!("(*{me})"))),
            };
            let _ = writeln!(
                out,
                "static inline {} {thunk}({}) {{ {body} }}",
                c_type(sigs, &g.ret),
                thunk_params(sigs, g)
            );
            entries.push(thunk);
        }
        // An allocator of the library gives blocks the collections can
        // trust; the blocks of one the program writes are checked (R11).
        if sigs.is_mem_allocator(*i) {
            let std = matches!(ty, Ty::Struct(s)
                if crate::modules::is_std(&sigs.modules[sigs.structs[s.0].module].key));
            entries.push(if std { "true" } else { "false" }.to_string());
        }
        let _ = writeln!(
            out,
            "static const struct grz_vt_{} {table} = {{ {} }};",
            sigs.iface_c(*i),
            entries.join(", ")
        );
    }
    out
}

/// The parameters of a function reached through a `fn`: what it captured,
/// then the ones of its type.
fn fn_params(sigs: &Sigs, f: &FnTy) -> String {
    let mut ps = vec!["void *env".to_string()];
    for (k, (mode, ty)) in f.params.iter().enumerate() {
        ps.push(param_c(sigs, &value_param(*mode, ty), &format!("a{k}")));
    }
    ps.join(", ")
}

/// A parameter of a `fn` type, which has no name.
fn value_param(mode: ParamMode, ty: &Ty) -> ParamInfo {
    ParamInfo {
        name: "_".into(),
        ty: ty.clone(),
        mode,
        span: Span::default(),
        mode_span: None,
        captured: false,
    }
}

/// The function a `fn` calls for the closure `id`.
fn fn_thunk(sigs: &Sigs, id: usize) -> String {
    format!("{}_call", sigs.structs[id].c_name)
}

/// What a closure passes its function for each thing it captured, from the
/// closure itself.
fn captures(sigs: &Sigs, id: usize, me: &str) -> Vec<String> {
    let arg = |f: &crate::sigs::FieldInfo| {
        let n = c_ident(&f.name);
        match f.ty {
            Ty::Ref(..) => format!("{me}.{n}"),
            _ => format!("&{me}.{n}"),
        }
    };
    sigs.structs[id].fields.iter().map(arg).collect()
}

/// One function per closure, or function given by its name, that a program
/// turns into a `fn`.
fn fn_thunks(sigs: &Sigs, fns: &[TFn]) -> String {
    fn constant(v: &ConstVal, out: &mut Vec<usize>) {
        match v {
            ConstVal::Fn(id) => out.push(*id),
            ConstVal::Array(items) => items.iter().for_each(|x| constant(x, out)),
            ConstVal::Struct(items) => items.iter().flatten().for_each(|x| constant(x, out)),
            _ => {}
        }
    }
    let mut ids: Vec<usize> = Vec::new();
    for f in fns {
        for u in &f.fn_uses {
            if let Ty::Struct(s) = u {
                ids.push(s.0);
            }
        }
    }
    sigs.consts
        .iter()
        .for_each(|c| constant(&c.value, &mut ids));
    ids.sort_unstable();
    ids.dedup();
    let mut out = String::new();
    for id in ids {
        let info = &sigs.structs[id];
        let Some(c) = &info.closure else { continue };
        let me = format!("(*({} *)env)", info.c_name);
        let mut args = captures(sigs, id, &me);
        args.extend((0..c.sig.params.len()).map(|k| format!("a{k}")));
        let call = format!("{}({})", sigs.fns[c.f].c_name, args.join(", "));
        let body = match (&c.sig.ret, info.fields.is_empty()) {
            (Ty::Void, true) => format!("(void)env; {call};"),
            (Ty::Void, false) => format!("{call};"),
            (_, true) => format!("(void)env; return {call};"),
            (_, false) => format!("return {call};"),
        };
        let _ = writeln!(
            out,
            "static inline {} {}({}) {{ {body} }}",
            c_type(sigs, &c.sig.ret),
            fn_thunk(sigs, id),
            fn_params(sigs, &c.sig)
        );
        // For a `Closure<F, N>`, which does not know what it carries.
        if sigs.is_resource(&Ty::Struct(crate::types::StructId(id))) {
            let _ = writeln!(
                out,
                "static inline void {0}_end(void *env) {{ grz_drop_{0}(({0} *)env); }}",
                info.c_name
            );
        }
    }
    out
}

/// The internal header: every struct and array type in dependency order, a
/// zero value for each, and every function prototype.
fn header(sigs: &Sigs, fns: &[TFn]) -> String {
    let mut types: Vec<Ty> = Vec::new();
    // An instance that checks a template on its own, or that depends on the
    // parameters of another template, is never emitted.
    let abstract_struct = |s: &crate::sigs::StructInfo| {
        s.inst.is_some_and(|i| !sigs.instances[i].emitted())
            || s.closure
                .as_ref()
                .and_then(|c| c.home)
                .is_some_and(|f| sigs.abstract_inst(f))
    };
    for s in sigs.structs.iter().filter(|s| !abstract_struct(s)) {
        types.extend(s.fields.iter().map(|f| f.ty.clone()));
    }
    for (i, s) in sigs.structs.all() {
        if !abstract_struct(s) {
            types.push(Ty::Struct(crate::types::StructId(i)));
        }
    }
    for (i, e) in sigs.enums.iter().enumerate() {
        for v in &e.variants {
            types.extend(v.fields.iter().map(|f| f.ty.clone()));
        }
        types.push(Ty::Enum(crate::types::EnumId(i)));
    }
    // A test that the build left out leaves no trace in the program (FR-004).
    let left_out = |id: usize| {
        (sigs.fns[id].test.is_some() && !fns.iter().any(|f| f.id == id))
            || sigs.abstract_inst(id)
            || sigs.fns[id].iface.is_some()
            || sigs.fns[id].unmet.is_some()
    };
    for (id, f) in sigs.fns.all() {
        if left_out(id) {
            continue;
        }
        types.push(f.ret.clone());
        types.extend(f.params.iter().map(|p| p.ty.clone()));
    }
    for f in fns {
        types.extend(f.locals.iter().map(|l| l.ty.clone()));
        collect_types(&f.body, &mut types);
    }
    for c in &sigs.consts {
        types.push(c.ty.clone());
    }
    let mut done: HashSet<String> = HashSet::new();
    let mut defs = Defs::default();
    for t in &types {
        define(sigs, t, &mut done, &mut defs);
        while let Some(t) = defs.later.pop() {
            define(sigs, &t, &mut done, &mut defs);
        }
    }
    let mut out = String::from("/* Generated by the Grizzly compiler: types and prototypes. */\n");
    out += "#ifndef GRZ_PROGRAM_H\n#define GRZ_PROGRAM_H\n#include \"grz_rt.h\"\n\n";
    for s in sigs.structs.iter().filter(|s| !abstract_struct(s)) {
        let _ = writeln!(out, "typedef struct {0} {0};", s.c_name);
    }
    out += &defs.types;
    out += &defs.prototypes;
    out += &defs.functions;
    out.push('\n');
    for (c, info) in sigs.consts.iter().enumerate() {
        if const_in_memory(sigs, c) {
            let _ = writeln!(
                out,
                "extern const {} {};",
                c_type(sigs, &info.ty),
                const_c_name(sigs, c)
            );
        }
    }
    for (s, info) in sigs.structs.iter().enumerate() {
        if info.pool {
            let name = sigs.pool_c_name(StructId(s));
            let _ = writeln!(out, "extern {} {name};", info.c_name);
        }
    }
    for (id, f) in sigs.fns.all() {
        if left_out(id) {
            continue;
        }
        let _ = writeln!(out, "{};", prototype(sigs, f));
        if !f.contract.is_empty() {
            let _ = writeln!(out, "{};", where_prototype(sigs, f));
        }
    }
    out += &hash_fns(sigs, fns);
    out += &vtables(sigs, fns);
    out += &fn_thunks(sigs, fns);
    out
}

/// The types of the program in C, and the functions the compiler writes for
/// them, which come after every type and may call one another.
#[derive(Default)]
struct Defs {
    types: String,
    prototypes: String,
    functions: String,
    /// Types that have only their name so far.
    later: Vec<Ty>,
}

impl std::fmt::Write for Defs {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.types.write_str(s)
    }
}

impl Defs {
    /// A function, `static inline ... { ... }`.
    fn function(&mut self, text: String) {
        let head = text.split(" {").next().unwrap_or_default();
        self.prototype(head);
        self.functions += &text;
        self.functions.push('\n');
    }

    fn prototype(&mut self, head: &str) {
        self.prototypes += head;
        self.prototypes += ";\n";
    }
}

/// The name of a type, for what only points to it. The type comes later.
fn name_only(sigs: &Sigs, ty: &Ty, done: &mut HashSet<String>, out: &mut Defs) {
    match ty {
        Ty::Opt(t) if t.is_slice() || matches!(**t, Ty::Ref(..)) => {
            name_only(sigs, t, done, out);
        }
        Ty::Ref(t, _) => name_only(sigs, t, done, out),
        Ty::Enum(e) if !sigs.enums[e.0].has_data() => define(sigs, ty, done, out),
        // Every struct has its name from the start.
        Ty::Struct(_) => out.later.push(ty.clone()),
        Ty::Enum(_)
        | Ty::Array(..)
        | Ty::Slice(..)
        | Ty::Opt(_)
        | Ty::Res(..)
        | Ty::Fn(_)
        | Ty::Dyn(..) => {
            let name = c_type(sigs, ty);
            if name != "grz_sl_u8" && !done.contains(&name) {
                let _ = writeln!(out, "typedef struct {name} {name};");
            }
            out.later.push(ty.clone());
        }
        _ => {}
    }
}

fn define(sigs: &Sigs, ty: &Ty, done: &mut HashSet<String>, out: &mut Defs) {
    let name = c_type(sigs, ty);
    match ty {
        Ty::Fn(f) => {
            if !done.insert(name.clone()) {
                return;
            }
            define(sigs, &f.ret, done, out);
            for (_, t) in &f.params {
                define(sigs, t, done, out);
            }
            let _ = writeln!(
                out,
                "typedef struct {name} {{ {} (*call)({}); void *env; }} {name};",
                c_type(sigs, &f.ret),
                fn_params(sigs, f)
            );
        }
        // The table of an interface's functions, and the reference that
        // carries one: `{ self, vt }` (Chapter 18).
        Ty::Dyn(i, _) => {
            if !done.insert(name.clone()) {
                return;
            }
            let fns = sigs.table_fns(*i);
            for g in fns {
                define(sigs, &g.ret, done, out);
                for p in &g.params[1..] {
                    define(sigs, &p.ty, done, out);
                }
            }
            let vt = format!("grz_vt_{}", sigs.iface_c(*i));
            let _ = writeln!(out, "struct {vt} {{");
            for g in fns {
                let _ = writeln!(
                    out,
                    "    {} (*{})({});",
                    c_type(sigs, &g.ret),
                    c_ident(&g.name),
                    thunk_params(sigs, g)
                );
            }
            if sigs.is_mem_allocator(*i) {
                let _ = writeln!(out, "    bool grz_std;");
            }
            let _ = writeln!(out, "}};");
            let _ = writeln!(
                out,
                "typedef struct {name} {{ void *self; const struct {vt} *vt; }} {name};"
            );
        }
        Ty::Struct(s) if sigs.structs[s.0].kept.is_some() => {
            if done.insert(name.clone()) {
                define_kept(sigs, &sigs.structs[s.0], done, out);
            }
        }
        Ty::Struct(s) => {
            if !done.insert(name.clone()) {
                return;
            }
            let info = &sigs.structs[s.0];
            for f in &info.fields {
                define(sigs, &f.ty, done, out);
            }
            let _ = writeln!(out, "struct {name} {{");
            for f in &info.fields {
                let _ = writeln!(out, "    {} {};", c_type(sigs, &f.ty), c_ident(&f.name));
            }
            // C has no empty struct.
            if info.fields.is_empty() {
                let _ = writeln!(out, "    char grz_none;");
            }
            // Whether a value is here: `take` and a move leave zero.
            if info.drops {
                let _ = writeln!(out, "    bool grz_live;");
            }
            let _ = writeln!(out, "}};");
            let mut fix = Vec::new();
            zero_fix(sigs, ty, "z", &mut fix);
            let _ = writeln!(
                out,
                "static inline {name} grz_zero_{name}(void) {{ {name} z; memset(&z, 0, sizeof z); {}return z; }}",
                fix.iter().map(|l| format!("{l} ")).collect::<String>()
            );
            if !sigs.is_resource(ty) {
                if !has_c_eq(sigs, ty) {
                    return;
                }
                let tests: Vec<String> = info
                    .fields
                    .iter()
                    .map(|f| {
                        let n = c_ident(&f.name);
                        eq_expr(sigs, &f.ty, &format!("a.{n}"), &format!("b.{n}"))
                    })
                    .collect();
                let mut body = if tests.is_empty() {
                    "true".to_string()
                } else {
                    tests.join(" && ")
                };
                // A struct that declares `Eq` compares with its own `eq`,
                // also as a field of another (Chapter 18).
                if let Some(f) = own_eq(sigs, ty) {
                    out.prototype(&prototype(sigs, &sigs.fns[f]));
                    body = format!("{}(&a, &b)", sigs.fns[f].c_name);
                } else if let (Some((p, n)), Some((q, m))) =
                    (text_parts(sigs, ty, "a"), text_parts(sigs, ty, "b"))
                {
                    body = format!("{n} == {m} && grz_same({p}, {q}, {n})");
                }
                out.function(format!(
                    "static inline bool grz_eq_{name}({name} a, {name} b) {{ (void)a; (void)b; return {body}; }}"));
            } else {
                // The fields end from the last to the first (Chapter 24).
                let mut drops: Vec<String> = info
                    .fields
                    .iter()
                    .rev()
                    .filter(|f| sigs.is_resource(&f.ty))
                    .map(|f| {
                        format!(
                            "grz_drop_{}(&x->{});",
                            c_type(sigs, &f.ty),
                            c_ident(&f.name)
                        )
                    })
                    .collect();
                // `@release(f)` runs first, while the fields still hold.
                if let Some(f) = info.release.as_ref().and_then(|n| info.fns.get(n)) {
                    out.prototype(&prototype(sigs, &sigs.fns[*f]));
                    drops.insert(0, format!("{}(x);", sigs.fns[*f].c_name));
                }
                if let Some(f) = info.fns.get("drop").filter(|_| info.drops) {
                    out.prototype(&prototype(sigs, &sigs.fns[*f]));
                    let own = format!(
                        "if (x->grz_live) {{ {}(x); x->grz_live = false; }}",
                        sigs.fns[*f].c_name
                    );
                    drops.insert(0, own);
                }
                // A type with `Linear` and nothing to release.
                if drops.is_empty() {
                    drops.push("(void)x;".into());
                }
                out.function(format!(
                    "static inline void grz_drop_{name}({name} *x) {{ {} }}",
                    drops.join(" ")
                ));
            }
        }
        Ty::Array(elem, n) => {
            if !done.insert(name.clone()) {
                return;
            }
            define(sigs, elem, done, out);
            let e = c_type(sigs, elem);
            let _ = writeln!(out, "typedef struct {name} {{ {e} data[{n}]; }} {name};");
            let mut fix = Vec::new();
            zero_fix(sigs, ty, "z", &mut fix);
            let _ = writeln!(
                out,
                "static inline {name} grz_zero_{name}(void) {{ {name} z; memset(&z, 0, sizeof z); {}return z; }}",
                fix.iter().map(|l| format!("{l} ")).collect::<String>()
            );
            if sigs.is_resource(elem) {
                out.function(format!(
                    "static inline void grz_drop_{name}({name} *x) {{ for (size_t i = 0; i < {n}; i++) grz_drop_{e}(&x->data[i]); }}"));
            } else if has_c_eq(sigs, elem) {
                let test = eq_expr(sigs, elem, "a.data[i]", "b.data[i]");
                out.function(format!(
                    "static inline bool grz_eq_{name}({name} a, {name} b) {{ for (size_t i = 0; i < {n}; i++) if (!{test}) return false; return true; }}"));
            }
        }
        Ty::Slice(elem, _) => {
            if !done.insert(name.clone()) {
                return;
            }
            // A slice is only a pointer to its elements, so it comes before
            // them: a struct may have a slice of itself.
            name_only(sigs, elem, done, out);
            let e = c_type(sigs, elem);
            if name != "grz_sl_u8" {
                let _ = writeln!(
                    out,
                    "typedef struct {name} {{ {e} *ptr; size_t len; }} {name};"
                );
            }
            if name == "grz_sl_u8" {
                out.function(format!(
                    "static inline bool grz_eq_{name}({name} a, {name} b) {{ return a.len == b.len && grz_same(a.ptr, b.ptr, a.len); }}"));
            } else if has_c_eq(sigs, elem) {
                let test = eq_expr(sigs, elem, "a.ptr[i]", "b.ptr[i]");
                out.function(format!(
                    "static inline bool grz_eq_{name}({name} a, {name} b) {{ if (a.len != b.len) return false; for (size_t i = 0; i < a.len; i++) if (!{test}) return false; return true; }}"));
            }
        }
        Ty::Enum(e) => {
            if !done.insert(name.clone()) {
                return;
            }
            define_enum(sigs, *e, &name, done, out);
        }
        Ty::Opt(inner) => {
            define(sigs, inner, done, out);
            if inner.is_slice() || matches!(**inner, Ty::Ref(..)) || !done.insert(name.clone()) {
                return;
            }
            let t = c_type(sigs, inner);
            let handle = is_handle(sigs, inner);
            let some = if handle { "" } else { "bool some; " };
            let _ = writeln!(out, "typedef struct {name} {{ {some}{t} value; }} {name};");
            let _ = writeln!(
                out,
                "static inline {name} grz_zero_{name}(void) {{ {name} z; memset(&z, 0, sizeof z); return z; }}"
            );
            if sigs.is_resource(inner) {
                out.function(format!(
                    "static inline void grz_drop_{name}({name} *x) {{ if (x->some) grz_drop_{t}(&x->value); }}"));
            } else if has_c_eq(sigs, inner) {
                let test = eq_expr(sigs, inner, "a.value", "b.value");
                if handle {
                    out.function(format!(
                        "static inline bool grz_eq_{name}({name} a, {name} b) {{ return {test}; }}"
                    ));
                    return;
                }
                out.function(format!(
                    "static inline bool grz_eq_{name}({name} a, {name} b) {{ if (a.some != b.some) return false; return !a.some || {test}; }}"));
            }
        }
        Ty::Res(ok, err) => {
            define(sigs, ok, done, out);
            define(sigs, err, done, out);
            if !done.insert(name.clone()) {
                return;
            }
            let e = c_type(sigs, err);
            let members = if **ok == Ty::Void {
                format!("{e} err;")
            } else {
                format!("{} ok; {e} err;", c_type(sigs, ok))
            };
            let _ = writeln!(
                out,
                "typedef struct {name} {{ bool is_err; union {{ {members} }} as; }} {name};"
            );
            let _ = writeln!(
                out,
                "static inline {name} grz_zero_{name}(void) {{ {name} z; memset(&z, 0, sizeof z); return z; }}"
            );
            if sigs.is_resource(ty) {
                let mut parts = Vec::new();
                if sigs.is_resource(ok) {
                    parts.push(format!(
                        "if (!x->is_err) grz_drop_{}(&x->as.ok);",
                        c_type(sigs, ok)
                    ));
                }
                if sigs.is_resource(err) {
                    parts.push(format!("if (x->is_err) grz_drop_{e}(&x->as.err);"));
                }
                out.function(format!(
                    "static inline void grz_drop_{name}({name} *x) {{ {} }}",
                    parts.join(" ")
                ));
            }
        }
        // Only the name of what a reference points to is needed here; the
        // structs of the program have theirs from the start.
        Ty::Ref(t, _) => match &**t {
            Ty::Enum(e) if !sigs.enums[e.0].has_data() => define(sigs, t, done, out),
            Ty::Opt(x) if x.is_slice() || matches!(**x, Ty::Ref(..)) => define(sigs, x, done, out),
            Ty::Array(..) | Ty::Slice(..) | Ty::Opt(_) | Ty::Enum(_) | Ty::Fn(_) | Ty::Dyn(..) => {
                let c = c_type(sigs, t);
                if c != "grz_sl_u8" && !done.contains(&c) {
                    let _ = writeln!(out, "typedef struct {c} {c};");
                }
            }
            _ => {}
        },
        _ => {}
    }
}

/// The C of a `Closure<F, N>` (ADR-0039): the function to call, the one that
/// cleans up what is carried, or none, and the bytes, which start where any
/// type may.
fn define_kept(
    sigs: &Sigs,
    info: &crate::sigs::StructInfo,
    done: &mut HashSet<String>,
    out: &mut Defs,
) {
    let Some(k) = &info.kept else { return };
    let name = &info.c_name;
    define(sigs, &Ty::Fn(Box::new(k.sig.clone())), done, out);
    let _ = writeln!(
        out,
        "struct {name} {{\n    {} (*call)({});\n    void (*drop)(void *);\n    _Alignas(8) unsigned char data[{}];\n}};",
        c_type(sigs, &k.sig.ret),
        fn_params(sigs, &k.sig),
        k.room.unwrap_or(0).max(1)
    );
    let _ = writeln!(
        out,
        "static inline {name} grz_zero_{name}(void) {{ {name} z; memset(&z, 0, sizeof z); return z; }}"
    );
    out.function(format!(
        "static inline void grz_drop_{name}({name} *x) {{ if (x->drop) x->drop(x->data); }}"
    ));
}

/// The C type of an enum (FR-010): a small integer when no variant carries
/// data, otherwise a tag followed by a union. With it, its zero value, its
/// comparison or cleanup, its writer for `{}` and `Type.from`.
fn define_enum(
    sigs: &Sigs,
    e: crate::types::EnumId,
    name: &str,
    done: &mut HashSet<String>,
    out: &mut Defs,
) {
    let info = &sigs.enums[e.0];
    let ty = Ty::Enum(e);
    for v in &info.variants {
        for f in &v.fields {
            define(sigs, &f.ty, done, out);
        }
    }
    let tag_c = int_c(info.tag_ty());
    let lit = |v: i128| int_lit(info.tag_ty(), v);
    // The tag, as a C expression on a value `x`.
    let tag_of = |x: &str| {
        if info.has_data() {
            format!("{x}.tag")
        } else {
            x.to_string()
        }
    };
    if info.has_data() {
        let _ = writeln!(
            out,
            "typedef struct {name} {{\n    {tag_c} tag;\n    union {{"
        );
        for v in info.variants.iter().filter(|v| !v.fields.is_empty()) {
            let fields: Vec<String> = v
                .fields
                .iter()
                .map(|f| format!("{} {};", c_type(sigs, &f.ty), c_ident(&f.name)))
                .collect();
            let _ = writeln!(
                out,
                "        struct {{ {} }} {};",
                fields.join(" "),
                variant_c(&v.name)
            );
        }
        let _ = writeln!(out, "    }} as;\n}} {name};");
    } else {
        let _ = writeln!(out, "typedef {tag_c} {name};");
    }
    // The variants by number, for the debugger's scripts (research.md R6).
    let table: Vec<String> = info
        .variants
        .iter()
        .map(|v| format!("{}:{}:{}", v.value, v.name, variant_c(&v.name)))
        .collect();
    let _ = writeln!(
        out,
        "#ifdef GRZ_DEBUG\nstatic const char grz_dbg_{name}[] __attribute__((used)) = \"{}|{}\";\n#endif",
        info.name,
        table.join(",")
    );
    let mut fix = Vec::new();
    zero_fix(sigs, &ty, "z", &mut fix);
    let _ = writeln!(
        out,
        "static inline {name} grz_zero_{name}(void) {{ {name} z; memset(&z, 0, sizeof z); {}return z; }}",
        fix.iter().map(|l| format!("{l} ")).collect::<String>()
    );
    // One `case` per variant with data, with the statements for its fields.
    let per_variant = |each: &dyn Fn(&crate::sigs::FieldInfo, String) -> Option<String>,
                       x: &str| {
        let mut cases = String::new();
        for v in &info.variants {
            let vn = variant_c(&v.name);
            let body: Vec<String> = v
                .fields
                .iter()
                .rev()
                .filter_map(|f| each(f, format!("{x}.as.{vn}.{}", c_ident(&f.name))))
                .collect();
            if !body.is_empty() {
                cases += &format!("case {}: {} break; ", lit(v.value), body.join(" "));
            }
        }
        cases
    };
    if sigs.is_resource(&ty) {
        let cases = per_variant(
            &|f, place| {
                sigs.is_resource(&f.ty)
                    .then(|| format!("grz_drop_{}(&{place});", c_type(sigs, &f.ty)))
            },
            "(*x)",
        );
        out.function(format!(
            "static inline void grz_drop_{name}({name} *x) {{ switch (x->tag) {{ {cases}default: break; }} }}"));
    } else if info.has_data() && has_c_eq(sigs, &ty) {
        let cases = per_variant(
            &|f, place| {
                let other = place.replacen("a.", "b.", 1);
                Some(format!(
                    "if (!{}) return false;",
                    eq_expr(sigs, &f.ty, &place, &other)
                ))
            },
            "a",
        );
        out.function(format!(
            "static inline bool grz_eq_{name}({name} a, {name} b) {{ if (a.tag != b.tag) return false; switch (a.tag) {{ {cases}default: break; }} return true; }}"));
    }
    // `grz_print_` writes to standard output and `grz_eprint_` to
    // standard error, for an error that reaches `main`.
    for w in ["print", "eprint"] {
        if !printable(sigs, &ty) {
            break;
        }
        let mut cases = String::new();
        for v in &info.variants {
            let text = format!("{}.{}", info.name, v.name);
            let mut body = format!(
                "grz_{w}_text({}, {});",
                c_string(text.as_bytes()),
                text.len()
            );
            if !v.fields.is_empty() {
                body += &format!(" grz_{w}_text(\"(\", 1);");
                let vn = variant_c(&v.name);
                for (k, f) in v.fields.iter().enumerate() {
                    if k > 0 {
                        body += &format!(" grz_{w}_text(\", \", 2);");
                    }
                    let place = format!("x.as.{vn}.{}", c_ident(&f.name));
                    body += " ";
                    body += &print_call_to(sigs, &f.ty, &place, w);
                }
                body += &format!(" grz_{w}_text(\")\", 1);");
            }
            cases += &format!("case {}: {body} break; ", lit(v.value));
        }
        out.function(format!(
            "static inline void grz_{w}_{name}({name} x) {{ switch ({}) {{ {cases}default: break; }} }}",
            tag_of("x")));
    }
    if let Some(repr) = info.repr {
        let opt = Ty::Opt(Box::new(ty.clone()));
        define(sigs, &opt, done, out);
        let o = c_type(sigs, &opt);
        let mut cases = String::new();
        for v in &info.variants {
            let value = if info.has_data() {
                format!(
                    "{{ {name} v = grz_zero_{name}(); v.tag = {}; r.value = v; }}",
                    lit(v.value)
                )
            } else {
                format!("r.value = {};", lit(v.value))
            };
            cases += &format!(
                "case {}: r.some = true; {value} break; ",
                int_lit(repr, v.value)
            );
        }
        let _ = writeln!(
            out,
            "static inline {o} grz_from_{name}({} n) {{ {o} r = grz_zero_{o}(); switch (n) {{ {cases}default: break; }} return r; }}",
            int_c(repr)
        );
    }
}

/// Whether `{}` writes values of the type.
fn printable(sigs: &Sigs, ty: &Ty) -> bool {
    match ty {
        Ty::Int(_) | Ty::Float(_) | Ty::Bool | Ty::Rune => true,
        Ty::Slice(..) => *ty == Ty::str(),
        Ty::Enum(e) => sigs.enums[e.0]
            .variants
            .iter()
            .all(|v| v.fields.iter().all(|f| printable(sigs, &f.ty))),
        _ => false,
    }
}

/// The C statement that writes a value for `{}`.
fn print_call(sigs: &Sigs, ty: &Ty, s: &str) -> String {
    print_call_to(sigs, ty, s, "print")
}

/// The same with the format after the `:` of the braces.
fn print_form(sigs: &Sigs, ty: &Ty, s: &str, form: Form, w: &str) -> String {
    match (form, ty) {
        (Form::Plain, _) => print_call_to(sigs, ty, s, w),
        (Form::Hex(n), _) => format!("grz_{w}_x((uint64_t){s}, {n});"),
        (Form::Letter, Ty::Rune) => format!("grz_{w}_rune({s});"),
        (Form::Letter, _) => format!("grz_{w}_c({s});"),
    }
}

/// The call that writes a value with the writers `grz_<w>_`.
fn print_call_to(sigs: &Sigs, ty: &Ty, s: &str, w: &str) -> String {
    match ty {
        Ty::Int(it) if it.signed() => format!("grz_{w}_s((int64_t){s});"),
        Ty::Int(_) => format!("grz_{w}_u((uint64_t){s});"),
        Ty::Bool => format!("grz_{w}_bool({s});"),
        Ty::Rune => format!("grz_{w}_rune({s});"),
        Ty::Slice(..) => format!("grz_{w}_str({s});"),
        Ty::Enum(_) => format!("grz_{w}_{}({s});", c_type(sigs, ty)),
        _ => format!("grz_{w}_f((double){s});"),
    }
}

/// The entry point of the test program (research.md R1): `--grz-list` writes
/// the full name of every test, one per line, and a full name runs that test.
/// A `void!E` test that fails writes `returned` and the error, and exits with
/// 1; a trap or a false `assert` exits with 101 on its own. A test that
/// receives bytes runs through a function of one slice, with the input of the
/// file named after it, or under the search of `--fuzz` (Chapter 20).
fn test_main(sigs: &Sigs, ends: &str) -> String {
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
                "        if (strcmp(argv[2], {}) == 0) return grz_fuzz_main(grz_bytes_{id}, argv);",
                c_string(name.as_bytes())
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

/// The types that appear only inside expressions, such as the slices that
/// `a[i..j]` makes.
fn collect_types(stmts: &[TStmt], out: &mut Vec<Ty>) {
    each_expr(stmts, &mut |e| out.push(e.ty.clone()));
}

fn prototype(sigs: &Sigs, f: &crate::sigs::FnInfo) -> String {
    let params = if f.params.is_empty() {
        "void".to_string()
    } else {
        f.params
            .iter()
            .map(|p| param_c(sigs, p, &c_ident(&p.name)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!("GRZ_FN {} {}({params})", c_type(sigs, &f.ret), f.c_name)
}

/// The form of a function of the library that takes the line of the program
/// that calls it (`Sites`).
fn placed_prototype(sigs: &Sigs, f: &crate::sigs::FnInfo) -> String {
    let params: String = f
        .params
        .iter()
        .map(|p| format!(", {}", param_c(sigs, p, &c_ident(&p.name))))
        .collect();
    format!(
        "GRZ_FN {} {}_at(grz_site_t grz_here{params})",
        c_type(sigs, &f.ret),
        f.c_name
    )
}

/// The C function that tests the contract of `f`: it takes the same
/// parameters and is called before every call of `f` (Chapter 12).
fn where_prototype(sigs: &Sigs, f: &crate::sigs::FnInfo) -> String {
    let params = if f.params.is_empty() {
        "void".to_string()
    } else {
        f.params
            .iter()
            .map(|p| param_c(sigs, p, &c_ident(&p.name)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!("GRZ_FN bool {}_where({params})", f.c_name)
}

/// A C text literal and its length in bytes.
fn c_string(bytes: &[u8]) -> String {
    let mut s = String::from("\"");
    for &b in bytes {
        match b {
            b'"' => s += "\\\"",
            b'\\' => s += "\\\\",
            b'?' => s += "\\?",
            b'\n' => s += "\\n",
            b'\t' => s += "\\t",
            b'\r' => s += "\\r",
            0x20..=0x7e => s.push(b as char),
            _ => {
                let _ = write!(s, "\\{b:03o}");
            }
        }
    }
    s.push('"');
    s
}

fn int_lit(it: IntTy, v: i128) -> String {
    let t = int_c(it);
    if v < 0 {
        if v == i64::MIN as i128 {
            format!("(({t})INT64_MIN)")
        } else {
            format!("(({t})-INT64_C({}))", -v)
        }
    } else if v <= i32::MAX as i128 {
        format!("(({t}){v})")
    } else {
        format!("(({t})UINT64_C({v}))")
    }
}

fn float_lit(ft: FloatTy, v: f64) -> String {
    let mut s = format!("{v:?}");
    if !s.contains(['.', 'e', 'E']) {
        s += ".0";
    }
    match ft {
        FloatTy::F32 => format!("{s}f"),
        FloatTy::F64 => s,
    }
}

/// Whether the expression names a place in memory.
fn is_place(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Local(_) | TExprKind::Global(_) | TExprKind::Stored(..) => true,
        TExprKind::Field(b, _) => is_place(b),
        TExprKind::Index { base, .. } => base.ty.is_slice() || is_place(base),
        _ => false,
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
    let mut e = FnEmitter {
        sigs,
        f,
        sources,
        sites,
        out: String::new(),
        indent: 1,
        tmp: 0,
        at: head.clone(),
        fresh_at: false,
        scopes: vec![(false, Vec::new())],
        tries: Vec::new(),
        report: Vec::new(),
        spec: None,
        roomy: HashSet::new(),
        shared: HashMap::new(),
        sink_on: None,
        sink_own: None,
        here: sites.placed.contains(&f.id),
    };
    if e.here {
        e.line("(void)grz_here;");
    }
    for (&p, info) in f.params.iter().zip(&info.params) {
        let l = &f.locals[p];
        let name = l.c_name.clone();
        e.line(&format!("(void){name};"));
        if !l.by_ref && info.mode == ParamMode::Value && sigs.is_resource(&l.ty) {
            e.scopes[0].1.push(Exit::Drop(name, l.ty.clone()));
        }
    }
    if ASSUME_FIELDS {
        e.assume_fields(fields);
    }
    e.stmts(&f.body);
    e.drop_scope(0);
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
    if !sites.placed.contains(&f.id) {
        return format!("{head}\nGRZ_FN {ret} {name}({params}) {{\n{}}}\n", e.out);
    }
    // Two forms: with the line of the call, and with the one `grz_site` has.
    let names: String = f
        .params
        .iter()
        .map(|&p| format!(", {}", f.locals[p].c_name))
        .collect();
    let rest = if f.params.is_empty() {
        String::new()
    } else {
        format!(", {params}")
    };
    let back = if info.ret == Ty::Void { "" } else { "return " };
    format!(
        "{head}\nGRZ_FN {ret} {name}_at(grz_site_t grz_here{rest}) {{\n{}}}\n\
         GRZ_FN {ret} {name}({params}) {{ {back}{name}_at(grz_site{names}); }}\n",
        e.out
    )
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
    let mut e = FnEmitter {
        sigs,
        f,
        sources,
        sites,
        out: String::new(),
        indent: 1,
        tmp: 0,
        at: head.clone(),
        fresh_at: false,
        scopes: vec![(false, Vec::new())],
        tries: Vec::new(),
        report: Vec::new(),
        spec: None,
        roomy: HashSet::new(),
        shared: HashMap::new(),
        sink_on: None,
        sink_own: None,
        here: false,
    };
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
    Drop(String, Ty),
    /// A resource that an expression being computed has not taken yet.
    Part(String, Ty),
    Defer(Box<TStmt>),
}

/// A `try` whose `else` handles the error: how many exits its block had when
/// it began.
#[derive(Clone)]
struct Handled {
    exits: usize,
}

struct FnEmitter<'a> {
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

/// Whether an expression has no effect and cannot trap except by overflow,
/// so it may be computed on the side that is not taken (FR-002).
fn pure(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Int(_) | TExprKind::Bool(_) | TExprKind::Local(_) => {
            matches!(e.ty, Ty::Int(_) | Ty::Bool | Ty::Rune)
        }
        TExprKind::Widen(x) => pure(x),
        TExprKind::Unary(_, x, _) => pure(x),
        TExprKind::Binary(op, a, b, _) => {
            let operands = pure(a) && pure(b);
            match op {
                BinOp::Div | BinOp::Rem => {
                    // Only by a constant that can neither be zero nor
                    // overflow a signed division.
                    operands && matches!(b.kind, TExprKind::Int(k) if k != 0 && k != -1)
                }
                BinOp::Shl | BinOp::Shr => {
                    let width = a.ty.as_int().map_or(0, |t| i128::from(t.bits()));
                    operands && matches!(b.kind, TExprKind::Int(k) if (0..width).contains(&k))
                }
                _ => operands,
            }
        }
        _ => false,
    }
}

/// The single value a side gives: `x = v;` to `target`, or `return v;`.
fn side_value<'t>(side: &'t [TStmt], target: Option<&TExpr>) -> Option<&'t TExpr> {
    match side {
        [TStmt::Assign(place, None, v, _)] => match (target, &place.kind) {
            (Some(t), TExprKind::Local(id)) if matches!(t.kind, TExprKind::Local(o) if o == *id) => {
                Some(v)
            }
            _ => None,
        },
        [TStmt::Return(Some(v), _)] if target.is_none() => Some(v),
        _ => None,
    }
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
            let v = self.hold(v, a, later.clone());
            if self.sigs.is_resource(&a.ty) && later.clone().any(may_leave) && !owns_nothing(a) {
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
        let part = Exit::Part(value.to_string(), ty.clone());
        self.scopes[last].1.push(part);
    }

    /// The last `n` parts have an owner now.
    fn parts_given(&mut self, n: usize) {
        let last = self.scopes.len() - 1;
        let exits = &mut self.scopes[last].1;
        for _ in 0..n {
            let at = exits.iter().rposition(|e| matches!(e, Exit::Part(..)));
            exits.remove(at.expect("a part given was made"));
        }
    }

    fn fresh(&mut self, base: &str) -> String {
        self.tmp += 1;
        format!("grz_{base}{}", self.tmp)
    }

    fn local(&self, id: LocalId) -> &Local {
        &self.f.locals[id]
    }

    fn stmts(&mut self, list: &[TStmt]) {
        let mut i = 0;
        while i < list.len() {
            if let Some(c) = self.choice(&list[i], list.get(i + 1)) {
                self.emit_choice(&c, &list[i..i + c.stmts]);
                i += c.stmts;
            } else {
                self.stmt(&list[i]);
                i += 1;
            }
        }
    }

    /// An `if` that can be written as a choice without a jump: two sides
    /// that each assign the same local, or each return, a pure value of an
    /// integer or `bool` type (R1).
    fn choice<'t>(&self, s: &'t TStmt, next: Option<&'t TStmt>) -> Option<Choice<'t>> {
        let TStmt::If(cond, then, els, span) = s else {
            return None;
        };
        if !pure(cond) || !self.tries.is_empty() || !self.report.is_empty() {
            return None;
        }
        let (then_v, els_v, to, stmts) = match then.as_slice() {
            [TStmt::Assign(place, None, _, _)] => {
                if !matches!(place.kind, TExprKind::Local(_)) {
                    return None;
                }
                (
                    side_value(then, Some(place))?,
                    side_value(els, Some(place))?,
                    ChoiceTo::Assign(place),
                    1,
                )
            }
            [TStmt::Return(Some(_), _)] => {
                // Nothing may need cleaning up on the way out.
                if self.scopes.iter().any(|(_, exits)| !exits.is_empty()) {
                    return None;
                }
                let a = side_value(then, None)?;
                if els.is_empty() {
                    match next {
                        Some(TStmt::Return(Some(b), _)) => (a, b, ChoiceTo::Return, 2),
                        _ => return None,
                    }
                } else {
                    (a, side_value(els, None)?, ChoiceTo::Return, 1)
                }
            }
            _ => return None,
        };
        let simple = |e: &TExpr| matches!(e.ty, Ty::Int(_) | Ty::Bool | Ty::Rune) && pure(e);
        if !simple(then_v) || !simple(els_v) {
            return None;
        }
        Some(Choice {
            cond,
            then: then_v,
            els: els_v,
            to,
            stmts,
            span: *span,
        })
    }

    /// Writes a choice twice: without a jump for Clang when optimizing, and
    /// as the plain `if` otherwise (R2, R4). The flags of the side taken are
    /// tested before the value is used, and the first set one traps at the
    /// line of its operation (FR-003).
    fn emit_choice(&mut self, c: &Choice, original: &[TStmt]) {
        self.directive(c.span);
        self.line("#if defined(__clang__) && defined(__OPTIMIZE__)");
        self.line("{");
        self.indent += 1;
        let cv = self.expr(c.cond);
        let cv = self.temp(&Ty::Bool, &cv);
        self.spec = Some(Vec::new());
        let a = self.expr(c.then);
        let fa = self.spec.replace(Vec::new()).unwrap_or_default();
        let b = self.expr(c.els);
        let fb = self.spec.take().unwrap_or_default();
        let any = |f: &[(String, String)]| {
            if f.is_empty() {
                "0".to_string()
            } else {
                f.iter()
                    .map(|(n, _)| n.as_str())
                    .collect::<Vec<_>>()
                    .join(" | ")
            }
        };
        if !fa.is_empty() || !fb.is_empty() {
            // The flags of both sides first, in one test that is almost
            // never true, and only then which side was taken: Clang 23 turns
            // a test of the side first into a longer sequence in the loop.
            let all: Vec<(String, String)> = fa.iter().chain(fb.iter()).cloned().collect();
            self.line(&format!("if (__builtin_expect({}, 0)) {{", any(&all)));
            self.indent += 1;
            let trap = |e: &mut Self, flags: &[(String, String)]| {
                for (flag, loc) in flags {
                    e.line(&format!("if ({flag}) grz_trap(\"overflow\", {loc});"));
                }
            };
            match (fa.is_empty(), fb.is_empty()) {
                (false, true) => {
                    self.line(&format!("if ({cv}) {{"));
                    self.indent += 1;
                    trap(self, &fa);
                    self.indent -= 1;
                    self.line("}");
                }
                (true, false) => {
                    self.line(&format!("if (!{cv}) {{"));
                    self.indent += 1;
                    trap(self, &fb);
                    self.indent -= 1;
                    self.line("}");
                }
                _ => {
                    self.line(&format!("if ({cv}) {{"));
                    self.indent += 1;
                    trap(self, &fa);
                    self.indent -= 1;
                    self.line("} else {");
                    self.indent += 1;
                    trap(self, &fb);
                    self.indent -= 1;
                    self.line("}");
                }
            }
            self.indent -= 1;
            self.line("}");
        }
        let value = format!("{cv} ? {a} : {b}");
        match c.to {
            ChoiceTo::Assign(place) => {
                let p = self.place(place);
                self.line(&format!("{p} = {value};"));
            }
            ChoiceTo::Return => self.line(&format!("return {value};")),
        }
        self.indent -= 1;
        self.line("}");
        self.line("#else");
        for s in original {
            self.stmt(s);
        }
        self.directive(c.span);
        self.line("#endif");
    }

    /// The statements of a block, with the cleanup of its resources at the
    /// end (FR-022).
    fn body(&mut self, list: &[TStmt], is_loop: bool) {
        self.scopes.push((is_loop, Vec::new()));
        self.stmts(list);
        let last = self.scopes.len() - 1;
        let ends = matches!(
            list.last(),
            Some(TStmt::Return(..) | TStmt::Break(_) | TStmt::Continue(_))
        );
        if !ends {
            self.drop_scope(last);
        }
        self.scopes.pop();
    }

    /// The turns of a `for`: `item` writes the start of the body, given the
    /// position of the turn.
    ///
    /// A loop with sums runs in blocks of turns. A block in which no sum can
    /// overflow has no check on them, so the C compiler sees plain additions;
    /// the others, and the development build, check each one. A block has no
    /// more turns than the count of a `limit` lets it have, so that the count
    /// is tested between blocks and not at each turn.
    fn turns(&mut self, walk: &Walk, body: &[TStmt], item: impl Fn(&mut Self, &str)) {
        let Walk {
            ty,
            first,
            end,
            few,
            ..
        } = *walk;
        let k = self.fresh("k");
        let step = match walk.next {
            Some(next) => format!("{k} = {next}"),
            None => format!("{k}++"),
        };
        let sums = crate::bounds::sums(self.sigs, body);
        let left = match few || sums.is_empty() {
            true => None,
            false => crate::bounds::left(self.sigs, body),
        };
        let every = match left {
            Some(_) => &body[1..],
            None => body,
        };
        let turn = |me: &mut Self, head: String| {
            me.line(&head);
            me.indent += 1;
            item(me, &k);
            me.body(every, true);
            me.indent -= 1;
            me.line("}");
        };
        if few || sums.is_empty() {
            let head = format!("for ({ty} {k} = {first}; {k} < {end}; {step}) {{");
            return turn(self, head);
        }
        // The turns from `k` to `to`, which can be further apart than a type
        // with a sign holds.
        let until = |to: &str| format!("(uint64_t){to} - (uint64_t){k}");
        let stop = self.fresh("stop");
        let turns = crate::bounds::TURNS;
        self.line(&format!("for ({ty} {k} = {first}; {k} < {end}; ) {{"));
        self.indent += 1;
        self.line(&format!(
            "{ty} {stop} = {} > {turns}u ? ({ty})({k} + {turns}u) : {end};",
            until(end)
        ));
        if let Some(left) = left {
            let left = self.expr(left);
            self.line(&format!("if ({left} == 0) break;"));
            self.line(&format!(
                "if ({} > {left}) {stop} = {k} + ({ty}){left};",
                until(&stop)
            ));
        }
        let room: Vec<String> = sums
            .iter()
            .map(|s| {
                let Ty::Int(it) = self.local(s.var).ty else {
                    unreachable!("a sum is an integer")
                };
                let name = self.local_name(s.var);
                format!("grz_room_{}({name}, {})", it.name(), s.most * turns)
            })
            .collect();
        let few = crate::bounds::FEW;
        self.out += "#if defined(GRZ_SINGLE_UNIT)\n";
        self.line(&format!(
            "if ({} > {few}u && {}) {{",
            until(&stop),
            room.join(" && ")
        ));
        self.indent += 1;
        let outer = self.roomy.clone();
        self.roomy.extend(sums.iter().map(|s| s.var));
        turn(self, format!("for (; {k} < {stop}; {step}) {{"));
        self.roomy = outer;
        self.indent -= 1;
        self.line("} else");
        self.out += "#endif\n";
        self.line("{");
        self.indent += 1;
        turn(self, format!("for (; {k} < {stop}; {step}) {{"));
        self.indent -= 1;
        self.line("}");
        // The body left the loop.
        self.line(&format!("if ({k} < {stop}) break;"));
        self.indent -= 1;
        self.line("}");
    }

    /// Cleans up the resources of one open block, newest first. A resource
    /// that was moved out is zero, and cleaning it up does nothing.
    fn drop_scope(&mut self, i: usize) {
        let list = self.scopes[i].1.clone();
        for exit in list.iter().rev() {
            match exit {
                Exit::Drop(name, ty) | Exit::Part(name, ty) => {
                    let t = c_type(self.sigs, ty);
                    self.line(&format!("grz_drop_{t}(&{name});"));
                }
                Exit::Defer(stmt) => {
                    let at = self.at.clone();
                    self.stmt(stmt);
                    // Back to the line of the way out being taken.
                    self.out += &at;
                    self.out.push('\n');
                    self.at = at;
                    self.fresh_at = true;
                }
            }
        }
    }

    /// Cleans up the blocks a `break` or `continue` leaves.
    fn drop_loop(&mut self) {
        for i in (0..self.scopes.len()).rev() {
            self.drop_scope(i);
            if self.scopes[i].0 {
                break;
            }
        }
    }

    /// Whether `at` is known to be a place where `base`, a `str`, can be cut:
    /// its start, its end, or a position of a constant the checker looked at.
    fn whole_letter(&self, base: &TExpr, at: &TExpr) -> bool {
        match (&at.kind, &base.kind) {
            _ if at.cval == Some(0) => true,
            (TExprKind::Len(b), TExprKind::Local(id)) => {
                matches!(b.kind, TExprKind::Local(l) if l == *id)
            }
            (_, TExprKind::Str(_) | TExprKind::Global(_)) => at.cval.is_some(),
            _ => false,
        }
    }

    /// A `try` with an `else` that begins here.
    fn handled(&self) -> Handled {
        Handled {
            exits: self.scopes[self.scopes.len() - 1].1.len(),
        }
    }

    /// An lvalue for the value of `e`: the place itself, or a temporary.
    fn lvalue(&mut self, e: &TExpr) -> String {
        if is_place(e) {
            self.place(e)
        } else {
            let v = self.expr(e);
            self.temp(&e.ty, &v)
        }
    }

    fn stmt(&mut self, s: &TStmt) {
        match s {
            TStmt::Let(id, value, span) => {
                self.directive(*span);
                let v = self.expr(value);
                let l = self.local(*id).clone();
                let t = self.local_type(&l);
                self.line(&format!("{t} {} = {v};", l.c_name));
                self.line(&format!("(void){};", l.c_name));
                if !l.by_ref && self.sigs.is_resource(&l.ty) {
                    let last = self.scopes.len() - 1;
                    self.scopes[last]
                        .1
                        .push(Exit::Drop(l.c_name.clone(), l.ty.clone()));
                }
            }
            TStmt::Assign(place, op, value, span) => {
                self.directive(*span);
                let v = self.expr(value);
                let v = self.hold(v, value, [place]);
                let part =
                    self.sigs.is_resource(&value.ty) && may_leave(place) && !owns_nothing(value);
                if part {
                    self.part(&value.ty, &v);
                }
                let p = self.place(place);
                self.parts_given(usize::from(part));
                // A place given to itself keeps what it holds: the C does
                // nothing, which Clang would otherwise report (BUG-021), and
                // a resource is not dropped before it is given back.
                if op.is_none() && p == v {
                    self.line(&format!("(void){p};"));
                    return;
                }
                if op.is_none() && self.sigs.is_resource(&place.ty) {
                    // The old value ends here.
                    let t = c_type(self.sigs, &place.ty);
                    self.line(&format!("grz_drop_{t}(&{p});"));
                }
                match op {
                    None => self.line(&format!("{p} = {v};")),
                    Some((op, mode)) => {
                        let roomy = matches!(&place.kind,
                            TExprKind::Local(id) if self.roomy.contains(id));
                        let mode = if roomy { &ArithMode::Wrap } else { mode };
                        let r = self.arith(*op, *mode, &place.ty, &p, &value.ty, &v, *span);
                        self.line(&format!("{p} = {r};"));
                    }
                }
            }
            TStmt::Expr(e, span) => {
                self.directive(*span);
                let v = self.expr(e);
                if !v.is_empty() && !matches!(e.kind, TExprKind::Call(..) | TExprKind::CallSwap(..))
                {
                    self.line(&format!("(void){v};"));
                }
            }
            TStmt::Discard(e, span) => {
                self.directive(*span);
                let v = self.expr(e);
                if !v.is_empty() {
                    if self.sigs.is_resource(&e.ty) {
                        let t = c_type(self.sigs, &e.ty);
                        let tmp = self.temp(&e.ty, &v);
                        self.line(&format!("grz_drop_{t}(&{tmp});"));
                    } else {
                        self.line(&format!("(void){v};"));
                    }
                }
            }
            TStmt::ForEach {
                var,
                iter,
                holes,
                body,
                span,
            } => {
                self.directive(*span);
                self.line("{");
                self.indent += 1;
                let l = self.local(*var).clone();
                let t = c_type(self.sigs, &l.ty);
                if let Ty::Struct(_) = &iter.ty {
                    // The letters of a text: a turn starts at the byte where
                    // the letter before it ended.
                    let v = self.expr(iter);
                    let v = self.temp(&iter.ty, &v);
                    let next = self.fresh("next");
                    self.line(&format!("size_t {next} = {v}.at;"));
                    let walk = Walk {
                        ty: "size_t",
                        first: &format!("{v}.at"),
                        end: &format!("{v}.text.len"),
                        next: Some(&next),
                        few: false,
                    };
                    self.turns(&walk, body, |me, k| {
                        me.line(&format!("{next} = {k};"));
                        me.line(&format!(
                            "const {t} {} = grz_next_rune({v}.text.ptr, &{next});",
                            l.c_name
                        ));
                        me.line(&format!("(void){};", l.c_name));
                    });
                    self.indent -= 1;
                    self.line("}");
                    return;
                }
                let (ptr, len) = match &iter.ty {
                    Ty::Array(_, n) => {
                        let b = self.lvalue(iter);
                        (format!("{b}.data"), format!("(size_t){n}"))
                    }
                    _ => {
                        let v = self.expr(iter);
                        let b = self.temp(&iter.ty, &v);
                        (format!("{b}.ptr"), format!("{b}.len"))
                    }
                };
                let holes = holes.map(|h| self.local_name(h));
                let few =
                    matches!(&iter.ty, Ty::Array(_, n) if i128::from(*n) <= crate::bounds::FEW);
                self.turns(&Walk::from_zero("size_t", &len, few), body, |me, k| {
                    if let Some(h) = &holes {
                        let gone = format!("{h}.ptr[{k} / 32] >> ({k} % 32) & 1");
                        me.line(&format!("if ({gone}) continue;"));
                    }
                    me.line(&format!("const {t} {} = {ptr}[{k}];", l.c_name));
                    me.line(&format!("(void){};", l.c_name));
                });
                self.indent -= 1;
                self.line("}");
            }
            TStmt::If(c, then, els, span) => {
                self.directive(*span);
                self.declare_binds(c);
                let cv = self.expr(c);
                if makes_room(c, then, els) {
                    self.line(&format!("if (__builtin_expect({cv}, 0)) {{"));
                } else {
                    self.line(&format!("if ({cv}) {{"));
                }
                self.indent += 1;
                self.body(then, false);
                self.indent -= 1;
                if els.is_empty() {
                    self.line("}");
                } else {
                    self.line("} else {");
                    self.indent += 1;
                    self.body(els, false);
                    self.indent -= 1;
                    self.line("}");
                }
            }
            TStmt::While(c, body, span) => {
                self.directive(*span);
                self.line("while (1) {");
                self.indent += 1;
                if !matches!(c.kind, TExprKind::Bool(true)) {
                    self.directive(*span);
                    self.declare_binds(c);
                    let cv = self.expr(c);
                    self.line(&format!("if (!({cv})) break;"));
                }
                self.body(body, true);
                self.indent -= 1;
                self.line("}");
            }
            TStmt::For {
                var,
                ty,
                rev,
                start,
                end,
                step,
                body,
                span,
            } => {
                self.directive(*span);
                let t = int_c(*ty);
                let u = uint_c(*ty);
                let n = ty.name();
                self.line("{");
                self.indent += 1;
                let sv = self.expr(start);
                let ev = self.expr(end);
                // A loop known to be short stays whole.
                let few = matches!((start.cval, end.cval), (Some(a), Some(b))
                    if b - a <= crate::bounds::FEW * i128::from(*step));
                let s = self.fresh("s");
                let e = self.fresh("e");
                self.line(&format!("{t} {s} = {sv};"));
                self.line(&format!("{t} {e} = {ev};"));
                let name = self.local(*var).c_name.clone();
                if *step == 1 && !*rev {
                    // The variable itself counts the turns, in its own type:
                    // it stops at the end, so it never overflows, and the C
                    // compiler has no count of 64 bits to narrow at each turn.
                    let walk = Walk {
                        ty: t,
                        first: &s,
                        end: &e,
                        next: None,
                        few,
                    };
                    self.turns(&walk, body, |me, k| {
                        me.line(&format!("const {t} {name} = {k};"));
                        me.line(&format!("(void){name};"));
                    });
                } else {
                    let c = self.fresh("c");
                    self.line(&format!("uint64_t {c} = 0;"));
                    self.line(&format!(
                        "if (grz_lt_{n}({s}, {e})) {c} = ((uint64_t)({u})(({u}){e} - ({u}){s}) - 1u) / UINT64_C({step}) + 1u;"
                    ));
                    self.turns(&Walk::from_zero("uint64_t", &c, few), body, |me, k| {
                        let k = if *rev {
                            format!("({c} - 1u - {k})")
                        } else {
                            k.to_string()
                        };
                        me.line(&format!(
                            "const {t} {name} = ({t})({u})(({u}){s} + ({u})({k} * UINT64_C({step})));"
                        ));
                        me.line(&format!("(void){name};"));
                    });
                }
                self.indent -= 1;
                self.line("}");
            }
            TStmt::Hold(ids, _) => {
                for id in ids {
                    let l = self.local(*id);
                    let t = c_type(self.sigs, &l.ty);
                    let (name, ty) = (l.c_name.clone(), l.ty.clone());
                    if !self.sigs.is_resource(&ty) {
                        self.line(&format!("{t} {name};"));
                        continue;
                    }
                    let zero = self.zero_value(&ty);
                    self.line(&format!("{t} {name} = {zero};"));
                    let last = self.scopes.len() - 1;
                    self.scopes[last].1.push(Exit::Drop(name, ty));
                }
            }
            TStmt::Break(span) => {
                self.directive(*span);
                self.drop_loop();
                self.line("break;");
            }
            TStmt::Continue(span) => {
                self.directive(*span);
                self.drop_loop();
                self.line("continue;");
            }
            TStmt::Return(v, span) => {
                self.directive(*span);
                match v {
                    None => {
                        for i in (0..self.scopes.len()).rev() {
                            self.drop_scope(i);
                        }
                        self.line("return;");
                    }
                    Some(e) => {
                        let r = self.expr(e);
                        let r = self.temp(&e.ty, &r);
                        for i in (0..self.scopes.len()).rev() {
                            self.drop_scope(i);
                        }
                        self.line(&format!("return {r};"));
                    }
                }
            }
            TStmt::Defer(inner, _) => {
                let last = self.scopes.len() - 1;
                self.scopes[last].1.push(Exit::Defer(inner.clone()));
            }
            TStmt::Block(b, _) => {
                self.line("{");
                self.indent += 1;
                self.body(b, false);
                self.indent -= 1;
                self.line("}");
            }
            TStmt::Switch {
                scrutinee,
                cases,
                moved,
                span,
            } => self.switch(scrutinee, cases, *moved, *span),
        }
    }

    /// The C lvalue of a place. Indices are checked into temporaries first.
    /// A place whose value is used: the trap `empty` when `take` left
    /// nothing in it (Chapter 24).
    fn used(&self, place: String, p: &TExpr) -> String {
        match &p.ty {
            Ty::Struct(s)
                if self.sites.empties.contains(&s.0)
                    && is_place(p)
                    && !in_std(self.sigs, self.f.id) =>
            {
                let loc = self.loc(p.span);
                format!("(*(grz_here_is({place}.grz_live, {loc}), &{place}))")
            }
            _ => place,
        }
    }

    fn place(&mut self, p: &TExpr) -> String {
        match &p.kind {
            TExprKind::Local(id) => self.local_name(*id),
            TExprKind::Global(c) => const_c_name(self.sigs, *c),
            TExprKind::Field(b, idx) => {
                let base = self.place(b);
                let base = self.used(base, b);
                let field = self.field_name(&b.ty, *idx);
                match &b.ty {
                    // A `@cell` field is changed also through a `const ref`
                    // (R11): the C pointer loses its `const` for that field.
                    Ty::Struct(s) if self.sigs.structs[s.0].fields[*idx].cell => {
                        format!("(*({} *)&{base}).{field}", c_type(self.sigs, &b.ty))
                    }
                    _ => format!("{base}.{field}"),
                }
            }
            TExprKind::Index {
                base,
                idx,
                len,
                proven,
            } => match len {
                Some(n) => {
                    let b = self.place(base);
                    let i = self.index(idx, &n.to_string(), *proven, p.span, false);
                    format!("{b}.data[{i}]")
                }
                None => {
                    let v = self.expr(base);
                    let b = self.temp(&base.ty, &v);
                    let i = self.index(idx, &format!("{b}.len"), *proven, p.span, false);
                    format!("{b}.ptr[{i}]")
                }
            },
            _ => self.expr(p),
        }
    }

    /// A call of a function that is a value: through its address for a `fn`,
    /// and straight to the function for a closure whose type says which.
    fn call_value(&mut self, f: &TExpr, args: &[TExpr], e: &TExpr) -> String {
        let kept = self.sigs.kept(&f.ty).is_some();
        let (name, mut vals) = match &f.ty {
            Ty::Struct(_) if kept => {
                let me = self.lvalue(f);
                (format!("{me}.call"), vec![format!("(void *){me}.data")])
            }
            Ty::Struct(s) => {
                let info = &self.sigs.structs[s.0];
                let c = info.closure.as_ref().expect("a closure");
                let (name, place) = self.callee(c.f, e.span);
                let mut first: Vec<String> = place.into_iter().collect();
                if !info.fields.is_empty() {
                    let me = self.lvalue(f);
                    first.extend(captures(self.sigs, s.0, &me));
                }
                (name, first)
            }
            _ => {
                let v = self.expr(f);
                let v = self.temp(&f.ty, &v);
                (format!("{v}.call"), vec![format!("{v}.env")])
            }
        };
        vals.extend(self.in_order(&args.iter().collect::<Vec<_>>()));
        let call = format!("{name}({})", vals.join(", "));
        if e.ty == Ty::Void {
            self.line(&format!("{call};"));
            return String::new();
        }
        self.temp(&e.ty, &call)
    }

    /// The C type of a variable: a pointer for a reference to one value.
    fn local_type(&self, l: &Local) -> String {
        let t = c_type(self.sigs, &l.ty);
        match (l.by_ref, l.read_only) {
            (false, _) => t,
            (true, false) => format!("{t} *"),
            (true, true) => format!("const {t} *"),
        }
    }

    /// A variable as a C expression: a `ref` parameter is a pointer.
    fn local_name(&self, id: LocalId) -> String {
        let l = self.local(id);
        if l.by_ref {
            format!("(*{})", l.c_name)
        } else {
            l.c_name.clone()
        }
    }

    fn field_name(&self, ty: &Ty, idx: usize) -> String {
        match ty {
            Ty::Struct(s) => c_ident(&self.sigs.structs[s.0].fields[idx].name),
            _ => "?".into(),
        }
    }

    /// For each struct parameter of a function of the struct's module, the
    /// proven range of each of its fields, for the C compiler.
    fn assume_fields(&mut self, fields: &FieldRanges) {
        let module = self.sigs.fns[self.f.id].module;
        for &p in &self.f.params {
            let Ty::Struct(s) = &self.f.locals[p].ty else {
                continue;
            };
            let info = &self.sigs.structs[s.0];
            if info.module != module {
                continue;
            }
            for (i, field) in info.fields.iter().enumerate() {
                let Some(&(_, hi)) = fields.get(&(s.0, i)) else {
                    continue;
                };
                let local = TExpr {
                    kind: TExprKind::Local(p),
                    ty: self.f.locals[p].ty.clone(),
                    span: info.span,
                    cval: None,
                };
                let read = TExpr {
                    kind: TExprKind::Field(Box::new(local), i),
                    ty: field.ty.clone(),
                    span: info.span,
                    cval: None,
                };
                let v = self.expr(&read);
                self.line(&format!("GRZ_ASSUME((uint64_t){v} <= UINT64_C({hi}));"));
            }
        }
    }

    /// A checked position. `n` is the C expression of the length. A position
    /// known to be in range is not checked.
    fn index(&mut self, i: &TExpr, n: &str, proven: bool, span: Span, read: bool) -> String {
        if let (Some(v), Ok(len)) = (i.cval, n.parse::<u64>()) {
            if v >= 0 && (v as u64) < len {
                return format!("{v}");
            }
        }
        let iv = self.expr(i);
        if proven {
            // A value read at a position that a field keeps is given to the C
            // compiler as inside its array.
            if ASSUME_INDEXES && read && of_field(i) {
                let len = if n.parse::<u64>().is_ok() {
                    format!("UINT64_C({n})")
                } else {
                    format!("(uint64_t){n}")
                };
                self.line(&format!("GRZ_ASSUME((uint64_t){iv} < {len});"));
            }
            return format!("(size_t){iv}");
        }
        let len = if n.parse::<u64>().is_ok() {
            format!("UINT64_C({n})")
        } else {
            format!("(uint64_t){n}")
        };
        let call = match &i.ty {
            Ty::Int(it) if it.signed() => {
                format!("grz_index_s((int64_t){iv}, {len}, {})", self.loc(span))
            }
            _ => format!("grz_index_u((uint64_t){iv}, {len}, {})", self.loc(span)),
        };
        self.temp(&Ty::Int(IntTy::Usize), &call)
    }

    fn lit(&self, ty: &Ty, v: i128) -> String {
        match ty {
            Ty::Int(it) => int_lit(*it, v),
            Ty::Ranged(r) => int_lit(self.sigs.ranges[r.0].base, v),
            _ => format!("{v}"),
        }
    }

    /// How many bytes the text that keeps the block `base` has: what comes
    /// after them in the block was never written.
    fn text_end(&mut self, base: &TExpr) -> Option<String> {
        let TExprKind::Field(text, field) = &base.kind else {
            return None;
        };
        let Ty::Struct(s) = text.ty else {
            return None;
        };
        let (_, count) = self.sigs.structs[s.0]
            .sequence
            .filter(|(block, _)| block == field)?;
        let count = self.field_name(&text.ty, count);
        // The block was read before, and with it the value it is in.
        let mut again = (**text).clone();
        temps::read_again(&mut again);
        Some(format!("(uint64_t){}.{count}", self.expr(&again)))
    }

    /// Emits the statements an expression needs and returns a C expression
    /// for its value (empty for `void`).
    fn expr(&mut self, e: &TExpr) -> String {
        if let (Some(v), Ty::Int(_) | Ty::Ranged(_)) = (e.cval, &e.ty) {
            return self.lit(&e.ty, v);
        }
        match &e.kind {
            TExprKind::Int(v) => self.lit(&e.ty, *v),
            TExprKind::Float(v) => match e.ty {
                Ty::Float(ft) => float_lit(ft, *v),
                _ => format!("{v:?}"),
            },
            TExprKind::Bool(b) => (if *b { "true" } else { "false" }).into(),
            TExprKind::Local(id) => self.local_name(*id),
            TExprKind::Global(c) => const_c_name(self.sigs, *c),
            TExprKind::Str(bytes) => format!(
                "((grz_sl_u8){{ (uint8_t *){}, {} }})",
                c_string(bytes),
                bytes.len()
            ),
            TExprKind::Field(b, idx) => {
                let base = self.expr(b);
                let base = self.used(base, b);
                format!("{base}.{}", self.field_name(&b.ty, *idx))
            }
            TExprKind::Index {
                base,
                idx,
                len,
                proven,
            } => match len {
                Some(n) => {
                    let b = self.expr(base);
                    let i = self.index(idx, &n.to_string(), *proven, e.span, true);
                    format!("{b}.data[{i}]")
                }
                None => {
                    let v = self.expr(base);
                    let b = self.temp(&base.ty, &v);
                    let i = self.index(idx, &format!("{b}.len"), *proven, e.span, false);
                    format!("{b}.ptr[{i}]")
                }
            },
            TExprKind::Len(b) => {
                let v = self.expr(b);
                format!("({v}).len")
            }
            TExprKind::SliceOf {
                base,
                range,
                mutable: _,
                cut,
            } => {
                let elem = c_type(self.sigs, base.ty.elem().unwrap_or(&Ty::Error));
                let (ptr, n, known) = match &base.ty {
                    Ty::Array(_, n) => {
                        let b = self.lvalue(base);
                        (
                            format!("(({elem} *){b}.data)"),
                            format!("UINT64_C({n})"),
                            Some(*n),
                        )
                    }
                    _ => {
                        let v = self.expr(base);
                        let b = self.temp(&base.ty, &v);
                        (format!("{b}.ptr"), format!("(uint64_t){b}.len"), None)
                    }
                };
                let t = c_type(self.sigs, &e.ty);
                match range {
                    None => {
                        let len = n.clone();
                        self.temp(&e.ty, &format!("({t}){{ {ptr}, (size_t){len} }}"))
                    }
                    Some((lo, hi)) => {
                        let l = self.expr(lo);
                        let l = self.temp(&lo.ty, &l);
                        let h = self.expr(hi);
                        let h = self.temp(&hi.ty, &h);
                        let fine = matches!(
                            (lo.cval, hi.cval, known),
                            (Some(a), Some(b), Some(k)) if a <= b && b <= k as i128
                        );
                        // The places of a pool that were ever used.
                        let fine = fine || pool_field(self.sigs, base) == Some(USES);
                        if !fine {
                            let loc = self.loc(e.span);
                            self.line(&format!(
                                "grz_slice_check((uint64_t){l}, (uint64_t){h}, {n}, {loc});"
                            ));
                        }
                        if *cut {
                            let n = self.text_end(base).unwrap_or(n);
                            for (at, c) in [(lo, &l), (hi, &h)] {
                                if self.whole_letter(base, at) {
                                    continue;
                                }
                                let loc = self.loc(e.span);
                                self.line(&format!(
                                    "grz_cut_check({ptr}, (uint64_t){c}, {n}, {loc});"
                                ));
                            }
                        }
                        // The empty block of a collection with an allocator
                        // has no address, and nothing is added to it: its
                        // only slice starts at 0.
                        let start = match (known, lo.cval) {
                            (Some(_), _) => format!("{ptr} + {l}"),
                            (None, Some(0)) => ptr.clone(),
                            (None, _) => format!("({l} ? {ptr} + {l} : {ptr})"),
                        };
                        self.temp(&e.ty, &format!("({t}){{ {start}, (size_t)({h} - {l}) }}"))
                    }
                }
            }
            TExprKind::Borrow(p) => {
                let b = self.lvalue(p);
                let b = self.used(b, p);
                format!("(&{b})")
            }
            TExprKind::Deref(p) => format!("(*{})", self.expr(p)),
            TExprKind::FormatInto(target, print, fail) => {
                let TExprKind::Borrow(place) = &target.kind else {
                    unreachable!("`format` writes into a place")
                };
                let Ty::Struct(s) = place.ty else {
                    unreachable!("a text is a struct")
                };
                let info = &self.sigs.structs[s.0];
                let (d, c) = info.sequence.expect("a text is a sequence");
                let Ty::Array(_, n) = info.fields[d].ty else {
                    return self.format_grow(place, d, c, print, fail, &e.ty);
                };
                let (dn, cn) = (self.field_name(&place.ty, d), self.field_name(&place.ty, c));
                let p = self.lvalue(place);
                let buf = self.fresh("grz_fb");
                let sink = self.fresh("grz_fs");
                let prev = self.fresh("grz_fp");
                self.line(&format!("uint8_t {buf}[{}];", n.max(1)));
                self.line(&format!(
                    "grz_sink_t {sink} = {{ {buf}, {n}, 0, false, 0 }};"
                ));
                self.line(&format!("grz_sink_t *{prev} = grz_sink;"));
                self.sink_on = Some(format!("grz_sink = &{sink};"));
                self.expr(print);
                self.line(&format!("grz_sink = {prev};"));
                let r = self.temp(&e.ty, &format!("grz_zero_{}()", c_type(self.sigs, &e.ty)));
                self.line(&format!("if ({sink}.full) {{"));
                self.indent += 1;
                let f = self.expr(fail);
                self.line(&format!("{r} = {f};"));
                self.indent -= 1;
                self.line("} else {");
                self.indent += 1;
                self.line(&format!("memset({p}.{dn}.data, 0, sizeof {p}.{dn}.data);"));
                self.line(&format!(
                    "if ({sink}.len > 0) memcpy({p}.{dn}.data, {buf}, {sink}.len);"
                ));
                self.line(&format!("{p}.{cn} = {sink}.len;"));
                self.indent -= 1;
                self.line("}");
                r
            }
            TExprKind::Shared(n, inner) => {
                let v = self.expr(inner);
                let t = self.temp(&e.ty, &v);
                self.shared.insert(*n, t.clone());
                t
            }
            TExprKind::SharedAgain(n) => self.shared[n].clone(),
            TExprKind::ParseRange(rid, inner, range) => {
                let v = self.expr(inner);
                let v = self.temp(&inner.ty, &v);
                let ct = c_type(self.sigs, &e.ty);
                let r = self.temp(&e.ty, &format!("grz_zero_{ct}()"));
                let info = &self.sigs.ranges[rid.0];
                let base = info.base;
                let (lo, hi) = (int_lit(base, info.lo), int_lit(base, info.max));
                let okc = int_c(base);
                self.line(&format!(
                    "if ({v}.is_err) {{ {r}.is_err = true; {r}.as.err = {v}.as.err; }}"
                ));
                // A bound the parsed type already keeps is not tested: GCC
                // warns that `x >= 0` on an unsigned value is always true.
                let parsed = match &inner.ty {
                    Ty::Res(ok, _) => ok.as_int(),
                    _ => None,
                };
                let mut tests = Vec::new();
                if parsed.is_none_or(|t| info.lo > t.min()) {
                    tests.push(format!("{v}.as.ok >= {lo}"));
                }
                if parsed.is_none_or(|t| info.max < t.max()) {
                    tests.push(format!("{v}.as.ok <= {hi}"));
                }
                let test = if tests.is_empty() {
                    "1".to_string()
                } else {
                    tests.join(" && ")
                };
                self.line(&format!(
                    "else if ({test}) {{ {r}.as.ok = ({okc}){v}.as.ok; }}"
                ));
                self.line("else {");
                self.indent += 1;
                let rv = self.expr(range);
                self.line(&format!("{r}.is_err = true; {r}.as.err = {rv};"));
                self.indent -= 1;
                self.line("}");
                r
            }
            TExprKind::ParseNum(inner, range) => {
                let v = self.expr(inner);
                let v = self.temp(&inner.ty, &v);
                let ct = c_type(self.sigs, &e.ty);
                let r = self.temp(&e.ty, &format!("grz_zero_{ct}()"));
                let Ty::Res(ok, _) = &e.ty else {
                    unreachable!("a parse gives an error union")
                };
                let okc = c_type(self.sigs, ok);
                self.line(&format!(
                    "if ({v}.is_err) {{ {r}.is_err = true; {r}.as.err = {v}.as.err; }}"
                ));
                match range {
                    None => self.line(&format!("else {{ {r}.as.ok = ({okc}){v}.as.ok; }}")),
                    Some(range) => {
                        self.line("else {");
                        self.indent += 1;
                        let f = if **ok == Ty::Float(FloatTy::F32) {
                            "f32"
                        } else {
                            "f64"
                        };
                        self.line(&format!("if (!grz_parse_{f}({v}.as.ok, &{r}.as.ok)) {{"));
                        self.indent += 1;
                        let rv = self.expr(range);
                        self.line(&format!("{r}.is_err = true; {r}.as.err = {rv};"));
                        self.indent -= 1;
                        self.line("}");
                        self.indent -= 1;
                        self.line("}");
                    }
                }
                r
            }
            TExprKind::Within(i, count, inclusive) => {
                let c = self.expr(count);
                let n = if *inclusive { format!("({c} + 1)") } else { c };
                self.index(i, &n, false, e.span, false)
            }
            TExprKind::ToDyn(p) => {
                let Ty::Dyn(i, _) = e.ty else {
                    unreachable!("a `dyn` conversion has a `dyn` type")
                };
                let b = self.lvalue(p);
                let b = self.used(b, p);
                format!(
                    "(({}){{ (void *)&{b}, &{} }})",
                    c_type(self.sigs, &e.ty),
                    vtable_name(self.sigs, &p.ty, i)
                )
            }
            TExprKind::DynCall(i, k, recv, args) => {
                let v = self.expr(recv);
                let r = self.temp(&recv.ty, &v);
                let mut vals = vec![format!("{r}.self")];
                vals.extend(self.in_order(&args.iter().collect::<Vec<_>>()));
                let name = c_ident(&self.sigs.table_fns(*i)[*k].name);
                let call = format!("{r}.vt->{name}({})", vals.join(", "));
                if e.ty == Ty::Void {
                    self.line(&format!("{call};"));
                    String::new()
                } else {
                    self.temp(&e.ty, &call)
                }
            }
            TExprKind::Stored(id, value) => {
                let v = self.expr(value);
                let l = self.local(*id).clone();
                // Again in the condition of a loop: the one before ends.
                if self.sigs.is_resource(&l.ty) {
                    let t = c_type(self.sigs, &l.ty);
                    self.line(&format!("grz_drop_{t}(&{});", l.c_name));
                }
                self.line(&format!("{} = {v};", l.c_name));
                l.c_name
            }
            TExprKind::Keep(value) => {
                let Ty::Struct(s) = &value.ty else {
                    unreachable!("a closure is a struct")
                };
                let empty = self.sigs.structs[s.0].fields.is_empty();
                let v = (!empty).then(|| self.expr(value));
                let t = c_type(self.sigs, &e.ty);
                let k = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                self.line(&format!("{k}.call = {};", fn_thunk(self.sigs, s.0)));
                if let Some(v) = v {
                    let c = self.sigs.structs[s.0].c_name.clone();
                    let v = self.temp(&value.ty, &v);
                    self.line(&format!(
                        "_Static_assert(sizeof {v} <= sizeof {k}.data, \"a closure that fits\");"
                    ));
                    self.line(&format!("memcpy({k}.data, &{v}, sizeof {v});"));
                    if self.sigs.is_resource(&value.ty) {
                        self.line(&format!("{k}.drop = {c}_end;"));
                    }
                }
                k
            }
            TExprKind::ToFn(value) if self.sigs.kept(&value.ty).is_some() => {
                let t = c_type(self.sigs, &e.ty);
                let v = self.lvalue(value);
                format!("(({t}){{ {v}.call, (void *){v}.data }})")
            }
            TExprKind::ToFn(value) => {
                let t = c_type(self.sigs, &e.ty);
                let Ty::Struct(s) = &value.ty else {
                    unreachable!("a closure is a struct")
                };
                let env = if self.sigs.structs[s.0].fields.is_empty() {
                    "NULL".to_string()
                } else {
                    format!("(void *)&{}", self.lvalue(value))
                };
                format!("(({t}){{ {}, {env} }})", fn_thunk(self.sigs, s.0))
            }
            TExprKind::CallFn(f, args) => self.call_value(f, args, e),
            TExprKind::Move(id) => {
                let l = self.local(*id).clone();
                let t = self.temp(&l.ty, &l.c_name);
                self.line(&format!("memset(&{0}, 0, sizeof {0});", l.c_name));
                t
            }
            TExprKind::Builtin(b @ (Builtin::PoolPlace | Builtin::PoolHeld), args) => {
                let TExprKind::Field(pool, _) = &args[0].kind else {
                    unreachable!("the uses are a field of the pool");
                };
                let place = self.place(pool);
                let id = self.expr(&args[1]);
                let id = self.temp(&args[1].ty, &id);
                let bits = format!("{id}.{}", c_ident(crate::pools::BITS));
                let data = match &args[0].ty {
                    Ty::Slice(..) => "ptr",
                    _ => "data",
                };
                let uses = format!("{place}.{}.{data}", c_ident(crate::pools::USES));
                let pool = &pool.ty;
                let tight = matches!(pool, Ty::Struct(s) if !self.sigs.structs[s.0].inner)
                    && data == "data";
                if matches!(pool, Ty::Struct(s) if self.sigs.structs[s.0].inner) {
                    let number = c_ident(crate::pools::NUMBER);
                    let loc = self.loc(e.span);
                    return self.temp(
                        &e.ty,
                        &format!(
                            "grz_pool_place_of({uses}, {place}.{number}, {id}.{number}, {bits}, {loc})"
                        ),
                    );
                }
                let leaves = matches!(pool, Ty::Struct(s) if self.sites.leaves.contains(&s.0));
                if *b == Builtin::PoolHeld || !leaves {
                    let mask = if tight { "0xffff" } else { "0xffffffff" };
                    return self.temp(&e.ty, &format!("(size_t)({bits} & {mask})"));
                }
                let loc = self.loc(e.span);
                let test = if tight {
                    "grz_pool_place"
                } else {
                    "grz_pool_place_wide"
                };
                self.temp(&e.ty, &format!("{test}({uses}, {bits}, {loc})"))
            }
            TExprKind::Builtin(b, args) => {
                let vals = self.in_order(&args.iter().collect::<Vec<_>>());
                let loc = self.loc(e.span);
                let call = match b {
                    Builtin::ReadLine => format!("grz_read_line_sl({})", vals[0]),
                    Builtin::AskStr => format!("grz_ask_str({}, {})", vals[0], vals[1]),
                    Builtin::FsOpen | Builtin::FsCreate => {
                        let mode = if *b == Builtin::FsOpen { "rb" } else { "wb" };
                        return self
                            .fs_result(&e.ty, &format!("grz_fs_open({}, \"{mode}\"", vals[0]));
                    }
                    Builtin::FsWrite => {
                        self.line(&format!("grz_fs_write({}, {}, {loc});", vals[0], vals[1]));
                        return String::new();
                    }
                    Builtin::FsRead => {
                        return self
                            .fs_result(&e.ty, &format!("grz_fs_read({}, {}", vals[0], vals[1]));
                    }
                    Builtin::Hash => hash_expr(self.sigs, &args[0].ty, &vals[0]),
                    Builtin::MemAsText => vals[0].clone(),
                    Builtin::MemFind => format!("grz_find({}, {})", vals[0], vals[1]),
                    Builtin::MemFindLast => format!("grz_find_last({}, {})", vals[0], vals[1]),
                    Builtin::MemTextLen => {
                        let v = self.temp(&args[0].ty, &vals[0]);
                        format!("grz_utf8_len({v}.ptr, {v}.len)")
                    }
                    Builtin::MemTextBad => {
                        let v = self.temp(&args[0].ty, &vals[0]);
                        format!("grz_utf8_bad({v}.ptr, {v}.len)")
                    }
                    Builtin::MemNextRune => {
                        let v = self.temp(&args[0].ty, &vals[0]);
                        format!("grz_next_rune({v}.ptr, {})", vals[1])
                    }
                    Builtin::MemCopy => {
                        let to = self.temp(&args[0].ty, &vals[0]);
                        let from = self.temp(&args[1].ty, &vals[1]);
                        let at = self.loc(e.span);
                        self.line(&format!("grz_copy({to}, {from}, {at});"));
                        return String::new();
                    }
                    Builtin::MemPutRune => {
                        let v = self.temp(&args[0].ty, &vals[0]);
                        self.line(&format!("grz_put_rune({v}.ptr, {});", vals[1]));
                        return String::new();
                    }
                    Builtin::RuneFrom => {
                        let n = self.temp(&args[0].ty, &vals[0]);
                        let t = c_type(self.sigs, &e.ty);
                        format!("(({t}){{ .some = grz_is_rune({n}), .value = grz_is_rune({n}) ? {n} : 0 }})")
                    }
                    Builtin::PoolPlace | Builtin::PoolHeld => unreachable!("written above"),
                    Builtin::RuneLen => format!("grz_rune_len({})", vals[0]),
                    Builtin::MemPoolNumber => "grz_pool_number()".into(),
                    Builtin::MemPad => format!("grz_pad({}, {})", vals[0], vals[1]),
                    Builtin::SysAlloc => format!("grz_sys_alloc({}, {})", vals[0], vals[1]),
                    Builtin::SysGrow => {
                        format!("grz_sys_grow({}, {}, {})", vals[0], vals[1], vals[2])
                    }
                    Builtin::SysFree => {
                        self.line(&format!("grz_sys_free({});", vals[0]));
                        return String::new();
                    }
                    Builtin::MemSlideDown | Builtin::MemSlideUp => {
                        let Ty::Slice(elem, _) = &args[0].ty else {
                            unreachable!("`slide` takes a slice")
                        };
                        let down = *b == Builtin::MemSlideDown;
                        let s = self.temp(&args[0].ty, &vals[0]);
                        let t = c_type(self.sigs, elem);
                        let (to, from, zero) = if down {
                            ("ptr", "ptr + 1", format!("{s}.len - 1"))
                        } else {
                            ("ptr + 1", "ptr", "0".to_string())
                        };
                        self.line(&format!(
                            "if ({s}.len > 1) memmove({s}.{to}, {s}.{from}, ({s}.len - 1) * sizeof({t}));"
                        ));
                        self.line(&format!(
                            "if ({s}.len > 0) memset(&{s}.ptr[{zero}], 0, sizeof({t}));"
                        ));
                        return String::new();
                    }
                    Builtin::MemDropEach | Builtin::MemClearEach => {
                        let Ty::Slice(elem, _) = &args[0].ty else {
                            unreachable!("`drop_each` takes a slice")
                        };
                        if !self.sigs.is_resource(elem) && *b == Builtin::MemClearEach {
                            let s = self.temp(&args[0].ty, &vals[0]);
                            let t = c_type(self.sigs, elem);
                            self.line(&format!(
                                "if ({s}.len > 0) memset({s}.ptr, 0, {s}.len * sizeof({t}));"
                            ));
                        } else if self.sigs.is_resource(elem) {
                            // Each place is zero after its drop, so a later
                            // assignment there gives back nothing.
                            let b = self.temp(&args[0].ty, &vals[0]);
                            let t = c_type(self.sigs, elem);
                            self.line(&format!(
                                "for (size_t grz_i = 0; grz_i < {b}.len; grz_i++) {{ grz_drop_{t}(&{b}.ptr[grz_i]); memset(&{b}.ptr[grz_i], 0, sizeof({t})); }}"
                            ));
                        } else {
                            self.line(&format!("(void){};", vals[0]));
                        }
                        return String::new();
                    }
                    Builtin::MemRenew | Builtin::MemDiscard => {
                        return self.mem_block(*b, args, &vals, &e.ty);
                    }
                    Builtin::FsReadLine => {
                        return self.fs_result(
                            &e.ty,
                            &format!("grz_fs_read_line({}, {}", vals[0], vals[1]),
                        );
                    }
                };
                self.temp(&e.ty, &call)
            }
            TExprKind::CallSwap(f, args) => {
                let mut vals = self.in_order(&args.iter().collect::<Vec<_>>());
                vals.reverse();
                let call = self.call_c(*f, &vals, e.span);
                self.temp(&e.ty, &call)
            }
            TExprKind::Call(f, args) => {
                let vals = self.in_order(&args.iter().collect::<Vec<_>>());
                // The contract is tested at the call, where a broken one is
                // the caller's defect (Chapter 12).
                if !self.sigs.fns[*f].contract.is_empty() {
                    let test = format!("{}_where({})", self.sigs.fns[*f].c_name, vals.join(", "));
                    let loc = self.loc(e.span);
                    self.line(&format!(
                        "if (__builtin_expect(!{test}, 0)) grz_trap(\"contract\", {loc});"
                    ));
                }
                let call = self.call_c(*f, &vals, e.span);
                if e.ty == Ty::Void {
                    self.line(&format!("{call};"));
                    String::new()
                } else {
                    self.temp(&e.ty, &call)
                }
            }
            TExprKind::Unary(op, x, mode) => {
                let v = self.expr(x);
                let r = match (op, &x.ty) {
                    (UnOp::Neg, Ty::Int(it)) => match mode {
                        ArithMode::Checked if self.spec.is_some() => {
                            let flag = self.spec_flag(e.span);
                            format!("grz_fneg_{}({v}, &{flag})", it.name())
                        }
                        ArithMode::Checked => {
                            format!("grz_neg_{}({v}, {})", it.name(), self.loc(e.span))
                        }
                        ArithMode::Wrap => format!("grz_wneg_{}({v})", it.name()),
                        ArithMode::Sat => format!("grz_sneg_{}({v})", it.name()),
                        ArithMode::Report => {
                            let flag = self.report.last().cloned().unwrap_or_default();
                            format!("grz_oneg_{}({v}, &{flag})", it.name())
                        }
                    },
                    (UnOp::Neg, _) => format!("(-{v})"),
                    (UnOp::Not, _) => format!("(!{v})"),
                    (UnOp::BitNot, Ty::Int(it)) => format!("grz_not_{}({v})", it.name()),
                    (UnOp::BitNot, _) => format!("(~{v})"),
                };
                self.temp(&e.ty, &r)
            }
            TExprKind::Binary(op, a, b, mode) => self.binary(*op, *mode, a, b, e),
            TExprKind::Widen(x) => {
                let v = self.expr(x);
                format!("(({}){v})", c_type(self.sigs, &e.ty))
            }
            TExprKind::Convert(kind, x) => self.convert(*kind, x, e),
            TExprKind::InitStruct(sid, fields) => {
                let vals = self.in_order(&fields.iter().map(|(_, v)| v).collect::<Vec<_>>());
                let t = c_type(self.sigs, &e.ty);
                let name = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                for ((i, _), v) in fields.iter().zip(vals) {
                    let f = c_ident(&self.sigs.structs[sid.0].fields[*i].name);
                    self.line(&format!("{name}.{f} = {v};"));
                }
                if self.sigs.structs[sid.0].drops {
                    self.line(&format!("{name}.grz_live = true;"));
                }
                name
            }
            TExprKind::InitArray(items) => {
                let vals = self.in_order(&items.iter().collect::<Vec<_>>());
                let t = c_type(self.sigs, &e.ty);
                let name = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                for (i, v) in vals.into_iter().enumerate() {
                    self.line(&format!("{name}.data[{i}] = {v};"));
                }
                name
            }
            TExprKind::Zero | TExprKind::NoneValue => {
                if is_aggregate(&e.ty) {
                    format!("grz_zero_{}()", c_type(self.sigs, &e.ty))
                } else {
                    match &e.ty {
                        Ty::Opt(t) if matches!(**t, Ty::Ref(..)) => {
                            format!("(({})NULL)", c_type(self.sigs, &e.ty))
                        }
                        Ty::Slice(..) | Ty::File | Ty::Opt(_) => {
                            format!("(({}){{0}})", c_type(self.sigs, &e.ty))
                        }
                        Ty::Bool => "false".into(),
                        Ty::Float(ft) => float_lit(*ft, 0.0),
                        t => self.lit(t, 0),
                    }
                }
            }
            TExprKind::Print { newline, parts } => {
                let mut vals = Vec::new();
                // Every value is taken first, in order, before anything is
                // written; a `show` is called on its copy at its place in the
                // text.
                let values: Vec<&TExpr> = parts
                    .iter()
                    .filter_map(|p| match p {
                        FmtPart::Value(v, _) => Some(v),
                        _ => None,
                    })
                    .collect();
                for (k, v) in values.iter().enumerate() {
                    let s = if v.ty == Ty::Void {
                        self.show_call(v)
                    } else {
                        let s = self.expr(v);
                        self.hold(s, v, values[k + 1..].iter().copied())
                    };
                    vals.push((v.ty.clone(), s));
                }
                if let Some((own, block)) = self.sink_own.take() {
                    for (v, (ty, s)) in values.iter().zip(&vals) {
                        match ty {
                            Ty::Int(_) | Ty::Ranged(_) | Ty::Bool | Ty::Rune | Ty::Float(_) => {}
                            Ty::Slice(..) if matches!(v.kind, TExprKind::Str(_)) => {}
                            Ty::Slice(..) => self.line(&format!(
                                "if ((uintptr_t){s}.ptr - (uintptr_t){block}.ptr < {block}.len) {own} = true;"
                            )),
                            _ => self.line(&format!("{own} = true;")),
                        }
                    }
                }
                if let Some(on) = self.sink_on.take() {
                    self.line(&on);
                }
                let mut vals = vals.into_iter();
                for p in parts {
                    match p {
                        FmtPart::Text(t) => {
                            let lit = c_string(t);
                            self.line(&format!("grz_print_text({lit}, {});", t.len()));
                        }
                        FmtPart::Value(_, form) => {
                            let (ty, s) = vals.next().expect("one value per part");
                            if ty == Ty::Void {
                                self.line(&format!("{s};"));
                                continue;
                            }
                            let call = print_form(self.sigs, &ty, &s, *form, "print");
                            self.line(&call);
                        }
                    }
                }
                if *newline {
                    self.line("grz_print_nl();");
                }
                String::new()
            }
            TExprKind::BitMethod(op, recv, args) => {
                let Ty::Int(it) = recv.ty else {
                    unreachable!("bit methods are checked on integers")
                };
                let x = self.expr(recv);
                let x = self.hold(x, recv, args);
                if matches!(op, BitOp::Rotl | BitOp::Rotr) {
                    let c = self.expr(&args[0]);
                    let count = match &args[0].ty {
                        Ty::Int(ct) if ct.signed() => format!("(uint64_t)(int64_t){c}"),
                        _ => format!("(uint64_t){c}"),
                    };
                    let call = format!("grz_{}_{}({x}, {count})", op.name(), it.name());
                    return self.temp(&e.ty, &call);
                }
                let positions = if matches!(op, BitOp::Bit | BitOp::WithBit) {
                    1
                } else {
                    2
                };
                let mut vals = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    let v = self.expr(a);
                    let v = self.hold(v, a, &args[i + 1..]);
                    vals.push(match &a.ty {
                        Ty::Int(pt) if i < positions && pt.signed() => {
                            format!("grz_count_s((int64_t){v})")
                        }
                        _ if i < positions => format!("(uint64_t){v}"),
                        _ => v,
                    });
                }
                let call = format!(
                    "grz_{}_{}({x}, {}, {})",
                    op.name(),
                    it.name(),
                    vals.join(", "),
                    self.loc(e.span)
                );
                self.temp(&e.ty, &call)
            }
            TExprKind::Ask(it, prompt) => {
                let q = c_string(prompt);
                let call = if it.signed() {
                    format!(
                        "({})grz_ask_s({q}, {}, INT64_C({}), INT64_C({}), {})",
                        int_c(*it),
                        prompt.len(),
                        if it.min() == i64::MIN as i128 {
                            "-9223372036854775807) - INT64_C(1".to_string()
                        } else {
                            it.min().to_string()
                        },
                        it.max(),
                        self.loc(e.span)
                    )
                } else {
                    let max = if *it == IntTy::Usize {
                        "(uint64_t)SIZE_MAX".to_string()
                    } else {
                        format!("UINT64_C({})", it.max())
                    };
                    format!(
                        "({})grz_ask_u({q}, {}, {max}, {})",
                        int_c(*it),
                        prompt.len(),
                        self.loc(e.span)
                    )
                };
                self.temp(&e.ty, &call)
            }
            TExprKind::EnumValue(eid, i, args) => {
                let vals = self.in_order(&args.iter().collect::<Vec<_>>());
                let info = &self.sigs.enums[eid.0];
                let tag = int_lit(info.tag_ty(), info.variants[*i].value);
                let t = c_type(self.sigs, &e.ty);
                if !info.has_data() {
                    return format!("(({t}){tag})");
                }
                let vn = variant_c(&info.variants[*i].name);
                let names: Vec<String> = info.variants[*i]
                    .fields
                    .iter()
                    .map(|f| c_ident(&f.name))
                    .collect();
                let name = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                self.line(&format!("{name}.tag = {tag};"));
                for (f, v) in names.iter().zip(vals) {
                    self.line(&format!("{name}.as.{vn}.{f} = {v};"));
                }
                name
            }
            TExprKind::EnumNumber(x) => {
                let v = self.expr(x);
                let Ty::Enum(eid) = &x.ty else {
                    return v;
                };
                let tag = if self.sigs.enums[eid.0].has_data() {
                    format!("{v}.tag")
                } else {
                    v
                };
                format!("(({}){tag})", c_type(self.sigs, &e.ty))
            }
            TExprKind::EnumFrom(eid, n) => {
                let v = self.expr(n);
                let name = self.sigs.enums[eid.0].c_name.clone();
                self.temp(&e.ty, &format!("grz_from_{name}({v})"))
            }
            TExprKind::WrapSome(x) => {
                let v = self.expr(x);
                if x.ty.is_slice() || matches!(x.ty, Ty::Ref(..)) {
                    return v;
                }
                let t = c_type(self.sigs, &e.ty);
                self.temp(&e.ty, &some_value(self.sigs, &x.ty, &t, &v))
            }
            TExprKind::Is(x, pat) => {
                let v = self.expr(x);
                let t = self.temp(&x.ty, &v);
                let test = pat_test(self.sigs, &x.ty, pat, &t);
                let r = self.temp(&Ty::Bool, &test);
                let mut binds = Vec::new();
                pat_binds(self.sigs, &x.ty, pat, &t, &mut binds);
                if !binds.is_empty() {
                    self.line(&format!("if ({r}) {{"));
                    self.indent += 1;
                    for (id, from) in binds {
                        let n = self.local(id).c_name.clone();
                        self.line(&format!("{n} = {from};"));
                    }
                    self.indent -= 1;
                    self.line("}");
                }
                r
            }
            TExprKind::OrElse(opt, fallback) => {
                let v = self.expr(opt);
                let t = self.temp(&opt.ty, &v);
                let ty = c_type(self.sigs, &e.ty);
                let zero = self.zero_value(&e.ty);
                let r = self.fresh("r");
                self.line(&format!("{ty} {r} = {zero};"));
                let test = opt_test(self.sigs, &opt.ty, &t, true);
                let value = opt_value(&opt.ty, &t);
                self.line(&format!("if ({test}) {{"));
                self.indent += 1;
                self.line(&format!("{r} = ({ty}){value};"));
                self.indent -= 1;
                self.line("} else {");
                self.indent += 1;
                let f = self.expr(fallback);
                self.line(&format!("{r} = {f};"));
                self.indent -= 1;
                self.line("}");
                r
            }
            TExprKind::OrElseBlock(opt, body) => {
                let v = self.expr(opt);
                let t = self.temp(&opt.ty, &v);
                let test = opt_test(self.sigs, &opt.ty, &t, false);
                self.line(&format!("if ({test}) {{"));
                self.indent += 1;
                self.body(body, false);
                self.indent -= 1;
                self.line("}");
                let ty = c_type(self.sigs, &e.ty);
                format!("(({ty}){})", opt_value(&opt.ty, &t))
            }
            TExprKind::WrapOk(x) => {
                let v = self.expr(x);
                let t = c_type(self.sigs, &e.ty);
                let r = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                self.line(&format!("{r}.as.ok = {v};"));
                r
            }
            TExprKind::OkVoid => {
                let t = c_type(self.sigs, &e.ty);
                format!("grz_zero_{t}()")
            }
            TExprKind::WrapErr(x) => {
                let v = self.expr(x);
                let t = c_type(self.sigs, &e.ty);
                let r = self.temp(&e.ty, &format!("grz_zero_{t}()"));
                self.line(&format!("{r}.is_err = true;"));
                self.line(&format!("{r}.as.err = {v};"));
                let fname = c_string(self.sigs.fns[self.f.id].name.as_bytes());
                self.line(&format!("GRZ_ERR_BEGIN({}, {fname});", self.loc(e.span)));
                r
            }
            TExprKind::Try(x) => {
                self.tries.push(None);
                let v = self.expr(x);
                self.tries.pop();
                v
            }
            TExprKind::Unwrap(x, wrap) => self.unwrap(x, *wrap, e),
            TExprKind::TryElse(x, fallback) => {
                let ty = c_type(self.sigs, &e.ty);
                let zero = self.zero_value(&e.ty);
                let r = self.fresh("r");
                let ok = self.fresh("ok");
                if e.ty != Ty::Void {
                    self.line(&format!("{ty} {r} = {zero};"));
                }
                self.line(&format!("bool {ok} = false;"));
                self.line("do {");
                self.indent += 1;
                self.tries.push(Some(self.handled()));
                let v = self.expr(x);
                self.tries.pop();
                if e.ty != Ty::Void {
                    self.line(&format!("{r} = {v};"));
                }
                self.line(&format!("{ok} = true;"));
                self.indent -= 1;
                self.line("} while (0);");
                self.line(&format!("if (!{ok}) {{"));
                self.indent += 1;
                let f = self.expr(fallback);
                if e.ty != Ty::Void {
                    self.line(&format!("{r} = {f};"));
                }
                self.indent -= 1;
                self.line("}");
                if e.ty == Ty::Void {
                    return String::new();
                }
                r
            }
            TExprKind::TryElseBlock(x, body) => {
                let ty = c_type(self.sigs, &e.ty);
                let zero = self.zero_value(&e.ty);
                let r = self.fresh("r");
                let ok = self.fresh("ok");
                if e.ty != Ty::Void {
                    self.line(&format!("{ty} {r} = {zero};"));
                }
                self.line(&format!("bool {ok} = false;"));
                self.line("do {");
                self.indent += 1;
                self.tries.push(Some(self.handled()));
                let v = self.expr(x);
                self.tries.pop();
                if e.ty != Ty::Void {
                    self.line(&format!("{r} = {v};"));
                }
                self.line(&format!("{ok} = true;"));
                self.indent -= 1;
                self.line("} while (0);");
                self.line(&format!("if (!{ok}) {{"));
                self.indent += 1;
                self.body(body, false);
                self.indent -= 1;
                self.line("}");
                if e.ty == Ty::Void {
                    return String::new();
                }
                r
            }
            TExprKind::Checked(x) => {
                let flag = self.fresh("of");
                self.line(&format!("bool {flag} = false;"));
                self.report.push(flag.clone());
                let v = self.expr(x);
                self.report.pop();
                let t = c_type(self.sigs, &e.ty);
                self.temp(
                    &e.ty,
                    &format!("({flag} ? grz_zero_{t}() : (({t}){{ .some = true, .value = {v} }}))"),
                )
            }
            TExprKind::Panic(text) => {
                let v = self.expr(text);
                self.line(&format!("grz_panic({v}, {});", self.loc(e.span)));
                String::new()
            }
            TExprKind::Assert { cond, text, msg } => {
                // A block of its own, for the names of the condition's patterns.
                self.line("{");
                self.indent += 1;
                self.declare_binds(cond);
                let c = self.expr(cond);
                self.line(&format!("if (!({c})) {{"));
                self.indent += 1;
                let lit = c_string(text);
                self.line(&format!("grz_assert_begin({lit}, {});", self.loc(e.span)));
                if !msg.is_empty() {
                    self.line("grz_eprint_text(\"  \", 2);");
                    for p in msg {
                        match p {
                            FmtPart::Text(t) => {
                                let lit = c_string(t);
                                self.line(&format!("grz_eprint_text({lit}, {});", t.len()));
                            }
                            FmtPart::Value(v, form) => {
                                let s = self.expr(v);
                                let call = print_form(self.sigs, &v.ty, &s, *form, "eprint");
                                self.line(&call);
                            }
                        }
                    }
                    self.line("fputc('\\n', stderr);");
                }
                self.line("grz_assert_end();");
                self.indent -= 1;
                self.line("}");
                self.indent -= 1;
                self.line("}");
                String::new()
            }
            TExprKind::Error | TExprKind::ValueParam(_) => "0".into(),
            TExprKind::Take(place) => {
                let p = self.place(place);
                let p = self.used(p, place);
                let v = self.temp(&e.ty, &p);
                let z = self.zero_value(&e.ty);
                self.line(&format!("{p} = {z};"));
                v
            }
        }
    }

    /// The `T!fs.Error` of a function of `std.fs`, which reports its error as
    /// a number and writes its value through the last argument. The error
    /// starts a path with no place of its own: the `try`s add theirs.
    /// The call of a `show` inside a format, with its value copied now so
    /// that it is taken in order with the others.
    fn show_call(&mut self, v: &TExpr) -> String {
        match &v.kind {
            TExprKind::Call(f, args) => {
                let TExprKind::Borrow(value) = &args[0].kind else {
                    unreachable!("a `show` takes its value by reference")
                };
                let s = self.expr(value);
                let copy = self.temp(&value.ty, &s);
                let out = self.expr(&args[1]);
                format!("{}(&{copy}, {out})", self.sigs.fns[*f].c_name)
            }
            TExprKind::DynCall(i, k, recv, args) => {
                let s = self.expr(recv);
                let r = self.temp(&recv.ty, &s);
                let out = self.expr(&args[0]);
                let name = c_ident(&self.sigs.table_fns(*i)[*k].name);
                format!("{r}.vt->{name}({r}.self, {out})")
            }
            _ => unreachable!("a value with no type in a format is a `show`"),
        }
    }

    /// `text.format(...)` on a text with an allocator: the text is written
    /// into the free part of its block, and the block grows once to the size
    /// the first pass counted when it did not fit, for a second pass; the
    /// values are taken once, before either. At the end the new text moves
    /// to the start, and every byte past it is zero again. When the block
    /// cannot grow, the text is left as it was.
    fn format_grow(
        &mut self,
        place: &TExpr,
        d: usize,
        c: usize,
        print: &TExpr,
        fail: &TExpr,
        ty: &Ty,
    ) -> String {
        let Ty::Struct(s) = place.ty else {
            unreachable!("a text is a struct")
        };
        let info = &self.sigs.structs[s.0];
        let a = info
            .fields
            .iter()
            .position(|f| matches!(f.ty, Ty::Dyn(..)))
            .expect("a text with an allocator holds it");
        let alloc_ty = info.fields[a].ty.clone();
        let Ty::Dyn(i, _) = alloc_ty else {
            unreachable!()
        };
        let given = self.sigs.ifaces[i]
            .fns
            .iter()
            .find(|f| f.name == "allocate")
            .map(|f| f.ret.clone())
            .expect("`mem.Allocator` has `allocate`");
        let (dn, cn, an) = (
            self.field_name(&place.ty, d),
            self.field_name(&place.ty, c),
            self.field_name(&place.ty, a),
        );
        let p = self.lvalue(place);
        let loc = self.loc(place.span);
        let start = self.fresh("grz_fc");
        let sink = self.fresh("grz_fs");
        let prev = self.fresh("grz_fp");
        let pass = self.fresh("grz_fn");
        let first = self.fresh("grz_fw");
        let failed = self.fresh("grz_ff");
        self.line(&format!("size_t {start} = 0;"));
        self.line(&format!("grz_sink_t {sink} = {{0}};"));
        self.line(&format!("grz_sink_t *{prev} = grz_sink;"));
        self.line(&format!("int {pass} = 0;"));
        self.line(&format!("size_t {first} = 0;"));
        self.line(&format!("bool {failed} = false;"));
        // A value may be a part of the text itself. The block it is in then
        // stays until the second pass has read it.
        let own = self.fresh("grz_fo");
        let old = self.fresh("grz_fb");
        self.line(&format!("bool {own} = false;"));
        self.line(&format!("grz_sl_u8 {old} = {{0}};"));
        // Taking the values may change the text, so where it ends is read
        // after them.
        self.sink_on = Some(format!(
            "{start} = {p}.{cn}; {sink} = (grz_sink_t){{ {p}.{dn}.ptr ? {p}.{dn}.ptr + {start} : NULL, {p}.{dn}.len - {start}, 0, false, 0 }}; for (;;) {{ grz_sink = &{sink};"
        ));
        self.sink_own = Some((own.clone(), format!("{p}.{dn}")));
        self.expr(print);
        self.line(&format!("grz_sink = {prev};"));
        self.line(&format!("if (!{sink}.full || {pass} == 1) break;"));
        self.line(&format!("{pass} = 1;"));
        self.line(&format!("{first} = {sink}.len;"));
        let want = self.fresh("grz_fz");
        self.line(&format!(
            "size_t {want} = {sink}.need > SIZE_MAX - {start} ? SIZE_MAX : {start} + {sink}.need;"
        ));
        let call = format!(
            "{p}.{dn}.len == 0 || {own} || !{p}.{an}.vt->grz_std ? {p}.{an}.vt->{al}({p}.{an}.self, {want}, 1) : {p}.{an}.vt->{gr}({p}.{an}.self, {p}.{dn}, {want}, 1)",
            al = c_ident("allocate"),
            gr = c_ident("grow")
        );
        let g = self.temp(&given, &call);
        self.line(&format!("if ({g}.is_err) {{ {failed} = true; break; }}"));
        self.line(&format!(
            "if ({g}.as.ok.len < {want}) grz_panic({}, {loc});",
            c_text("the allocator gave a block smaller than asked or not aligned")
        ));
        self.line(&format!(
            "if ({p}.{dn}.len > 0 && ({own} || !{p}.{an}.vt->grz_std)) {{"
        ));
        self.indent += 1;
        self.line(&format!("memmove({g}.as.ok.ptr, {p}.{dn}.ptr, {start});"));
        self.line(&format!("{old} = {p}.{dn};"));
        self.indent -= 1;
        self.line("}");
        self.line(&format!(
            "memset({g}.as.ok.ptr + {start}, 0, {g}.as.ok.len - {start});"
        ));
        self.line(&format!("{p}.{dn} = {g}.as.ok;"));
        self.line(&format!(
            "{sink} = (grz_sink_t){{ {p}.{dn}.ptr + {start}, {p}.{dn}.len - {start}, 0, false, 0 }};"
        ));
        self.line("}");
        self.line(&format!(
            "if ({old}.len > 0) {p}.{an}.vt->{}({p}.{an}.self, {old});",
            c_ident("free")
        ));
        let r = self.temp(ty, &format!("grz_zero_{}()", c_type(self.sigs, ty)));
        let used = format!("({first} > {sink}.len ? {first} : {sink}.len)");
        self.line(&format!("if ({failed} || {sink}.full) {{"));
        self.indent += 1;
        self.line(&format!(
            "if ({used} > 0) memset({p}.{dn}.ptr + {start}, 0, {used});"
        ));
        let f = self.expr(fail);
        self.line(&format!("{r} = {f};"));
        self.indent -= 1;
        self.line("} else {");
        self.indent += 1;
        self.line(&format!(
            "if ({sink}.len > 0) memmove({p}.{dn}.ptr, {p}.{dn}.ptr + {start}, {sink}.len);"
        ));
        self.line(&format!(
            "if ({start} + {used} > {sink}.len) memset({p}.{dn}.ptr + {sink}.len, 0, {start} + {used} - {sink}.len);"
        ));
        self.line(&format!("{p}.{cn} = {sink}.len;"));
        self.indent -= 1;
        self.line("}");
        r
    }

    /// `mem.renew` and `mem.discard` (R11): a block of elements asked of an
    /// allocator through its table, in bytes, with the alignment of the
    /// element type; the new elements of a renewed block are zero.
    fn mem_block(&mut self, b: Builtin, args: &[TExpr], vals: &[String], ty: &Ty) -> String {
        let Ty::Dyn(i, _) = args[0].ty else {
            unreachable!("an allocator is a `dyn`")
        };
        let Ty::Slice(elem, _) = &args[1].ty else {
            unreachable!("a block is a slice")
        };
        let t = c_type(self.sigs, elem);
        let a = self.temp(&args[0].ty, &vals[0]);
        let old = self.temp(&args[1].ty, &vals[1]);
        let bytes = format!("(grz_sl_u8){{ (uint8_t *){old}.ptr, {old}.len * sizeof({t}) }}");
        let entry = |name: &str| c_ident(name);
        if b == Builtin::MemDiscard {
            self.line(&format!(
                "if ({old}.len > 0) {a}.vt->{}({a}.self, {bytes});",
                entry("free")
            ));
            return String::new();
        }
        let iface = &self.sigs.ifaces[i];
        let given = iface
            .fns
            .iter()
            .find(|f| f.name == "allocate")
            .map(|f| f.ret.clone())
            .expect("`mem.Allocator` has `allocate`");
        let n = self.fresh("count");
        self.line(&format!("size_t {n} = {};", vals[2]));
        let size = self.fresh("size");
        self.line(&format!(
            "size_t {size} = {n} > SIZE_MAX / sizeof({t}) ? SIZE_MAX : {n} * sizeof({t});"
        ));
        let resource = self.sigs.is_resource(elem);
        let loc = self.loc(args[1].span);
        // An allocator the program writes is asked only for new blocks: the
        // elements are copied here, so a block it gives is never read before
        // it is written, and a resource is never held in its memory, which
        // it could give twice.
        if resource {
            self.line(&format!(
                "if (!{a}.vt->grz_std) grz_panic({}, {loc});",
                c_text("a collection of resources needs an allocator of the library")
            ));
        }
        let call = format!(
            "{old}.len == 0 || !{a}.vt->grz_std ? {a}.vt->{}({a}.self, {size}, _Alignof({t})) : {a}.vt->{}({a}.self, {bytes}, {size}, _Alignof({t}))",
            entry("allocate"),
            entry("grow")
        );
        let g = self.temp(&given, &call);
        let rt = c_type(self.sigs, ty);
        let r = self.temp(ty, &format!("grz_zero_{rt}()"));
        self.line(&format!("if ({g}.is_err) {{"));
        self.indent += 1;
        self.line(&format!("{r}.is_err = true;"));
        self.line(&format!("{r}.as.err = {g}.as.err;"));
        self.indent -= 1;
        self.line("} else {");
        self.indent += 1;
        self.line(&format!(
            "if ({g}.as.ok.len < {size} || (uintptr_t){g}.as.ok.ptr % _Alignof({t}) != 0) grz_panic({}, {loc});",
            c_text("the allocator gave a block smaller than asked or not aligned")
        ));
        self.line(&format!("if ({old}.len > 0 && !{a}.vt->grz_std) {{"));
        self.indent += 1;
        self.line(&format!(
            "memmove({g}.as.ok.ptr, {old}.ptr, ({old}.len < {n} ? {old}.len : {n}) * sizeof({t}));"
        ));
        self.line(&format!("{a}.vt->{}({a}.self, {bytes});", entry("free")));
        self.indent -= 1;
        self.line("}");
        self.line(&format!("{r}.as.ok.ptr = ({t} *){g}.as.ok.ptr;"));
        self.line(&format!("{r}.as.ok.len = {n};"));
        // A new place is written before it is read, except by the assignment
        // to a resource, which first gives back the zero value there.
        if self.sigs.is_resource(elem) {
            self.line(&format!(
                "if ({n} > {old}.len) memset({r}.as.ok.ptr + {old}.len, 0, ({n} - {old}.len) * sizeof({t}));"
            ));
        }
        self.indent -= 1;
        self.line("}");
        r
    }

    fn fs_result(&mut self, ty: &Ty, call: &str) -> String {
        let t = c_type(self.sigs, ty);
        let r = self.temp(ty, &format!("grz_zero_{t}()"));
        let code = self.fresh("code");
        self.line(&format!("int {code} = {call}, &{r}.as.ok);"));
        self.line(&format!("if ({code} != 0) {{"));
        self.indent += 1;
        self.line(&format!("{r}.is_err = true;"));
        self.line(&format!("{r}.as.err = (grz_fs_Error)({code} - 1);"));
        self.line("GRZ_ERR_BEGIN(NULL, 0, NULL);");
        self.indent -= 1;
        self.line("}");
        r
    }

    /// An error union inside a `try`: the value when it succeeded. On an
    /// error, the `try` either returns it from the function, after the
    /// cleanup of every open block, or leaves to its `else`.
    fn unwrap(&mut self, x: &TExpr, wrap: Option<usize>, e: &TExpr) -> String {
        let v = self.expr(x);
        let t = self.temp(&x.ty, &v);
        self.line(&format!("if ({t}.is_err) {{"));
        self.indent += 1;
        match self.tries.last().cloned().flatten() {
            Some(ok) => {
                // The parts made since the `try` began end with it.
                let exits = &self.scopes[self.scopes.len() - 1].1;
                let parts: Vec<_> = exits[ok.exits..]
                    .iter()
                    .filter_map(|e| match e {
                        Exit::Part(name, ty) => Some((name.clone(), c_type(self.sigs, ty))),
                        _ => None,
                    })
                    .collect();
                for (name, t) in parts.iter().rev() {
                    self.line(&format!("grz_drop_{t}(&{name});"));
                }
                self.line("break;");
            }
            None => {
                let info = &self.sigs.fns[self.f.id];
                let ret = info.ret.clone();
                let fname = c_string(info.name.as_bytes());
                self.line(&format!("GRZ_ERR_STEP({}, {fname});", self.loc(e.span)));
                let rt = c_type(self.sigs, &ret);
                let r = self.fresh("r");
                self.line(&format!("{rt} {r} = grz_zero_{rt}();"));
                self.line(&format!("{r}.is_err = true;"));
                match (wrap, &ret) {
                    (Some(i), Ty::Res(_, err)) => {
                        let Ty::Enum(eid) = &**err else {
                            unreachable!("the error of a T!E is an enum")
                        };
                        let info = &self.sigs.enums[eid.0];
                        let var = &info.variants[i];
                        let tag = int_lit(info.tag_ty(), var.value);
                        let vn = variant_c(&var.name);
                        let fname = c_ident(&var.fields[0].name);
                        self.line(&format!("{r}.as.err.tag = {tag};"));
                        self.line(&format!("{r}.as.err.as.{vn}.{fname} = {t}.as.err;"));
                    }
                    _ => self.line(&format!("{r}.as.err = {t}.as.err;")),
                }
                for i in (0..self.scopes.len()).rev() {
                    self.drop_scope(i);
                }
                self.line(&format!("return {r};"));
            }
        }
        self.indent -= 1;
        self.line("}");
        match &x.ty {
            Ty::Res(ok, _) if **ok == Ty::Void => String::new(),
            _ => format!("{t}.as.ok"),
        }
    }

    /// The C expression of the zero value of a type.
    fn zero_value(&self, ty: &Ty) -> String {
        if is_aggregate(ty) {
            return format!("grz_zero_{}()", c_type(self.sigs, ty));
        }
        match ty {
            Ty::Ref(..) => format!("(({})NULL)", c_type(self.sigs, ty)),
            Ty::Opt(t) if matches!(**t, Ty::Ref(..)) => {
                format!("(({})NULL)", c_type(self.sigs, ty))
            }
            Ty::Slice(..) | Ty::File | Ty::Opt(_) | Ty::Fn(_) | Ty::Dyn(..) => {
                format!("(({}){{0}})", c_type(self.sigs, ty))
            }
            Ty::Bool => "false".into(),
            Ty::Float(ft) => float_lit(*ft, 0.0),
            t => self.lit(t, 0),
        }
    }

    /// Declares, before a condition, the variables its patterns give values
    /// to, so that they live in the block the condition guards.
    fn declare_binds(&mut self, c: &TExpr) {
        fn walk(e: &TExpr, out: &mut Vec<LocalId>) {
            match &e.kind {
                TExprKind::Is(_, p) => p.binds(out),
                TExprKind::Binary(_, a, b, _) => {
                    walk(a, out);
                    walk(b, out);
                }
                _ => {}
            }
        }
        let mut ids = Vec::new();
        walk(c, &mut ids);
        for id in ids {
            let l = self.local(id).clone();
            let t = self.local_type(&l);
            let z = if l.by_ref {
                "NULL".to_string()
            } else {
                self.zero_value(&l.ty)
            };
            self.line(&format!("{t} {} = {z};", l.c_name));
            self.line(&format!("(void){};", l.c_name));
        }
    }

    /// `switch`: the value goes into a temporary, and the cases are tried in
    /// order. A C `switch` on the tag when every case names whole variants
    /// and no case leaves an enclosing loop with `break`; a chain of `if`
    /// otherwise.
    fn switch(&mut self, scrutinee: &TExpr, cases: &[TCase], moved: bool, span: Span) {
        self.directive(span);
        self.line("{");
        self.indent += 1;
        let v = self.expr(scrutinee);
        let ty = scrutinee.ty.clone();
        let s = self.temp(&ty, &v);
        let owned = moved && self.sigs.is_resource(&ty);
        self.scopes.push((false, Vec::new()));
        if owned {
            let last = self.scopes.len() - 1;
            self.scopes[last].1.push(Exit::Drop(s.clone(), ty.clone()));
        }
        let simple = match &ty {
            Ty::Enum(_) => {
                cases.iter().all(|c| {
                    c.pats.iter().all(|p| match p {
                        TPat::Wild => true,
                        TPat::Variant(_, _, subs) => {
                            subs.iter().all(|q| matches!(q, TPat::Wild | TPat::Bind(_)))
                        }
                        _ => false,
                    })
                }) && !cases.iter().any(|c| loop_break(&c.body))
            }
            _ => false,
        };
        if simple {
            let Ty::Enum(eid) = &ty else { unreachable!() };
            let info = &self.sigs.enums[eid.0];
            let tag = if info.has_data() {
                format!("{s}.tag")
            } else {
                s.clone()
            };
            self.line(&format!("switch ({tag}) {{"));
            let has_default = cases
                .iter()
                .any(|c| c.pats.iter().any(|p| matches!(p, TPat::Wild)));
            for (k, c) in cases.iter().enumerate() {
                let mut labels = Vec::new();
                for p in &c.pats {
                    match p {
                        TPat::Variant(e, i, _) => {
                            let info = &self.sigs.enums[e.0];
                            labels.push(format!(
                                "case {}:",
                                int_lit(info.tag_ty(), info.variants[*i].value)
                            ));
                        }
                        _ => labels.push("default:".into()),
                    }
                }
                // The cases handle every value (E0601), so the last one
                // also takes what C could see as unhandled.
                if !has_default && k + 1 == cases.len() {
                    labels.push("default:".into());
                }
                self.line(&format!("{} {{", labels.join(" ")));
                self.case_body(&ty, c, &s, owned);
                self.line("} break;");
            }
            self.line("}");
        } else {
            for (k, c) in cases.iter().enumerate() {
                let tests: Vec<String> = c
                    .pats
                    .iter()
                    .map(|p| pat_test(self.sigs, &ty, p, &s))
                    .collect();
                let test = if tests.iter().any(|t| t == "1") {
                    "1".to_string()
                } else if tests.len() == 1 {
                    tests[0].clone()
                } else {
                    tests
                        .iter()
                        .map(|t| format!("({t})"))
                        .collect::<Vec<_>>()
                        .join(" || ")
                };
                // The cases handle every value (E0601): the last one needs
                // no test.
                let last = k + 1 == cases.len();
                let head = match (k, last) {
                    (0, true) => "{".to_string(),
                    (0, false) => format!("if ({test}) {{"),
                    (_, true) => "} else {".to_string(),
                    _ => format!("}} else if ({test}) {{"),
                };
                self.line(&head);
                self.case_body(&ty, c, &s, owned);
            }
            if !cases.is_empty() {
                self.line("}");
            }
        }
        let last = self.scopes.len() - 1;
        self.drop_scope(last);
        self.scopes.pop();
        self.indent -= 1;
        self.line("}");
    }

    /// The body of a `case`: its names take their parts of the value, and a
    /// resource it takes is no longer the `switch`'s to clean up.
    fn case_body(&mut self, ty: &Ty, c: &TCase, s: &str, owned: bool) {
        self.indent += 1;
        self.scopes.push((false, Vec::new()));
        let mut binds = Vec::new();
        if let Some(p) = c.pats.first() {
            pat_binds(self.sigs, ty, p, s, &mut binds);
        }
        for (id, from) in binds {
            let l = self.local(id).clone();
            let t = self.local_type(&l);
            self.line(&format!("{t} {} = {from};", l.c_name));
            self.line(&format!("(void){};", l.c_name));
            if !l.by_ref && self.sigs.is_resource(&l.ty) {
                if owned {
                    self.line(&format!("memset(&{from}, 0, sizeof {from});"));
                }
                let last = self.scopes.len() - 1;
                self.scopes[last]
                    .1
                    .push(Exit::Drop(l.c_name.clone(), l.ty.clone()));
            }
        }
        self.stmts(&c.body);
        let last = self.scopes.len() - 1;
        let ends = matches!(
            c.body.last(),
            Some(TStmt::Return(..) | TStmt::Break(_) | TStmt::Continue(_))
        );
        if !ends {
            self.drop_scope(last);
        }
        self.scopes.pop();
        self.indent -= 1;
    }

    fn convert(&mut self, kind: ConvKind, x: &TExpr, e: &TExpr) -> String {
        if let Ty::Ranged(r) = e.ty {
            return self.convert_range(kind, r, x, e);
        }
        let v = self.expr(x);
        let Ty::Int(to) = e.ty else {
            return format!("(({}){v})", c_type(self.sigs, &e.ty));
        };
        let n = to.name();
        let r = match (&x.ty, kind) {
            (Ty::Float(_), ConvKind::Sat) => format!("grz_sfrom_f_{n}((double){v})"),
            (Ty::Float(_), _) => format!("grz_from_f_{n}((double){v}, {})", self.loc(e.span)),
            (Ty::Int(from), k) => {
                let (src, cast) = if from.signed() {
                    ("s", "int64_t")
                } else {
                    ("u", "uint64_t")
                };
                match k {
                    ConvKind::Checked => {
                        format!("grz_from_{src}_{n}(({cast}){v}, {})", self.loc(e.span))
                    }
                    ConvKind::Wrap => format!("grz_wfrom_{src}_{n}(({cast}){v})"),
                    ConvKind::Sat => format!("grz_sfrom_{src}_{n}(({cast}){v})"),
                    ConvKind::Report => {
                        let flag = self.report.last().cloned().unwrap_or_default();
                        format!("grz_ofrom_{src}_{n}(({cast}){v}, &{flag})")
                    }
                }
            }
            _ => v,
        };
        self.temp(&e.ty, &r)
    }

    /// A value of the base type into a type with a range: trap `convert`
    /// outside it, or the nearest end with `sat`. The tests a range bound
    /// at an end of the base type would always pass, so they are left out.
    fn convert_range(&mut self, kind: ConvKind, r: RangeId, x: &TExpr, e: &TExpr) -> String {
        let info = &self.sigs.ranges[r.0];
        let (base, lo, max) = (info.base, info.lo, info.max);
        let v = self.expr(x);
        if x.cval.is_some() {
            return v;
        }
        let t = self.temp(&x.ty, &v);
        let (lo_c, max_c) = (int_lit(base, lo), int_lit(base, max));
        let below = (lo > base.min()).then(|| format!("{t} < {lo_c}"));
        let above = (max < base.max()).then(|| format!("{t} > {max_c}"));
        if kind == ConvKind::Sat {
            let mut r = t.clone();
            if let Some(a) = above {
                r = format!("({a} ? {max_c} : {r})");
            }
            if let Some(b) = below {
                r = format!("({b} ? {lo_c} : {r})");
            }
            return self.temp(&e.ty, &r);
        }
        let tests: Vec<String> = below.into_iter().chain(above).collect();
        if !tests.is_empty() {
            let loc = self.loc(e.span);
            self.line(&format!(
                "if (__builtin_expect({}, 0)) grz_trap(\"convert\", {loc});",
                tests.join(" || ")
            ));
        }
        t
    }

    fn binary(&mut self, op: BinOp, mode: ArithMode, a: &TExpr, b: &TExpr, e: &TExpr) -> String {
        if op.is_logic() {
            let av = self.expr(a);
            let t = self.temp(&Ty::Bool, &av);
            let test = if op == BinOp::And {
                t.clone()
            } else {
                format!("!{t}")
            };
            self.line(&format!("if ({test}) {{"));
            self.indent += 1;
            let bv = self.expr(b);
            self.line(&format!("{t} = {bv};"));
            self.indent -= 1;
            self.line("}");
            return t;
        }
        let av = self.expr(a);
        let av = self.hold(av, a, [b]);
        let bv = self.expr(b);
        if op.is_comparison() {
            let r = match &a.ty {
                Ty::Slice(..) if !matches!(op, BinOp::Eq | BinOp::Ne) => {
                    format!("(grz_order({av}, {bv}) {} 0)", op.symbol())
                }
                Ty::Struct(_) | Ty::Enum(_) | Ty::Slice(..) => {
                    let eq = eq_expr(self.sigs, &a.ty, &av, &bv);
                    if op == BinOp::Ne {
                        format!("(!{eq})")
                    } else {
                        eq
                    }
                }
                Ty::Int(it) => {
                    let f = match op {
                        BinOp::Eq => "eq",
                        BinOp::Ne => "ne",
                        BinOp::Lt => "lt",
                        BinOp::Le => "le",
                        BinOp::Gt => "gt",
                        _ => "ge",
                    };
                    format!("grz_{f}_{}({av}, {bv})", it.name())
                }
                _ => format!("({av} {} {bv})", op.symbol()),
            };
            return self.temp(&Ty::Bool, &r);
        }
        if let (Some(_), ArithMode::Checked, Ty::Int(it), BinOp::Add | BinOp::Sub | BinOp::Mul) =
            (&self.spec, mode, &e.ty, op)
        {
            let base = match op {
                BinOp::Add => "add",
                BinOp::Sub => "sub",
                _ => "mul",
            };
            let n = it.name();
            let flag = self.spec_flag(e.span);
            // A constant goes second, so the limit is a constant too (R3).
            let r = if matches!(b.kind, TExprKind::Int(_)) {
                format!("grz_f{base}k_{n}({av}, {bv}, &{flag})")
            } else if matches!(a.kind, TExprKind::Int(_)) && op != BinOp::Sub {
                format!("grz_f{base}k_{n}({bv}, {av}, &{flag})")
            } else {
                format!("grz_f{base}_{n}({av}, {bv}, &{flag})")
            };
            return self.temp(&e.ty, &r);
        }
        let r = self.arith(op, mode, &a.ty, &av, &b.ty, &bv, e.span);
        self.temp(&e.ty, &r)
    }

    /// A new flag for a checked operation of a choice's side, declared
    /// where it is used.
    fn spec_flag(&mut self, span: Span) -> String {
        let flag = self.fresh("f");
        self.line(&format!("bool {flag} = false;"));
        let loc = self.loc(span);
        if let Some(list) = self.spec.as_mut() {
            list.push((flag.clone(), loc));
        }
        flag
    }

    /// The C expression of an arithmetic or bitwise operation.
    #[allow(clippy::too_many_arguments)]
    fn arith(
        &mut self,
        op: BinOp,
        mode: ArithMode,
        ty: &Ty,
        av: &str,
        bty: &Ty,
        bv: &str,
        span: Span,
    ) -> String {
        let Ty::Int(it) = ty else {
            return format!("({av} {} {bv})", op.symbol());
        };
        let n = it.name();
        let loc = self.loc(span);
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul => {
                let base = match op {
                    BinOp::Add => "add",
                    BinOp::Sub => "sub",
                    _ => "mul",
                };
                match mode {
                    ArithMode::Checked => format!("grz_{base}_{n}({av}, {bv}, {loc})"),
                    ArithMode::Wrap => format!("grz_w{base}_{n}({av}, {bv})"),
                    ArithMode::Sat => format!("grz_s{base}_{n}({av}, {bv})"),
                    ArithMode::Report => {
                        let flag = self.report.last().cloned().unwrap_or_default();
                        format!("grz_o{base}_{n}({av}, {bv}, &{flag})")
                    }
                }
            }
            BinOp::Div => format!("grz_div_{n}({av}, {bv}, {loc})"),
            BinOp::Rem => format!("grz_rem_{n}({av}, {bv}, {loc})"),
            BinOp::BitAnd => format!("grz_and_{n}({av}, {bv})"),
            BinOp::BitOr => format!("grz_or_{n}({av}, {bv})"),
            BinOp::BitXor => format!("grz_xor_{n}({av}, {bv})"),
            BinOp::Shl | BinOp::Shr => {
                let count = match bty {
                    Ty::Int(c) if c.signed() => format!("grz_count_s((int64_t){bv})"),
                    _ => format!("(uint64_t){bv}"),
                };
                let f = if op == BinOp::Shl { "shl" } else { "shr" };
                let wrap = i32::from(mode == ArithMode::Wrap);
                format!("grz_{f}_{n}({av}, {count}, {wrap}, {loc})")
            }
            _ => format!("({av} {} {bv})", op.symbol()),
        }
    }
}

/// Whether a list of statements has a `break` that leaves a loop around it,
/// which a C `switch` would take for its own.
fn loop_break(stmts: &[TStmt]) -> bool {
    stmts.iter().any(|s| match s {
        TStmt::Break(_) => true,
        TStmt::Block(b, _) => loop_break(b),
        TStmt::If(_, t, e, _) => loop_break(t) || loop_break(e),
        TStmt::Switch { cases, .. } => cases.iter().any(|c| loop_break(&c.body)),
        _ => false,
    })
}

/// A text of the compiler as a Grizzly `str`, for `grz_panic`.
fn c_text(text: &str) -> String {
    format!(
        "(grz_sl_u8){{ (uint8_t *){}, {} }}",
        c_string(text.as_bytes()),
        text.len()
    )
}

/// Whether an `if` asks for more room when a slice is full, as in
/// `if (count >= items.len()) { try grow(); }`: few turns of a loop do, and
/// the C compiler is told so, to keep the others together.
fn makes_room(test: &TExpr, then: &[TStmt], els: &[TStmt]) -> bool {
    fn has_len(e: &TExpr) -> bool {
        match &e.kind {
            TExprKind::Len(_) => true,
            TExprKind::Binary(_, a, b, _) => has_len(a) || has_len(b),
            TExprKind::Widen(a) => has_len(a),
            _ => false,
        }
    }
    let compares = matches!(
        &test.kind,
        TExprKind::Binary(
            BinOp::Eq | BinOp::Ge | BinOp::Gt | BinOp::Le | BinOp::Lt,
            ..
        )
    );
    let only_tries = matches!(then, [TStmt::Expr(e, _)] if matches!(e.kind, TExprKind::Try(_)));
    compares && has_len(test) && only_tries && els.is_empty()
}

/// Whether a position is a field, whose range the C compiler cannot see.
fn of_field(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Field(b, _) => reads_only(b),
        TExprKind::Widen(b) => of_field(b),
        _ => false,
    }
}

/// Whether the C of an expression reads variables only, so that it can be
/// given to `GRZ_ASSUME`.
fn reads_only(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Local(_) | TExprKind::Int(_) => true,
        TExprKind::Field(b, _) | TExprKind::Widen(b) => reads_only(b),
        _ => false,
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

/// Whether an expression gives nothing that has to end: `{}`, `none` or a
/// value that is only lent.
fn owns_nothing(e: &TExpr) -> bool {
    matches!(
        e.kind,
        TExprKind::Zero | TExprKind::NoneValue | TExprKind::Borrow(_) | TExprKind::ToDyn(_)
    )
}

/// Whether computing an expression may leave the statement it is in, by the
/// error of a `try` or by the block of an `else`.
fn may_leave(e: &TExpr) -> bool {
    let mut found = false;
    each_part(e, &mut |x| {
        found |= matches!(
            x.kind,
            TExprKind::Unwrap(..) | TExprKind::TryElseBlock(..) | TExprKind::OrElseBlock(..)
        );
    });
    found
}

/// Whether an expression changes no memory when it is computed: no call,
/// no input or output, no early exit, no move, which leaves zeros behind.
fn calm(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Int(_)
        | TExprKind::Float(_)
        | TExprKind::Bool(_)
        | TExprKind::Local(_)
        | TExprKind::Str(_)
        | TExprKind::Global(_)
        | TExprKind::Zero
        | TExprKind::NoneValue
        | TExprKind::OkVoid => true,
        TExprKind::Field(x, _)
        | TExprKind::Len(x)
        | TExprKind::Borrow(x)
        | TExprKind::ToDyn(x)
        | TExprKind::Unary(_, x, _)
        | TExprKind::Widen(x)
        | TExprKind::Convert(_, x)
        | TExprKind::EnumNumber(x)
        | TExprKind::WrapSome(x)
        | TExprKind::WrapOk(x)
        | TExprKind::WrapErr(x) => calm(x),
        TExprKind::Index { base, idx, .. } => calm(base) && calm(idx),
        TExprKind::SliceOf { base, range, .. } => {
            calm(base) && range.as_ref().is_none_or(|(l, h)| calm(l) && calm(h))
        }
        TExprKind::Binary(_, a, b, _) | TExprKind::Within(a, b, _) => calm(a) && calm(b),
        TExprKind::InitStruct(_, fs) => fs.iter().all(|(_, x)| calm(x)),
        TExprKind::InitArray(xs) | TExprKind::EnumValue(_, _, xs) => xs.iter().all(calm),
        _ => false,
    }
}
