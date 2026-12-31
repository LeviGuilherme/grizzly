//! `grizzly build --lib` (Chapter 30): what a package gives to C and to the
//! languages that call it, the header of its exported functions and the
//! library, as an archive and as one that a program loads.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;

use crate::check::c_ident;
use crate::diag::{Diagnostic, Diags};
use crate::modules::{Program, STD};
use crate::sigs::{Sigs, StructInfo};
use crate::span::SourceMap;
use crate::types::{FloatTy, IntTy, StructId, Ty};

/// The modules of the library that need the scheduler, which belongs to a
/// `main`.
const OF_TASKS: [&str; 3] = ["std.task", "std.sync", "std.time"];

/// `E0305` for each module of a library that asks for tasks.
pub fn without_tasks(prog: &Program) -> Diags {
    let mut diags = Diags::default();
    let own = prog.modules.iter().filter(|m| m.package != STD);
    for i in own.flat_map(|m| &m.ast.imports).filter(|i| i.c.is_none()) {
        let path = i.path.join(".");
        if OF_TASKS.contains(&path.as_str()) {
            let what = format!("a library for C has no `{path}`");
            diags.push(
                Diagnostic::new("E0305", i.span, what)
                    .label("needs the scheduler, which belongs to a `main`")
                    .help("give the work to the program that calls the library"),
            );
        }
    }
    diags
}

/// The header of a library, with the functions that C calls and the types
/// they need.
pub fn header(sigs: &Sigs, prog: &Program, sources: &SourceMap, name: &str) -> String {
    let word = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
    let guard: String = name.chars().map(word).collect::<String>().to_uppercase();
    let mut w = Writer {
        sigs,
        prog,
        sources,
        names: HashMap::new(),
        done: BTreeSet::new(),
        asked: Vec::new(),
        types: String::new(),
        of_c: false,
    };
    let mut fns = String::new();
    for f in sigs.exported() {
        let info = &sigs.fns[f];
        let m = &prog.modules[info.module];
        let docs = crate::docs::items(&sources.file(m.file).text, &m.ast);
        let doc = docs.iter().find(|d| d.path == info.name);
        fns.push('\n');
        fns += &comment(doc.map_or("", |d| &d.text));
        let params: Vec<String> = info
            .params
            .iter()
            .map(|p| joined(&w.shown(&p.ty), &c_ident(&p.name)))
            .collect();
        let params = match params.is_empty() {
            true => "void".into(),
            false => params.join(", "),
        };
        let symbol = info.export.as_deref().unwrap_or_default();
        let _ = writeln!(
            fns,
            "{};",
            joined(&w.shown(&info.ret), &format!("{symbol}({params})"))
        );
    }
    w.fields();
    let mut out =
        format!("/* The functions of `{name}` for C, written by `grizzly build --lib`. */\n");
    let _ = write!(out, "#ifndef GRZ_{guard}_H\n#define GRZ_{guard}_H\n\n");
    out += "#include <stdbool.h>\n#include <stddef.h>\n#include <stdint.h>\n";
    if w.of_c {
        for h in headers(prog) {
            let _ = writeln!(out, "#include {h}");
        }
    }
    out += "\n#ifdef __cplusplus\nextern \"C\" {\n#endif\n";
    for s in &w.asked {
        let s = &w.names[s];
        let _ = write!(out, "\ntypedef struct {s} {s};");
    }
    if !w.asked.is_empty() {
        out.push('\n');
    }
    out += &w.types;
    out += &fns;
    let target = crate::target::current();
    if target.is_board() {
        out += OF_A_CHIP;
        if !crate::emit::is_small(target) {
            out += "void grz_board_write(const void *bytes, size_t len);\n";
        }
        out += "__attribute__((noreturn)) void grz_board_halt(void);\n";
    }
    out += "\n#ifdef __cplusplus\n}\n#endif\n#endif\n";
    out
}

const OF_A_CHIP: &str = "
/* What a trap does. The library stops the chip and writes nothing, unless the
 * program has functions with these names. */
";

/// The headers of C that the package imports, as it writes them.
fn headers(prog: &Program) -> Vec<String> {
    let mut out = Vec::new();
    for i in prog.modules.iter().flat_map(|m| &m.ast.imports) {
        let Some((h, _)) = &i.c else { continue };
        let h = format!("\"{h}\"");
        if !out.contains(&h) {
            out.push(h);
        }
    }
    out
}

fn comment(text: &str) -> String {
    let text = text.trim_end().replace("*/", "* /");
    match text.lines().count() {
        0 => String::new(),
        1 => format!("/** {text} */\n"),
        _ => {
            let line = |l: &str| format!(" * {l}").trim_end().to_string() + "\n";
            format!("/**\n{} */\n", text.lines().map(line).collect::<String>())
        }
    }
}

/// `int32_t` and `n` are `int32_t n`; `void *` and `p` are `void *p`.
fn joined(ty: &str, name: &str) -> String {
    let space = if ty.ends_with('*') { "" } else { " " };
    format!("{ty}{space}{name}")
}

struct Writer<'a> {
    sigs: &'a Sigs,
    prog: &'a Program,
    sources: &'a SourceMap,
    /// The name of each struct of the program in the header.
    names: HashMap<usize, String>,
    done: BTreeSet<usize>,
    /// The structs, in the order they were asked for.
    asked: Vec<usize>,
    types: String,
    /// A type that a header of C declares is used.
    of_c: bool,
}

impl Writer<'_> {
    /// A type as the header writes it.
    fn shown(&mut self, t: &Ty) -> String {
        let sigs = self.sigs;
        let t = match t {
            Ty::Opt(t) => t,
            t => t,
        };
        if let Some((to, write)) = sigs.pointer(t) {
            return self.pointer(to, write);
        }
        match t {
            Ty::Int(IntTy::Usize) => "size_t".into(),
            Ty::Int(i) => {
                let u = if i.signed() { "" } else { "u" };
                format!("{u}int{}_t", i.bits())
            }
            Ty::Float(FloatTy::F32) => "float".into(),
            Ty::Float(FloatTy::F64) => "double".into(),
            Ty::Bool => "bool".into(),
            Ty::Struct(s) => self.name(*s),
            _ => "void".into(),
        }
    }

    fn pointer(&mut self, to: &Ty, write: bool) -> String {
        let sigs = self.sigs;
        let of = match to {
            Ty::Array(t, _) => t,
            t => t,
        };
        // A pointer to what stands for a function is the type of C itself.
        if let Ty::Struct(s) = of {
            let c = sigs.structs[s.0].c.as_ref();
            if c.is_some_and(|c| c.call.is_some()) {
                return match self.spelled(*s) {
                    Some(own) => own,
                    None => "void *".into(),
                };
            }
        }
        let known = match of {
            Ty::Struct(_) => !sigs.is_void(of),
            _ => sigs.goes_to_c(of),
        };
        let name = match known {
            true => self.shown(of),
            false => "void".into(),
        };
        match (write, name.ends_with('*')) {
            (true, true) => format!("{name}*"),
            (true, false) => format!("{name} *"),
            (false, true) => format!("{name}const *"),
            (false, false) => format!("const {name} *"),
        }
    }

    /// The name in C of a type that a header declares.
    fn spelled(&mut self, s: StructId) -> Option<String> {
        let info = &self.sigs.structs[s.0];
        info.c.as_ref()?;
        self.of_c = true;
        let side = self.sigs.modules[info.module].side.as_ref()?;
        side.spelled.get(&info.name).cloned()
    }

    fn name(&mut self, s: StructId) -> String {
        if let Some(own) = self.spelled(s) {
            return own;
        }
        if let Some(n) = self.names.get(&s.0) {
            return n.clone();
        }
        let info = &self.sigs.structs[s.0];
        let word = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
        let mut name: String = info.name.chars().map(word).collect();
        if self.names.values().any(|n| *n == name) {
            name = format!("{}_{name}", self.sigs.modules[info.module].c_prefix);
        }
        self.names.insert(s.0, name.clone());
        self.asked.push(s.0);
        name
    }

    /// The fields of each struct that goes to C, the ones inside first. The
    /// others are only a name, behind a pointer.
    fn fields(&mut self) {
        let mut k = 0;
        while let Some(s) = self.asked.get(k).copied() {
            self.one(StructId(s));
            k += 1;
        }
    }

    fn one(&mut self, s: StructId) {
        let sigs = self.sigs;
        if !sigs.goes_to_c(&Ty::Struct(s)) || !self.done.insert(s.0) {
            return;
        }
        let info: &StructInfo = &sigs.structs[s.0];
        let mut body = String::new();
        let order: Vec<(usize, u64)> = match sigs.placed(info) {
            Some(places) => places,
            None => (0..info.fields.len()).map(|i| (i, 0)).collect(),
        };
        for (i, gap) in order {
            let f = &info.fields[i];
            if gap > 0 {
                let _ = writeln!(body, "    char gap_{i}[{gap}];");
            }
            let (of, many) = match &f.ty {
                Ty::Array(t, n) => (&**t, format!("[{n}]")),
                t => (t, String::new()),
            };
            let ty = self.shown(of);
            if let (Ty::Struct(inner), None) = (of, sigs.pointer(of)) {
                self.one(*inner);
            }
            let align = f.align.map_or(String::new(), |(n, _)| {
                format!(" __attribute__((aligned({n})))")
            });
            let _ = writeln!(body, "    {}{many}{align};", joined(&ty, &c_ident(&f.name)));
        }
        let mut form = Vec::new();
        if info.form.packed {
            form.push("packed".to_string());
        }
        form.extend(info.form.align.map(|n| format!("aligned({n})")));
        let form = match form.is_empty() {
            true => String::new(),
            false => format!("__attribute__(({})) ", form.join(", ")),
        };
        let name = self.name(s);
        let m = &self.prog.modules[info.module];
        let docs = crate::docs::items(&self.sources.file(m.file).text, &m.ast);
        let doc = docs.iter().find(|d| d.path == info.name);
        let doc = comment(doc.map_or("", |d| &d.text));
        let _ = write!(self.types, "\n{doc}struct {form}{name} {{\n{body}}};\n");
    }
}

/// An archive of objects, with the list of what each one gives, as `ar` and
/// `ranlib` write it. The Mac has another form for the long names and for the
/// list.
pub fn archive(members: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mac = members.iter().any(|m| m.1.starts_with(&MACH_O));
    let mut names = Vec::new();
    for (k, (_, bytes)) in members.iter().enumerate() {
        names.extend(symbols(bytes).into_iter().map(|n| (n, k)));
    }
    let text: usize = names.iter().map(|(n, _)| n.len() + 1).sum();
    let list = match mac {
        true => (8 + 8 * names.len() + text).next_multiple_of(8),
        false => 4 + 4 * names.len() + text,
    };
    // The names that do not fit in the head of a member.
    let mut long = String::new();
    let heads: Vec<String> = members
        .iter()
        .map(|(n, _)| match (mac, n.len() < 16) {
            (true, _) => format!("#1/{}", padded(n)),
            (false, true) => format!("{n}/"),
            (false, false) => {
                let at = long.len();
                long += &format!("{n}/\n");
                format!("/{at}")
            }
        })
        .collect();
    let even = |n: usize| n.next_multiple_of(2);
    let mut at = MAGIC.len() + HEAD + even(list) + if mac { SORTED.len() } else { 0 };
    if !long.is_empty() {
        at += HEAD + even(long.len());
    }
    let mut places = Vec::new();
    for (name, bytes) in members {
        places.push(at as u32);
        let name = if mac { padded(name) } else { 0 };
        at += HEAD + even(name + bytes.len());
    }
    let mut out = MAGIC.to_vec();
    let mut index = Vec::new();
    if mac {
        index.extend((8 * names.len() as u32).to_le_bytes());
        let mut n = 0u32;
        for (name, k) in &names {
            index.extend(n.to_le_bytes());
            index.extend(places[*k].to_le_bytes());
            n += name.len() as u32 + 1;
        }
        index.extend(((list - 8 - 8 * names.len()) as u32).to_le_bytes());
    } else {
        index.extend((names.len() as u32).to_be_bytes());
        for (_, k) in &names {
            index.extend(places[*k].to_be_bytes());
        }
    }
    for (name, _) in &names {
        index.extend(name.as_bytes());
        index.push(0);
    }
    index.resize(list, 0);
    if mac {
        let mut named = SORTED.to_vec();
        named.extend(index);
        member(&mut out, &format!("#1/{}", SORTED.len()), &named);
    } else {
        member(&mut out, "/", &index);
    }
    if !long.is_empty() {
        member(&mut out, "//", long.as_bytes());
    }
    for ((name, bytes), head) in members.iter().zip(&heads) {
        if mac {
            let mut named = name.clone().into_bytes();
            named.resize(padded(name), 0);
            named.extend(bytes);
            member(&mut out, head, &named);
        } else {
            member(&mut out, head, bytes);
        }
    }
    out
}

const MAGIC: &[u8] = b"!<arch>\n";
const HEAD: usize = 60;
/// The name of the list of the Mac, with zeros up to a place that is a
/// multiple of eight.
const SORTED: &[u8] = b"__.SYMDEF\0\0\0";
const MACH_O: [u8; 4] = [0xcf, 0xfa, 0xed, 0xfe];

/// The bytes of a name that is written before its member, so that what comes
/// after it begins in a multiple of eight.
fn padded(name: &str) -> usize {
    (name.len() + 1 + HEAD).next_multiple_of(8) - HEAD
}

fn member(out: &mut Vec<u8>, name: &str, bytes: &[u8]) {
    // The date, the owner and the mode are the same in every build.
    let head = format!(
        "{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
        0,
        0,
        0,
        644,
        bytes.len()
    );
    out.extend(head.as_bytes());
    out.extend(bytes);
    if bytes.len() % 2 == 1 {
        out.push(b'\n');
    }
}

/// The names that an object gives to the others: ELF of 32 and 64 bits, COFF
/// and Mach-O, the ones of the systems and of the chips.
fn symbols(bytes: &[u8]) -> Vec<String> {
    let at = Bytes(bytes);
    let found = match bytes {
        [0x7f, b'E', b'L', b'F', 1, ..] => at.elf(false),
        [0x7f, b'E', b'L', b'F', ..] => at.elf(true),
        b if b.starts_with(&MACH_O) => at.mach_o(),
        _ => at.coff(),
    };
    found.unwrap_or_default()
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn number(&self, at: usize, size: usize) -> Option<usize> {
        let all = self.0.get(at..at.checked_add(size)?)?;
        Some(all.iter().rev().fold(0, |n, b| n << 8 | usize::from(*b)))
    }

    fn name(&self, at: usize) -> Option<String> {
        let rest = self.0.get(at..)?;
        let end = rest.iter().position(|b| *b == 0)?;
        Some(String::from_utf8_lossy(&rest[..end]).into_owned())
    }

    fn elf(&self, wide: bool) -> Option<Vec<String>> {
        // Where the sections are, the size of the head of one, and of a word.
        let (sections, each, word) = match wide {
            true => (self.number(40, 8)?, 58, 8),
            false => (self.number(32, 4)?, 46, 4),
        };
        let (each, count) = (self.number(each, 2)?, self.number(each + 2, 2)?);
        let place = |k: usize| {
            let at = sections + k * each + 8 + 2 * word;
            Some((self.number(at, word)?, self.number(at + word, word)?))
        };
        let mut out = Vec::new();
        for k in 0..count {
            let head = sections + k * each;
            if self.number(head + 4, 4)? != 2 {
                continue;
            }
            let (from, size) = place(k)?;
            let (texts, _) = place(self.number(head + 8 + 4 * word, 4)?)?;
            let (one, info, section) = if wide { (24, 4, 6) } else { (16, 12, 14) };
            for s in (from..from + size).step_by(one) {
                let global = self.number(s + info, 1)? >> 4 != 0;
                if global && self.number(s + section, 2)? != 0 {
                    out.push(self.name(texts + self.number(s, 4)?)?);
                }
            }
        }
        Some(out)
    }

    fn coff(&self) -> Option<Vec<String>> {
        let (from, count) = (self.number(8, 4)?, self.number(12, 4)?);
        let texts = from + 18 * count;
        let mut out = Vec::new();
        let mut k = 0;
        while k < count {
            let s = from + 18 * k;
            let (section, class) = (self.number(s + 12, 2)?, self.number(s + 16, 1)?);
            if class == 2 && section != 0 {
                out.push(match self.number(s, 4)? {
                    0 => self.name(texts + self.number(s + 4, 4)?)?,
                    _ => {
                        let short = self.0.get(s..s + 8)?;
                        let end = short.iter().position(|b| *b == 0).unwrap_or(8);
                        String::from_utf8_lossy(&short[..end]).into_owned()
                    }
                });
            }
            k += 1 + self.number(s + 17, 1)?;
        }
        Some(out)
    }

    fn mach_o(&self) -> Option<Vec<String>> {
        let mut at = 32;
        for _ in 0..self.number(16, 4)? {
            if self.number(at, 4)? != 2 {
                at += self.number(at + 4, 4)?;
                continue;
            }
            let (from, count) = (self.number(at + 8, 4)?, self.number(at + 12, 4)?);
            let texts = self.number(at + 16, 4)?;
            let mut out = Vec::new();
            for s in (0..count).map(|k| from + 16 * k) {
                let kind = self.number(s + 4, 1)?;
                // Of the others, not of the debugger, and with a place.
                if kind & 0xe0 == 0 && kind & 1 == 1 && kind & 0x0e != 0 {
                    out.push(self.name(texts + self.number(s, 4)?)?);
                }
            }
            return Some(out);
        }
        Some(Vec::new())
    }
}
