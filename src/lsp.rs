//! `grizzly lsp` (Chapter 2, research.md R5 of
//! `specs/020-diagnostics-and-tools`): a language server over standard input
//! and output. It checks the package of an open file with the compiler
//! itself, with the texts open in the editor in place of the files, once
//! 150 ms pass without a change, and answers from what that check found.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use crate::complete::{self, fn_sig, kind, Item};
use crate::diag::Diags;
use crate::json::Json;
use crate::lexer::Tok;
use crate::library;
use crate::modules::{Program, Target};
use crate::names::{Def, CURSOR};
use crate::sigs::{Env, ItemRef, Sigs};
use crate::span::{FileId, SourceMap, Span};
use crate::types::Ty;

/// How long the texts must stay the same before a check.
const QUIET: Duration = Duration::from_millis(150);

// ---------------------------------------------------------------------
// What a check leaves for the requests.

/// One place a name is written.
#[derive(Debug, Clone)]
struct Name {
    file: usize,
    lo: usize,
    hi: usize,
    /// The declaration's file and place, when it is in a file of the disk.
    decl: Option<(usize, usize, usize)>,
    hover: String,
    /// Every place with the same one is renamed together: the declaration,
    /// or the one of the interface for a function it requires. `None` when
    /// it is not in a file of the disk.
    key: Option<(usize, usize, usize)>,
    /// The key in `members` of what goes after the `.` of this name.
    members: Option<String>,
}

/// What the last check of a package found.
#[derive(Debug, Default, Clone)]
pub struct Index {
    /// The full path of each file of the check, by its number, then of the
    /// declarations of what the compiler gives itself; `None` for a file
    /// that is not on the disk.
    paths: Vec<Option<PathBuf>>,
    /// Whether each file is of the standard library ([`library`]).
    library: Vec<bool>,
    texts: Vec<String>,
    names: Vec<Name>,
    /// What goes after a `.`, by the module that writes it and the type:
    /// `v<module>:<type>` for a value, `t<module>:<name>` for the name of a
    /// type and `m<module>:<alias>` for a module it imports.
    members: HashMap<String, Vec<Item>>,
    /// What each file names without a module, and its module's number.
    items: HashMap<usize, (usize, Vec<Item>)>,
    /// What goes at the cursor, when the text had one and a check reached it.
    cursor: Option<Vec<Item>>,
    /// The `case` of each variant left, when the cursor is at one.
    cases: Option<Item>,
}

thread_local! {
    static KEPT: RefCell<Option<Index>> = const { RefCell::new(None) };
}

/// What the check that just ran left.
pub fn take_kept() -> Option<Index> {
    KEPT.with(|k| k.borrow_mut().take())
}

impl Index {
    /// The number of a file in this check.
    fn file_of(&self, path: &Path) -> Option<usize> {
        self.paths.iter().position(|p| p.as_deref() == Some(path))
    }

    /// What goes at the token `i`, at the offset `at`, by the names alone:
    /// for a place no check reaches. After a `.`, the word before it is the
    /// module, the type or, of the variables with that name, the nearest.
    fn around(
        &self,
        path: &Path,
        toks: &[crate::lexer::Token],
        i: usize,
        at: usize,
    ) -> Option<Vec<Item>> {
        let file = self.file_of(path)?;
        let (module, here) = self.items.get(&file)?;
        // Inside of a struct its pools need no name before theirs.
        let owner = complete::struct_around(toks, i);
        if i == 0 || toks[i - 1].tok != Tok::Dot {
            // The allocator of a pool may be a field of the struct.
            let own = if complete::is_allocator(toks, i) {
                "f"
            } else {
                "p"
            };
            let own = owner.map(|o| format!("{own}{module}:{o}"));
            let mut list = own
                .and_then(|k| self.members.get(&k))
                .cloned()
                .unwrap_or_default();
            list.extend(here.iter().cloned());
            list.extend(complete::language());
            return Some(list);
        }
        // The name of a type with what it is in before it, as
        // `Document.Nodes` and `sched.Tasks`.
        let mut path = String::new();
        let mut p = i;
        while p > 0 && toks[p - 1].tok == Tok::Dot {
            let Tok::Ident(n) = &toks.get(p.checked_sub(2)?)?.tok else {
                return None;
            };
            path = match path.is_empty() {
                true => n.clone(),
                false => format!("{n}.{path}"),
            };
            p -= 2;
        }
        let of_owner = owner.and_then(|o| self.members.get(&format!("t{module}:{o}.{path}")));
        let base = match path.contains('.') || of_owner.is_some() {
            true => {
                let found = of_owner.or_else(|| self.members.get(&format!("t{module}:{path}")));
                return found.cloned();
            }
            false => &path,
        };
        let text = &self.texts[file];
        let named = || {
            let names = self.names.iter().filter(|n| n.file == file);
            names.filter(|n| text.get(n.lo..n.hi) == Some(base.as_str()))
        };
        // A module, where the nearest use of the name is one: a variable
        // elsewhere in the file may have it too.
        if let Some(of_module) = self.members.get(&format!("m{module}:{base}")) {
            let near = named().min_by_key(|n| n.lo.abs_diff(at));
            if near.is_none_or(|n| n.members.is_none()) {
                return Some(of_module.clone());
            }
        }
        let value = named()
            .filter_map(|n| Some((n.lo.abs_diff(at), n.members.as_ref()?)))
            .min_by_key(|(far, _)| *far)
            .and_then(|(_, key)| self.members.get(key));
        value
            .or_else(|| self.members.get(&format!("t{module}:{base}")))
            .cloned()
    }
}

fn full_path(display: &str) -> Option<PathBuf> {
    let p = Path::new(display);
    if !p.is_file() {
        return None;
    }
    Some(crate::span::full_path(p))
}

/// What a name refers to, for the editor.
struct Told {
    /// Where it is declared; `None` for what the compiler gives itself.
    decl: Option<Span>,
    /// Then, the text of [`library::declared`] that says what it is, its
    /// name there, and whether it is what a value or a type has.
    given: Option<(&'static str, String, bool)>,
    text: String,
    /// The type of a value, for what goes after its `.`.
    value: Option<Ty>,
    /// The documentation, when it is not the comment before `decl`.
    doc: Option<String>,
}

fn tell(sigs: &Sigs, prog: &Program, sources: &SourceMap, def: &Def) -> Option<Told> {
    let told = |decl: Span, text: String| Told {
        decl: Some(decl),
        text,
        value: None,
        doc: None,
        given: None,
    };
    let text_of = |s: Span| {
        let t = &sources.file(s.file).text;
        t.get(s.lo as usize..s.hi as usize).unwrap_or("")
    };
    let given = |file: &'static str, name: &str, text: String| Told {
        decl: None,
        given: Some((file, name.into(), false)),
        text,
        value: None,
        doc: None,
    };
    // What the completion lists says what the language gives.
    let listed = |list: Vec<Item>, name: &str, file: &'static str, member: bool| {
        let i = list.into_iter().find(|i| i.label == name)?;
        Some(Told {
            decl: None,
            given: Some((file, name.into(), member)),
            text: i.detail,
            value: None,
            doc: None,
        })
    };
    Some(match def {
        Def::Local { decl, ty } => Told {
            value: Some(ty.clone()),
            ..told(*decl, format!("{} {}", sigs.type_name(ty), text_of(*decl)))
        },
        Def::Fn(f) => {
            let info = &sigs.fns[*f];
            let sig = fn_sig(sigs, info);
            match info.iface {
                Some(i) => match iface_fn(sigs, prog, i, &info.name) {
                    Some(decl) => told(decl, sig),
                    None => given("language", &info.name, sig),
                },
                // The functions of a pool are declared by the pool.
                None if sigs.of_pool(*f) => match &info.owner {
                    Some(Ty::Struct(s)) => told(sigs.structs[s.0].span, sig),
                    _ => return None,
                },
                None => told(info.span, sig),
            }
        }
        Def::Field(s, i) => {
            let fi = &sigs.structs[s.0].fields[*i];
            let text = match fi.ty {
                Ty::Struct(p) if sigs.structs[p.0].inner => {
                    format!("pool {} : {}", fi.name, sigs.pool_type(p))
                }
                _ => format!("{} {}", sigs.type_name(&fi.ty), fi.name),
            };
            Told {
                value: Some(fi.ty.clone()),
                ..told(fi.span, text)
            }
        }
        Def::Struct(s) => {
            let info = &sigs.structs[s.0];
            let text = if info.pool {
                format!("pool {} : {}", info.name, sigs.pool_type(*s))
            } else {
                format!("struct {}", info.name)
            };
            if *s == crate::sigs::WRITER {
                given("io", "Writer", text)
            } else {
                told(info.span, text)
            }
        }
        Def::Enum(e) => {
            let info = &sigs.enums[e.0];
            let text = format!("enum {}", info.name);
            if *e == crate::sigs::FS_ERROR {
                given("fs", "Error", text)
            } else {
                told(info.span, text)
            }
        }
        Def::Variant(e, i) => {
            let v = &sigs.enums[e.0].variants[*i];
            let list = complete::of_type(sigs, sigs.enums[e.0].module, &Ty::Enum(*e));
            let shown = list.into_iter().find(|x| x.label == v.name)?;
            if *e == crate::sigs::FS_ERROR {
                given("fs", &v.name, shown.detail)
            } else if sigs.pool_error(*e) {
                // The error of a pool, declared by the pool.
                told(sigs.enums[e.0].span, shown.detail)
            } else {
                told(v.span, shown.detail)
            }
        }
        Def::Const(c) => {
            let info = &sigs.consts[*c];
            let ty = sigs.type_name(&info.ty);
            let word = if info.global { "" } else { "const " };
            Told {
                value: Some(info.ty.clone()),
                ..told(info.span, format!("{word}{ty} {}", info.name))
            }
        }
        Def::Range(r) => {
            let r = &sigs.ranges[r.0];
            let (base, lo, end) = (r.base.name(), r.lo, r.max + 1);
            told(r.span, format!("type {} = {base} in {lo}..{end}", r.name))
        }
        Def::Alias(m, name) => {
            let a = sigs.modules[*m].aliases.get(name)?;
            told(a.name_span, format!("type {name} = {}", text_of(a.ty.span)))
        }
        Def::Template(t) => {
            let info = &sigs.templates[*t];
            let own = sigs.fns.all();
            let on_its_own = own
                .filter(|(i, f)| f.span == info.span && sigs.abstract_inst(*i))
                .map(|(_, f)| f)
                .next();
            let params: Vec<String> = info
                .params
                .iter()
                .map(|p| match &p.val_ty {
                    Some(t) => format!("{} {}", sigs.type_name(t), p.name),
                    None => p.name.clone(),
                })
                .collect();
            let name = crate::modules::plain_name(&info.name);
            let text = match on_its_own {
                Some(f) => fn_sig(sigs, f),
                None => format!("struct {name}<{}>", params.join(", ")),
            };
            told(info.span, text)
        }
        Def::Generic(decl) => {
            let p = sigs
                .templates
                .iter()
                .flat_map(|t| &t.params)
                .find(|p| p.span == *decl)?;
            let bounds: Vec<&str> = p
                .bounds
                .iter()
                .map(|b| sigs.ifaces[*b].name.as_str())
                .collect();
            let text = match &p.val_ty {
                Some(t) => format!("{} {}", sigs.type_name(t), p.name),
                None if bounds.is_empty() => p.name.clone(),
                None => format!("{}: {}", p.name, bounds.join(" + ")),
            };
            told(*decl, text)
        }
        Def::Iface(i) => {
            let info = &sigs.ifaces[*i];
            let text = format!("interface {}", sigs.iface_name(*i));
            if info.core.is_some() {
                given("language", &info.name, text)
            } else {
                told(info.span, text)
            }
        }
        Def::IfaceFn(i, k) => {
            let f = &sigs.table_fns(*i)[*k];
            let decl = iface_fn(sigs, prog, *i, &f.name).unwrap_or_default();
            told(decl, complete::iface_fn_sig(sigs, f))
        }
        Def::Module(m, alias) => {
            let imp = prog.modules[*m]
                .ast
                .imports
                .iter()
                .find(|i| i.name() == alias)?;
            let target = *sigs.modules[*m].imports.get(alias)?;
            let file = match target {
                Target::Module(t) => Some(sigs.modules[t].file),
                _ => None,
            };
            // The options are declared in the project file.
            let first = match target {
                Target::Options => sigs.options_of(*m).1.first(),
                _ => None,
            };
            let doc = file.map(|f| crate::docs::module_doc(&sources.file(f).text));
            Told {
                decl: imp.alias.as_ref().map(|(_, at)| *at).or(file
                    .or(first.map(|o| o.span.file))
                    .map(|f| Span::new(f, 0, 0))),
                given: given_module(target).map(|f| (f, String::new(), false)),
                text: format!("module {}", imp.path.join(".")),
                value: None,
                doc: doc.filter(|d| !d.is_empty()),
            }
        }
        Def::Option(package, k) => {
            let o = sigs.options.get(*package)?.get(*k)?;
            told(o.span, format!("option {} = {}", o.name, o.value))
        }
        Def::InModule(m, alias, name) => {
            let target = *sigs.modules[*m].imports.get(alias)?;
            let list = complete::of_module(sigs, *m, target);
            listed(list, name, given_module(target)?, false)?
        }
        Def::Member(ty, value, name) => {
            let m = sigs.module_of(ty).unwrap_or(0);
            let list = if *value {
                complete::of_value(sigs, m, ty, &Env::default())
            } else {
                complete::of_type(sigs, m, ty)
            };
            let file = match ty {
                Ty::Struct(s) if *s == crate::sigs::WRITER => "io",
                Ty::File => "fs",
                _ => "language",
            };
            listed(list, name, file, true)?
        }
        Def::Part(decl, ty, variant) => {
            let word = if *variant { "variant" } else { "field" };
            let text = format!("{} : {word} of {}", text_of(*decl), sigs.type_name(ty));
            told(*decl, text)
        }
        Def::PartMember(variant, name) => {
            let mut list = complete::of_part(*variant);
            list.extend(complete::with_parts());
            list.extend(complete::of_list());
            list.extend(complete::of_pointer());
            listed(list, name, "language", true)?
        }
        Def::Trap(kind) => Told {
            decl: None,
            given: Some(("language", "trap".into(), false)),
            text: format!("trap {kind}"),
            value: None,
            doc: None,
        },
        Def::Language(name) => {
            let mut list = complete::language();
            list.extend(complete::attributes());
            listed(list, name, "language", false)?
        }
    })
}

/// The declarations of a module the compiler gives itself.
fn given_module(target: Target) -> Option<&'static str> {
    match target {
        Target::StdIo => Some("io"),
        Target::StdFs => Some("fs"),
        Target::Module(_) | Target::Options => None,
    }
}

/// Where an interface of the program declares its function `name`.
fn iface_fn(sigs: &Sigs, prog: &Program, iface: usize, name: &str) -> Option<Span> {
    let info = &sigs.ifaces[iface];
    let items = &prog.modules[info.module?].ast.items;
    items.iter().find_map(|i| match i {
        crate::ast::Item::Interface(d) if d.name_span == info.span => {
            d.fns.iter().find(|f| f.name == name).map(|f| f.name_span)
        }
        _ => None,
    })
}

/// A function a type has because an interface requires it keeps the name the
/// interface gives: where each one is declared, and where the interface
/// declares it (the default place for an interface of the language).
fn shared_decls(sigs: &Sigs, prog: &Program) -> HashMap<Span, Span> {
    let mut out: HashMap<Span, Span> = HashMap::new();
    let mut share = |iface: usize, fns: &HashMap<String, usize>| {
        for f in sigs.iface_fns(iface) {
            let Some(id) = fns.get(&f.name) else {
                continue;
            };
            let decl = iface_fn(sigs, prog, iface, &f.name).unwrap_or_default();
            // A function two interfaces require ties the two.
            match out.insert(sigs.fns[*id].span, decl) {
                Some(before) if before != decl => {
                    let (from, to) = if before == Span::default() {
                        (decl, before)
                    } else {
                        (before, decl)
                    };
                    for d in out.values_mut().filter(|d| **d == from) {
                        *d = to;
                    }
                    out.insert(from, to);
                }
                _ => {}
            }
        }
    };
    for s in sigs.structs.iter() {
        for i in &s.ifaces {
            share(i.iface, &s.fns);
        }
    }
    for x in &sigs.extends {
        share(x.iface, &x.fns);
    }
    out
}

/// Whether a name is one that every pool has: `Tasks.Id`, `Tasks.Error` and
/// the functions, as `Tasks.add`.
fn of_pool(sigs: &Sigs, def: &Def) -> bool {
    match def {
        Def::Struct(s) => sigs.structs[s.0].name.contains('.'),
        Def::Enum(e) | Def::Variant(e, _) => sigs.pool_error(*e),
        Def::Fn(f) => sigs.of_pool(*f),
        _ => false,
    }
}

/// Keeps what goes after the `.` of a type, by the name the module `m` gives
/// it, and after the ones of its pools and of their errors.
fn keep_type(members: &mut HashMap<String, Vec<Item>>, sigs: &Sigs, m: usize, name: &str, ty: &Ty) {
    members.insert(format!("t{m}:{name}"), complete::of_type(sigs, m, ty));
    let Ty::Struct(s) = ty else { return };
    let info = &sigs.structs[s.0];
    let mut error_of = |pool: &str, shown: &str| {
        let error = sigs.lookup(info.module, &format!("{pool}.Error"));
        if let Some(ItemRef::Enum(e)) = error {
            let list = complete::of_type(sigs, m, &Ty::Enum(e));
            members.insert(format!("t{m}:{shown}.Error"), list);
        }
    };
    if info.pool {
        error_of(&info.name, name);
    }
    let pools: Vec<_> = info
        .fields
        .iter()
        .filter(|f| matches!(f.ty, Ty::Struct(p) if sigs.structs[p.0].inner))
        .collect();
    for f in &pools {
        let shown = format!("{name}.{}", f.name);
        error_of(&format!("{}.{}", info.name, f.name), &shown);
    }
    for f in &pools {
        let list = complete::of_type(sigs, m, &f.ty);
        members.insert(format!("t{m}:{name}.{}", f.name), list);
    }
    let (own, rest) = complete::pools_and_fields(sigs, m, ty);
    members.insert(format!("p{m}:{name}"), own);
    members.insert(format!("f{m}:{name}"), rest);
}

/// The headers of C where a name was declared, with their numbers in the
/// index.
#[derive(Default)]
struct Headers {
    read: HashMap<PathBuf, Option<usize>>,
}

impl Headers {
    /// Where the header, or one that it includes, has the name written at a
    /// place of the module made of it.
    fn find(
        &mut self,
        ix: &mut Index,
        sigs: &Sigs,
        module: usize,
        (file, lo, hi): (usize, usize, usize),
        sources: &SourceMap,
    ) -> Option<(usize, usize, usize)> {
        let f = sources.file(FileId(file as u32));
        let name = f.text.get(lo..hi).filter(|n| !n.is_empty());
        let package = sigs.modules[module].package;
        let same = sigs.modules.iter().filter(|m| m.package == package);
        let brought = same.filter_map(|m| m.side.as_ref()).flat_map(|s| &s.files);
        let all: Vec<PathBuf> = full_path(&f.display)
            .into_iter()
            .chain(brought.cloned())
            .collect();
        let mut first = None;
        for path in all {
            let n = *self.read.entry(path.clone()).or_insert_with(|| {
                let text = std::fs::read_to_string(&path).ok()?;
                ix.paths.push(Some(path));
                ix.library.push(false);
                ix.texts.push(text);
                Some(ix.texts.len() - 1)
            });
            let Some(n) = n else { continue };
            let Some(name) = name else {
                return Some((n, 0, 0));
            };
            // `box_owned`, the resource of a `box *` that a file describes.
            let owned = name.strip_suffix("_owned");
            for c in crate::cheader::c_names(name).chain(owned) {
                if let Some(at) = crate::cheader::place_of(&ix.texts[n], c) {
                    return Some((n, at, at + c.len()));
                }
            }
            first.get_or_insert((n, 0, 0));
        }
        first
    }
}

/// Called by the checks when names are recorded: keeps what the requests
/// need from the signatures and the names.
pub fn keep(
    sigs: &Sigs,
    prog: &Program,
    sources: &SourceMap,
    notes: &crate::changes::Notes,
    records: Vec<(Span, Def)>,
) {
    let cursor = crate::cursor::take();
    let mut ix = Index {
        cases: cursor.as_ref().and_then(|c| complete::cases(sigs, c)),
        cursor: cursor.and_then(|c| complete::at(sigs, &c)),
        ..Index::default()
    };
    let module_in: HashMap<FileId, usize> = sigs
        .modules
        .iter()
        .enumerate()
        .map(|(i, m)| (m.file, i))
        .collect();
    for n in 0..sources.len() {
        let id = FileId(n as u32);
        let f = sources.file(id);
        let std = module_in.get(&id).and_then(|m| {
            let key = &sigs.modules[*m].key;
            let chip = crate::modules::is_chip(key).then_some(key.as_str());
            key.strip_prefix("std.").or(chip)
        });
        ix.library.push(std.is_some());
        // The text of a header is not the one of its module: `Headers` finds
        // a name in it.
        let of_c = module_in
            .get(&id)
            .is_some_and(|m| sigs.modules[*m].side.is_some());
        ix.paths.push(match std {
            Some(n) => Some(library::path(n)),
            None if of_c => None,
            None => full_path(&f.display),
        });
        ix.texts.push(f.text.clone());
    }
    let given: HashMap<&str, usize> = library::declared()
        .iter()
        .map(|(name, text)| {
            ix.library.push(true);
            ix.paths.push(Some(library::path(name)));
            ix.texts.push((*text).into());
            (*name, ix.paths.len() - 1)
        })
        .collect();
    let doc_of = |s: Span| -> Option<String> {
        if s == Span::default() {
            return None;
        }
        crate::docs::comment_before(&sources.file(s.file).text, s.lo as usize)
    };
    let shared = shared_decls(sigs, prog);
    let mut headers = Headers::default();
    for (span, def) in records {
        let Some(told) = tell(sigs, prog, sources, &def) else {
            continue;
        };
        let mut decl = told
            .decl
            .filter(|d| *d != Span::default() || matches!(def, Def::Module(..)))
            .map(|d| (d.file.0 as usize, d.lo as usize, d.hi as usize));
        let mut doc = told.doc.or_else(|| told.decl.and_then(doc_of));
        if let (None, Some((file, name, member))) = (decl, &told.given) {
            let f = given[file];
            if name.is_empty() {
                decl = Some((f, 0, 0));
                doc = Some(crate::docs::module_doc(&ix.texts[f]));
            } else if let Some((lo, hi)) = library::find(&ix.texts[f], name, *member) {
                decl = Some((f, lo, hi));
                doc = crate::docs::comment_before(&ix.texts[f], lo);
            }
        }
        if let Some((f, lo, hi)) = decl.filter(|(f, ..)| *f < sources.len()) {
            let module = module_in.get(&FileId(f as u32));
            if let Some(m) = module.filter(|m| sigs.modules[**m].side.is_some()) {
                decl = headers.find(&mut ix, sigs, *m, (f, lo, hi), sources);
            }
        }
        let mut hover = format!("```grizzly\n{}", told.text);
        if let (Def::Fn(_) | Def::Template(_), Some(d)) = (&def, told.decl) {
            for line in notes.get(&d).into_iter().flat_map(|n| n.lines()) {
                hover.push_str(&format!("\n  {line}"));
            }
        }
        hover.push_str("\n```");
        if let Some(d) = doc {
            hover.push_str("\n\n");
            hover.push_str(&d);
        }
        // What the package declares is renamed, unless an interface of the
        // library requires the name.
        let shared = told.decl.map(|d| *shared.get(&d).unwrap_or(&d));
        let key = shared
            .filter(|d| *d != Span::default())
            .map(|d| (d.file.0 as usize, d.lo as usize, d.hi as usize))
            // The names that every pool has have the place of the pool.
            .filter(|_| !of_pool(sigs, &def))
            .filter(|(f, ..)| !ix.library[*f] && ix.paths[*f].is_some());
        let members = told.value.and_then(|ty| {
            let m = *module_in.get(&span.file)?;
            let key = format!("v{m}:{}", sigs.type_name(&ty));
            ix.members
                .entry(key.clone())
                .or_insert_with(|| complete::of_value(sigs, m, &ty, &Env::default()));
            Some(key)
        });
        ix.names.push(Name {
            file: span.file.0 as usize,
            lo: span.lo as usize,
            hi: span.hi as usize,
            decl,
            hover,
            key,
            members,
        });
    }
    for (i, m) in sigs.modules.iter().enumerate() {
        if ix.library[m.file.0 as usize] {
            continue;
        }
        let here = complete::of_file(sigs, i);
        for name in here.iter().map(|x| &x.label) {
            let ty = match sigs.lookup(i, name) {
                Some(ItemRef::Struct(s)) => Ty::Struct(s),
                Some(ItemRef::Enum(e)) => Ty::Enum(e),
                Some(ItemRef::Range(r)) => Ty::Ranged(r),
                _ => continue,
            };
            keep_type(&mut ix.members, sigs, i, name, &ty);
        }
        for t in crate::types::ALL_INTS {
            let ty = Ty::Int(t);
            ix.members.insert(
                format!("t{i}:{}", t.name()),
                complete::of_type(sigs, i, &ty),
            );
        }
        let pointer = |m: usize, name: &str| match sigs.lookup(m, name) {
            Some(ItemRef::Template(t)) => sigs.pointer_template(t).is_some(),
            _ => false,
        };
        for name in here.iter().map(|x| &x.label).filter(|n| pointer(i, n)) {
            let list = complete::of_pointer();
            ix.members.insert(format!("t{i}:{name}"), list);
        }
        for (alias, target) in &m.imports {
            ix.members.insert(
                format!("m{i}:{alias}"),
                complete::of_module(sigs, i, *target),
            );
            let Target::Module(t) = target else {
                continue;
            };
            if pointer(*t, "Ptr") {
                let list = complete::of_pointer();
                ix.members.insert(format!("t{i}:{alias}.Ptr"), list);
            }
            for (name, item) in &sigs.modules[*t].items {
                let ty = match item {
                    ItemRef::Struct(s) => Ty::Struct(*s),
                    ItemRef::Enum(e) => Ty::Enum(*e),
                    _ => continue,
                };
                if sigs.item_is_pub(*item) && !name.contains('.') {
                    keep_type(&mut ix.members, sigs, i, &format!("{alias}.{name}"), &ty);
                }
            }
        }
        ix.items.insert(m.file.0 as usize, (i, here));
    }
    KEPT.with(|k| *k.borrow_mut() = Some(ix));
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at.min(text.len())].rfind('\n').map_or(0, |i| i + 1)
}

// ---------------------------------------------------------------------
// Positions: the protocol counts UTF-16 units from the start of a line.

/// The byte offset of a line and a UTF-16 column.
fn offset(text: &str, line: usize, col: usize) -> usize {
    let mut start = 0;
    for _ in 0..line {
        match text[start..].find('\n') {
            Some(i) => start += i + 1,
            None => return text.len(),
        }
    }
    let mut units = 0;
    for (i, c) in text[start..].char_indices() {
        if units >= col || c == '\n' {
            return start + i;
        }
        units += c.len_utf16();
    }
    text.len()
}

/// The line and UTF-16 column of a byte offset.
fn position(text: &str, at: usize) -> Json {
    // An error can end inside a letter, as the place of a missing `;` does
    // before an accent.
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let before = &text[..at];
    let line = before.matches('\n').count();
    let start = line_start(text, at);
    let col: usize = before[start..].chars().map(char::len_utf16).sum();
    Json::obj([("line", Json::int(line)), ("character", Json::int(col))])
}

fn range(text: &str, lo: usize, hi: usize) -> Json {
    Json::obj([("start", position(text, lo)), ("end", position(text, hi))])
}

/// The one piece that changed between two texts, by its place in each.
struct Moved {
    lo: usize,
    then: usize,
    now: usize,
}

impl Moved {
    fn new(then: &str, now: &str) -> Moved {
        let (a, b) = (then.as_bytes(), now.as_bytes());
        let lo = a.iter().zip(b).take_while(|(x, y)| x == y).count();
        let most = a.len().min(b.len()) - lo;
        let same = a.iter().rev().zip(b.iter().rev());
        let tail = same.take(most).take_while(|(x, y)| x == y).count();
        Moved {
            lo,
            then: a.len() - tail,
            now: b.len() - tail,
        }
    }

    /// Where a place of the text now was before; `None` inside the change.
    fn before(&self, at: usize) -> Option<usize> {
        Self::shift(at, self.lo, self.now, self.then)
    }

    /// Where a place of the text before is now; `None` inside the change.
    fn after(&self, at: usize) -> Option<usize> {
        Self::shift(at, self.lo, self.then, self.now)
    }

    fn shift(at: usize, lo: usize, from: usize, to: usize) -> Option<usize> {
        if at <= lo {
            Some(at)
        } else {
            (at >= from).then(|| at - from + to)
        }
    }
}

// ---------------------------------------------------------------------
// Paths and URIs.

fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let mut bytes = Vec::new();
    let b = rest.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&rest[i + 1..i + 3], 16) {
                bytes.push(v);
                i += 3;
                continue;
            }
        }
        bytes.push(b[i]);
        i += 1;
    }
    let mut s = String::from_utf8(bytes).ok()?;
    // `file:///C:/x` on Windows.
    if s.len() > 2 && s.as_bytes()[2] == b':' && s.starts_with('/') {
        s.remove(0);
    }
    Some(PathBuf::from(s))
}

fn path_to_uri(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.strip_prefix("//?/").unwrap_or(&s).to_string();
    let mut out = String::from("file://");
    if !s.starts_with('/') {
        out.push('/');
    }
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || "/-_.~:".contains(c) {
            out.push(c);
        } else {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------
// The server.

/// One file open in the editor.
struct Open {
    uri: String,
    text: String,
}

/// A fix the editor can apply, from the last check.
struct Fix {
    uri: String,
    title: String,
    range: Json,
    edits: Vec<(Json, String)>,
}

struct Server {
    open: HashMap<PathBuf, Open>,
    /// The last check of each package, by the folder or file checked.
    index: HashMap<PathBuf, Index>,
    fixes: Vec<Fix>,
    /// The files that have diagnostics in the editor.
    published: BTreeSet<String>,
    dirty: bool,
    /// Whether the editor writes snippets.
    snippets: bool,
    out: Box<dyn Write>,
}

/// What a file belongs to: the folder of its package or the file itself,
/// and the entry and graph to check.
fn target_of(path: &Path) -> Option<(PathBuf, PathBuf, crate::deps::Graph)> {
    if library::is_ours(path) {
        return None;
    }
    let mut dir = path.parent()?.to_path_buf();
    loop {
        if dir.join("grizzly.toml").is_file() {
            let mut sources = SourceMap::default();
            let mut diags = Diags::default();
            let graph = crate::deps::resolve(
                &dir,
                &crate::deps::Options::default(),
                &mut sources,
                &mut diags,
            )
            .ok()?;
            let (entry, _) = graph.entry();
            return Some((dir, entry, graph));
        }
        if !dir.pop() {
            break;
        }
    }
    let folder = path.parent()?.to_path_buf();
    let main = folder.join("main.grz");
    let entry = if main.is_file() || crate::span::full_path(&main) == crate::span::full_path(path) {
        main
    } else if let Some((main, graph)) = program_of(path) {
        return Some((main.clone(), main, graph));
    } else {
        path.to_path_buf()
    };
    Some((entry.clone(), entry, crate::deps::Graph::plain(&folder)))
}

/// The program without a package that has a file as a module of a folder of
/// its own, `util.text` in `util/text.grz`: the nearest `main.grz` of the
/// folders above that imports it.
fn program_of(path: &Path) -> Option<(PathBuf, crate::deps::Graph)> {
    for folder in path.parent()?.ancestors().skip(1) {
        let main = folder.join("main.grz");
        if !main.is_file() {
            continue;
        }
        let graph = crate::deps::Graph::plain(folder);
        let mut sources = SourceMap::default();
        crate::modules::set_also(Vec::new());
        let program =
            crate::modules::load_package(&main, &graph, &mut sources, &mut Diags::default());
        let of = |file: FileId| full_path(&sources.file(file).display);
        if program.is_ok_and(|p| {
            p.modules
                .iter()
                .any(|m| of(m.file).as_deref() == Some(path))
        }) {
            return Some((main, graph));
        }
    }
    None
}

impl Server {
    fn send(&mut self, v: &Json) {
        let body = v.text();
        let _ = write!(self.out, "Content-Length: {}\r\n\r\n{body}", body.len());
        let _ = self.out.flush();
    }

    fn reply(&mut self, id: &Json, result: Json) {
        let msg = Json::obj([
            ("jsonrpc", Json::str("2.0")),
            ("id", id.clone()),
            ("result", result),
        ]);
        self.send(&msg);
    }

    fn error(&mut self, id: &Json, code: i32, message: &str) {
        let msg = Json::obj([
            ("jsonrpc", Json::str("2.0")),
            ("id", id.clone()),
            (
                "error",
                Json::obj([
                    ("code", Json::num(f64::from(code))),
                    ("message", Json::str(message)),
                ]),
            ),
        ]);
        self.send(&msg);
    }

    fn notify(&mut self, method: &str, params: Json) {
        let msg = Json::obj([
            ("jsonrpc", Json::str("2.0")),
            ("method", Json::str(method)),
            ("params", params),
        ]);
        self.send(&msg);
    }

    /// Checks every package with an open file, and publishes what it found.
    fn check(&mut self) {
        self.dirty = false;
        crate::span::set_open_files(self.texts());
        type Target = (PathBuf, PathBuf, crate::deps::Graph);
        let mut targets: Vec<(Target, Vec<PathBuf>)> = Vec::new();
        let mut open: Vec<PathBuf> = self.open.keys().cloned().collect();
        open.sort();
        for p in open {
            if let Some(t) = target_of(&p) {
                match targets.iter_mut().find(|(o, _)| o.0 == t.0) {
                    Some((_, files)) => files.push(p),
                    None => targets.push((t, vec![p])),
                }
            }
        }
        let mut by_uri: HashMap<String, Vec<Json>> = HashMap::new();
        self.fixes.clear();
        for ((key, entry, graph), files) in targets {
            crate::modules::set_also(files);
            let (sources, diags) = crate::driver::check_for_server(&entry, &graph);
            // The names come from the last check whose files parse.
            let parsed = !diags.list.iter().any(|d| d.code.starts_with("E00"));
            if let Some(ix) = take_kept() {
                if parsed || !self.index.contains_key(&key) {
                    self.index.insert(key, ix);
                }
            }
            for d in diags.sorted() {
                let f = sources.file(d.span.file);
                let Some(path) = full_path(&f.display) else {
                    continue;
                };
                let uri = self
                    .open
                    .get(&path)
                    .map_or_else(|| path_to_uri(&path), |o| o.uri.clone());
                let text = &f.text;
                let r = range(text, d.span.lo as usize, d.span.hi as usize);
                let mut message = d.message.clone();
                for n in &d.notes {
                    message.push_str(&format!("\nnote: {n}"));
                }
                for h in &d.helps {
                    message.push_str(&format!("\nhelp: {h}"));
                }
                let severity = if d.is_warning() { 2 } else { 1 };
                by_uri.entry(uri.clone()).or_default().push(Json::obj([
                    ("range", r.clone()),
                    ("severity", Json::int(severity)),
                    ("code", Json::str(d.code)),
                    ("source", Json::str("grizzly")),
                    ("message", Json::str(message)),
                ]));
                if !d.edits.is_empty() {
                    let edits = d
                        .edits
                        .iter()
                        .map(|e| {
                            let t = &sources.file(e.span.file).text;
                            (
                                range(t, e.span.lo as usize, e.span.hi as usize),
                                e.text.clone(),
                            )
                        })
                        .collect();
                    self.fixes.push(Fix {
                        uri: uri.clone(),
                        title: d
                            .helps
                            .first()
                            .cloned()
                            .unwrap_or_else(|| d.message.clone()),
                        range: r,
                        edits,
                    });
                }
            }
        }
        let open: Vec<String> = self.open.values().map(|o| o.uri.clone()).collect();
        for uri in open {
            by_uri.entry(uri).or_default();
        }
        let stale: Vec<String> = self
            .published
            .iter()
            .filter(|u| !by_uri.contains_key(*u))
            .cloned()
            .collect();
        for uri in stale {
            self.notify(
                "textDocument/publishDiagnostics",
                Json::obj([
                    ("uri", Json::str(uri.clone())),
                    ("diagnostics", Json::Arr(vec![])),
                ]),
            );
            self.published.remove(&uri);
        }
        for (uri, list) in by_uri {
            if list.is_empty() {
                self.published.remove(&uri);
            } else {
                self.published.insert(uri.clone());
            }
            self.notify(
                "textDocument/publishDiagnostics",
                Json::obj([("uri", Json::str(uri)), ("diagnostics", Json::Arr(list))]),
            );
        }
    }

    /// The index of the package of a file, the file's number in it, and the
    /// byte offset there of a position in the editor.
    fn locate(&mut self, params: &Json) -> Option<(Index, usize, usize)> {
        if self.dirty {
            self.check();
        }
        let doc = params.get("textDocument")?;
        let path = crate::span::full_path(&uri_to_path(doc.get("uri")?.as_str()?)?);
        let pos = params.get("position")?;
        let line = pos.get("line")?.as_usize()?;
        let col = pos.get("character")?.as_usize()?;
        let (key, _, _) = target_of(&path)?;
        let ix = self.index.get(&key)?.clone();
        let file = ix.file_of(&path)?;
        let (now, moved) = self.moved(&ix, file);
        let at = moved.before(offset(now, line, col))?;
        Some((ix, file, at))
    }

    /// The text of a file in the editor, and how it changed since the check
    /// of the index: a file that does not parse keeps the names of the last
    /// time it did (BUG-032).
    fn moved<'a>(&'a self, ix: &'a Index, file: usize) -> (&'a str, Moved) {
        let then = ix.texts[file].as_str();
        let open = ix.paths[file].as_ref().and_then(|p| self.open.get(p));
        let now = open.map_or(then, |o| o.text.as_str());
        (now, Moved::new(then, now))
    }

    fn name_at(ix: &Index, file: usize, at: usize) -> Option<&Name> {
        ix.names
            .iter()
            .filter(|n| n.file == file && n.lo <= at && at <= n.hi)
            .min_by_key(|n| n.hi - n.lo)
    }

    /// The range in the editor of a place of the index.
    fn shown(&self, ix: &Index, file: usize, lo: usize, hi: usize) -> Option<Json> {
        let (now, moved) = self.moved(ix, file);
        Some(range(now, moved.after(lo)?, moved.after(hi)?))
    }

    fn definition(&mut self, params: &Json) -> Json {
        let place = self.locate(params).and_then(|(ix, file, at)| {
            let (f, lo, hi) = Self::name_at(&ix, file, at)?.decl?;
            if ix.library[f] {
                library::write(ix.paths[f].as_ref()?).ok()?;
            }
            Some(Json::obj([
                ("uri", Json::str(path_to_uri(ix.paths.get(f)?.as_ref()?))),
                ("range", self.shown(&ix, f, lo, hi)?),
            ]))
        });
        place.unwrap_or(Json::Null)
    }

    fn hover(&mut self, params: &Json) -> Json {
        let told = self.locate(params).and_then(|(ix, file, at)| {
            let n = Self::name_at(&ix, file, at)?;
            Some(Json::obj([
                (
                    "contents",
                    Json::obj([
                        ("kind", Json::str("markdown")),
                        ("value", Json::str(n.hover.clone())),
                    ]),
                ),
                ("range", self.shown(&ix, file, n.lo, n.hi)?),
            ]))
        });
        told.unwrap_or(Json::Null)
    }

    /// Renames a name everywhere, or says why it cannot. The program with
    /// the new name is checked before the editor gets it, so a rename never
    /// leaves a program that was right with an error (BUG-034).
    fn rename(&mut self, params: &Json) -> Result<Json, String> {
        let new = params
            .get("newName")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        let ident = new
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && new.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !ident {
            return Err(format!("`{new}` is not a name"));
        }
        let Some((ix, file, at)) = self.locate(params) else {
            return Ok(Json::Null);
        };
        let Some(name) = Self::name_at(&ix, file, at) else {
            return Ok(Json::Null);
        };
        let Some((df, dlo, dhi)) = name.key else {
            return Err("this name is declared outside the package".into());
        };
        // A dependency has its own tests and other programs that use it, and
        // may be a copy in the cache.
        let uri = params.get("textDocument").and_then(|d| d.get("uri"));
        let here = uri
            .and_then(|u| target_of(&crate::span::full_path(&uri_to_path(u.as_str()?)?)))
            .map(|(root, _, graph)| (root, graph));
        let options = here.iter().flat_map(|(_, graph)| &graph.root().options);
        if ix.paths[df]
            .as_ref()
            .is_some_and(|p| p.ends_with(crate::project::PROJECT_FILE))
            && options.clone().any(|o| o.name == new)
        {
            return Err(format!("the package has an option named `{new}`"));
        }
        let own = here
            .as_ref()
            .zip(ix.paths[df].as_ref())
            .is_none_or(|((_, graph), p)| {
                let root = graph.root();
                p.starts_with(&root.src)
                    || p.starts_with(root.root.join("tests"))
                    || *p == crate::span::full_path(&root.root.join(crate::project::PROJECT_FILE))
            });
        if !own {
            return Err("this name is declared in a dependency: rename it in its package".into());
        }
        let word = |f: usize, lo: usize, hi: usize| ix.texts[f].get(lo..hi).unwrap_or("");
        let old = word(df, dlo, dhi);
        if old.is_empty() {
            return Err("a module is renamed with its file".into());
        }
        if word(file, name.lo, name.hi) != old {
            return Err(format!(
                "`{}` stands for `{old}` here: rename `{old}` itself",
                word(file, name.lo, name.hi)
            ));
        }
        let mut places: Vec<(usize, usize, usize)> = ix
            .names
            .iter()
            .filter(|n| n.key == name.key && word(n.file, n.lo, n.hi) == old)
            .map(|n| (n.file, n.lo, n.hi))
            .chain([(df, dlo, dhi)])
            .collect();
        places.sort_unstable();
        places.dedup();
        let mut by_file: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
        for (f, lo, hi) in places {
            by_file.entry(f).or_default().push((lo, hi));
        }
        let mut files = self.texts();
        let mut changes: Vec<(String, Json)> = Vec::new();
        for (f, places) in &by_file {
            let Some(path) = ix.paths.get(*f).and_then(Option::as_ref) else {
                continue;
            };
            if self.moved(&ix, *f).0 != ix.texts[*f] {
                return Err("a file with the name has a syntax error: fix it, then rename".into());
            }
            let text = &ix.texts[*f];
            let edits = places
                .iter()
                .map(|(lo, hi)| {
                    Json::obj([
                        ("range", range(text, *lo, *hi)),
                        ("newText", Json::str(new.clone())),
                    ])
                })
                .collect();
            let uri = self
                .open
                .get(path)
                .map_or_else(|| path_to_uri(path), |o| o.uri.clone());
            changes.push((uri, Json::Arr(edits)));
            let mut changed = text.clone();
            for (lo, hi) in places.iter().rev() {
                changed.replace_range(*lo..*hi, &new);
            }
            files.insert(path.clone(), changed);
        }
        if let Some(why) = self.breaks(params, files) {
            return Err(format!("`{new}` cannot be the name here: {why}"));
        }
        Ok(Json::obj([("changes", Json::Obj(changes))]))
    }

    /// The first error the package has with these texts, when it has more
    /// errors than now.
    fn breaks(&self, params: &Json, files: HashMap<PathBuf, String>) -> Option<String> {
        let uri = params.get("textDocument")?.get("uri")?.as_str()?;
        let path = crate::span::full_path(&uri_to_path(uri)?);
        let errors = |files: HashMap<PathBuf, String>| -> Option<Vec<String>> {
            crate::span::set_open_files(files);
            crate::modules::set_also(vec![path.clone()]);
            // The project file may be one of them.
            let (_, entry, graph) = target_of(&path)?;
            let (_, diags) = crate::driver::check_for_server(&entry, &graph);
            let _ = take_kept();
            let list = diags.sorted().into_iter().filter(|d| !d.is_warning());
            Some(list.map(|d| d.message.clone()).collect())
        };
        let then = errors(files)?;
        if then.is_empty() {
            return None;
        }
        let now = errors(self.texts())?;
        let more = then.len() > now.len();
        more.then(|| {
            let new = then.iter().find(|m| !now.contains(m));
            new.or(then.first()).cloned().unwrap_or_default()
        })
    }

    fn completion(&mut self, params: &Json) -> Json {
        let list = self.complete(params).unwrap_or_default();
        Json::Arr(
            list.into_iter()
                .map(|i| {
                    // What the program names comes before the words of the
                    // language, and its variables before the rest.
                    let order = match i.kind {
                        kind::VARIABLE => "0",
                        // Before the `case` alone.
                        kind::SNIPPET if i.label == complete::EVERY_CASE => "1",
                        kind::KEYWORD | kind::SNIPPET => "2",
                        _ => "1",
                    };
                    let mut fields = vec![
                        ("sortText", Json::str(format!("{order}{}", i.label))),
                        ("label", Json::str(i.label)),
                        ("kind", Json::int(i.kind as usize)),
                        ("detail", Json::str(i.detail)),
                    ];
                    if let Some(s) = i.snippet {
                        fields.push(("filterText", Json::str(s.word)));
                        fields.push(("insertText", Json::str(s.text)));
                        fields.push(("insertTextFormat", Json::int(2)));
                    }
                    Json::Obj(
                        fields
                            .into_iter()
                            .map(|(k, v)| (k.to_string(), v))
                            .collect(),
                    )
                })
                .collect(),
        )
    }

    /// What goes at a position (BUG-031). The word there is replaced by
    /// [`CURSOR`] and the package is checked with it: the parser forgives a
    /// statement that is not finished, and the checks say what they know
    /// where they reach the cursor. In a place no check reaches, such as the
    /// type of a field, the names of the last checks answer.
    fn complete(&mut self, params: &Json) -> Option<Vec<Item>> {
        let uri = params.get("textDocument")?.get("uri")?.as_str()?;
        let path = crate::span::full_path(&uri_to_path(uri)?);
        let pos = params.get("position")?;
        let line = pos.get("line")?.as_usize()?;
        let col = pos.get("character")?.as_usize()?;
        let text = match self.open.get(&path) {
            Some(o) => o.text.clone(),
            None => std::fs::read_to_string(&path).ok()?,
        };
        let at = offset(&text, line, col);
        let in_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let lo = at - (text[..at].len() - text[..at].trim_end_matches(in_word).len());
        let hi = text.len() - text[at..].trim_start_matches(in_word).len();
        if text[lo..].starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let rest = text[hi..].lines().next().unwrap_or("").to_string();
        let mut text = format!("{}{CURSOR}{}", &text[..lo], &text[hi..]);
        let mut toks = crate::lexer::lex(FileId(0), &text, &mut Diags::default());
        let word = toks
            .iter()
            .position(|t| matches!(&t.tok, Tok::Ident(n) if n == CURSOR));
        if let Some(i) = word {
            let closers = complete::closers(&toks, i, &text);
            if !closers.is_empty() {
                text.insert_str(lo + CURSOR.len(), &closers);
                toks = crate::lexer::lex(FileId(0), &text, &mut Diags::default());
            }
        }
        let (folder, entry, graph) = target_of(&path)?;
        match word {
            Some(i) => {
                if complete::is_new_name(&toks, i, &text) {
                    return None;
                }
                if let Some(list) = complete::attribute(&toks, i) {
                    return Some(list);
                }
                if let Some(before) = complete::import_path(&toks, i) {
                    let root = graph.root();
                    let in_tests =
                        root.project.is_some() && path.parent() == Some(&root.root.join("tests"));
                    return Some(complete::of_import(&before, &graph, in_tests));
                }
                // `1.` is a number being written.
                if i >= 2
                    && toks[i - 1].tok == Tok::Dot
                    && matches!(toks[i - 2].tok, Tok::Int(_) | Tok::Float(_))
                {
                    return None;
                }
            }
            // Inside a text, only the braces of a format take a name.
            None => {
                let in_text = |t: &crate::lexer::Token| {
                    matches!(t.tok, Tok::Str(_))
                        && (t.span.lo as usize..t.span.hi as usize).contains(&lo)
                };
                if !toks.iter().any(in_text) {
                    return None;
                }
            }
        }
        let check = |text: String| {
            let mut files = self.texts();
            files.insert(path.clone(), text);
            crate::span::set_open_files(files);
            crate::modules::set_also(vec![path.clone()]);
            crate::driver::check_at_cursor(&entry, &graph)
        };
        let case = word.filter(|_| self.snippets);
        let case = case.and_then(|i| complete::as_case(&toks, i, &text, &rest));
        let cases = case.and_then(|text| check(text).cases);
        let mut now = check(text);
        // The checks see the allocator of a pool only where it is used.
        let allocator = word.is_some_and(|i| complete::is_allocator(&toks, i));
        let structures = |list: &mut Vec<Item>| {
            if let Some(i) = word.filter(|_| self.snippets) {
                complete::structures(
                    list,
                    &toks,
                    i,
                    &rest,
                    crate::span::full_path(&entry) == path,
                );
                list.extend(cases.clone());
            }
        };
        if let Some(mut list) = now.cursor.take().filter(|_| !allocator) {
            structures(&mut list);
            return Some(list);
        }
        let i = word?;
        let last = self.index.get(&folder);
        let mut list = now.around(&path, &toks, i, lo).unwrap_or_default();
        if i == 0 || toks[i - 1].tok != Tok::Dot {
            list.extend(complete::declared_params(&toks, i));
        }
        // The mark may have broken the item it is in, or the ones after it.
        for old in last
            .and_then(|ix| ix.around(&path, &toks, i, lo))
            .unwrap_or_default()
        {
            if !list.iter().any(|n| n.label == old.label) {
                list.push(old);
            }
        }
        structures(&mut list);
        Some(list)
    }

    /// The texts open in the editor, which stand for their files.
    fn texts(&self) -> HashMap<PathBuf, String> {
        self.open
            .iter()
            .map(|(p, o)| (p.clone(), o.text.clone()))
            .collect()
    }

    fn code_action(&mut self, params: &Json) -> Json {
        if self.dirty {
            self.check();
        }
        let uri = params
            .get("textDocument")
            .and_then(|d| d.get("uri"))
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        let line_of = |r: &Json, end: &str| {
            r.get(end)
                .and_then(|p| p.get("line"))
                .and_then(Json::as_usize)
                .unwrap_or(0)
        };
        let want = params.get("range").cloned().unwrap_or(Json::Null);
        let (lo, hi) = (line_of(&want, "start"), line_of(&want, "end"));
        let mut out = Vec::new();
        for f in &self.fixes {
            let (flo, fhi) = (line_of(&f.range, "start"), line_of(&f.range, "end"));
            if f.uri != uri || fhi < lo || flo > hi {
                continue;
            }
            let edits = f
                .edits
                .iter()
                .map(|(r, t)| Json::obj([("range", r.clone()), ("newText", Json::str(t.clone()))]))
                .collect();
            out.push(Json::obj([
                ("title", Json::str(f.title.clone())),
                ("kind", Json::str("quickfix")),
                (
                    "edit",
                    Json::obj([(
                        "changes",
                        Json::Obj(vec![(f.uri.clone(), Json::Arr(edits))]),
                    )]),
                ),
            ]));
        }
        Json::Arr(out)
    }

    fn formatting(&mut self, params: &Json) -> Json {
        let Some(path) = params
            .get("textDocument")
            .and_then(|d| d.get("uri"))
            .and_then(Json::as_str)
            .and_then(uri_to_path)
            .map(|p| crate::span::full_path(&p))
        else {
            return Json::Null;
        };
        let Some(open) = self.open.get(&path) else {
            return Json::Null;
        };
        match crate::fmt::format(FileId(0), &open.text) {
            Ok(new) if new != open.text => Json::Arr(vec![Json::obj([
                ("range", range(&open.text, 0, open.text.len())),
                ("newText", Json::str(new)),
            ])]),
            _ => Json::Arr(vec![]),
        }
    }

    /// After Enter: puts the new line, and the bracket that closes it when
    /// the editor moved it to the next one, where `grizzly fmt` has them.
    fn on_enter(&self, params: &Json) -> Option<Json> {
        let uri = params.get("textDocument")?.get("uri")?.as_str()?;
        let text = &self
            .open
            .get(&crate::span::full_path(&uri_to_path(uri)?))?
            .text;
        let line = params.get("position")?.get("line")?.as_usize()?;
        if params.get("ch")?.as_str() != Some("\n") || line == 0 {
            return None;
        }
        let start = offset(text, line, 0);
        let style = crate::fmt::line_at(text, start)?;
        let mut edits = Vec::new();
        let mut put = |start: usize, rest: &str, want: usize| {
            let spaces = rest.len() - rest.trim_start_matches([' ', '\t']).len();
            if rest[..spaces] != " ".repeat(want) {
                edits.push(Json::obj([
                    ("range", range(text, start, start + spaces)),
                    ("newText", Json::str(" ".repeat(want))),
                ]));
            }
        };
        let closes = |l: &str| l.trim_start().starts_with(['}', ')', ']']);
        let mut lines = text[start..].split('\n');
        let new = lines.next()?;
        // In `f(a,|)` the rest of the arguments goes before the `)`.
        let here = style.opened && closes(new);
        put(start, new, if here { style.closing } else { style.inside });
        if let Some(next) = lines.next() {
            if style.opened && new.trim().is_empty() && closes(next) {
                put(start + new.len() + 1, next, style.closing);
            }
        }
        Some(Json::Arr(edits))
    }

    /// Handles one message; `false` when the server ends.
    fn handle(&mut self, msg: &Json) -> bool {
        let method = msg.get("method").and_then(Json::as_str).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Json::Null);
        let id = msg.get("id").cloned();
        match method {
            "initialize" => {
                let to = [
                    "capabilities",
                    "textDocument",
                    "completion",
                    "completionItem",
                ];
                let item = to.iter().try_fold(&params, |at, key| at.get(key));
                let snippets = item.and_then(|c| c.get("snippetSupport"));
                self.snippets = snippets.and_then(Json::as_bool) == Some(true);
                let caps = Json::obj([
                    (
                        "textDocumentSync",
                        Json::obj([("openClose", Json::Bool(true)), ("change", Json::int(1))]),
                    ),
                    (
                        "completionProvider",
                        Json::obj([("triggerCharacters", Json::Arr(vec![Json::str(".")]))]),
                    ),
                    ("definitionProvider", Json::Bool(true)),
                    ("hoverProvider", Json::Bool(true)),
                    ("renameProvider", Json::Bool(true)),
                    ("codeActionProvider", Json::Bool(true)),
                    ("documentFormattingProvider", Json::Bool(true)),
                    (
                        "documentOnTypeFormattingProvider",
                        Json::obj([("firstTriggerCharacter", Json::str("\n"))]),
                    ),
                ]);
                let result = Json::obj([
                    ("capabilities", caps),
                    (
                        "serverInfo",
                        Json::obj([
                            ("name", Json::str("grizzly")),
                            ("version", Json::str(env!("CARGO_PKG_VERSION"))),
                        ]),
                    ),
                ]);
                if let Some(id) = id {
                    self.reply(&id, result);
                }
            }
            "shutdown" => {
                if let Some(id) = id {
                    self.reply(&id, Json::Null);
                }
            }
            "exit" => return false,
            "textDocument/didOpen" => {
                if let Some(doc) = params.get("textDocument") {
                    let uri = doc
                        .get("uri")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string();
                    let text = doc
                        .get("text")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string();
                    if let Some(p) = uri_to_path(&uri) {
                        self.open
                            .insert(crate::span::full_path(&p), Open { uri, text });
                        self.dirty = true;
                    }
                }
            }
            "textDocument/didChange" => {
                let uri = params
                    .get("textDocument")
                    .and_then(|d| d.get("uri"))
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string();
                let text = params
                    .get("contentChanges")
                    .and_then(Json::as_array)
                    .and_then(|c| c.last())
                    .and_then(|c| c.get("text"))
                    .and_then(Json::as_str)
                    .map(str::to_string);
                if let (Some(p), Some(text)) = (uri_to_path(&uri), text) {
                    self.open
                        .insert(crate::span::full_path(&p), Open { uri, text });
                    self.dirty = true;
                }
            }
            "textDocument/didClose" => {
                if let Some(p) = params
                    .get("textDocument")
                    .and_then(|d| d.get("uri"))
                    .and_then(Json::as_str)
                    .and_then(uri_to_path)
                {
                    self.open.remove(&crate::span::full_path(&p));
                    self.dirty = true;
                }
            }
            _ => {
                let Some(id) = id else { return true };
                let result = match method {
                    "textDocument/definition" => Ok(self.definition(&params)),
                    "textDocument/hover" => Ok(self.hover(&params)),
                    "textDocument/completion" => Ok(self.completion(&params)),
                    "textDocument/rename" => self.rename(&params),
                    "textDocument/codeAction" => Ok(self.code_action(&params)),
                    "textDocument/formatting" => Ok(self.formatting(&params)),
                    "textDocument/onTypeFormatting" => {
                        Ok(self.on_enter(&params).unwrap_or(Json::Arr(vec![])))
                    }
                    _ => {
                        self.error(&id, -32601, &format!("`{method}` is not handled"));
                        return true;
                    }
                };
                match result {
                    Ok(r) => self.reply(&id, r),
                    Err(why) => self.error(&id, -32602, &why),
                }
            }
        }
        true
    }
}

/// Reads one message: its headers, then `Content-Length` bytes.
fn read_message(input: &mut impl BufRead) -> Option<Json> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some(v) = line.strip_prefix("Content-Length:") {
            length = v.trim().parse::<usize>().ok();
        }
    }
    let mut body = vec![0; length?];
    input.read_exact(&mut body).ok()?;
    Json::parse(&String::from_utf8_lossy(&body)).ok()
}

/// `grizzly lsp`: serves until `exit`, or until the editor closes the input.
pub fn run() -> i32 {
    // The files of `tests/` are of the package too: they have its names.
    crate::modules::INTEGRATION_TESTS.store(true, std::sync::atomic::Ordering::Relaxed);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut input = stdin.lock();
        while let Some(msg) = read_message(&mut input) {
            if tx.send(msg).is_err() {
                break;
            }
        }
    });
    let mut server = Server {
        open: HashMap::new(),
        index: HashMap::new(),
        fixes: Vec::new(),
        published: BTreeSet::new(),
        dirty: false,
        snippets: false,
        out: Box::new(std::io::stdout()),
    };
    loop {
        let msg = if server.dirty {
            match rx.recv_timeout(QUIET) {
                Ok(m) => m,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let check = std::panic::AssertUnwindSafe(|| server.check());
                    let _ = std::panic::catch_unwind(check);
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return 0,
            }
        } else {
            match rx.recv() {
                Ok(m) => m,
                Err(_) => return 0,
            }
        };
        // A defect in a check loses one answer, not the server.
        let handled =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| server.handle(&msg)));
        match handled {
            Ok(true) => {}
            Ok(false) => return 0,
            Err(_) => {
                if let Some(id) = msg.get("id") {
                    server.error(
                        id,
                        -32603,
                        "the compiler stopped; see the output of the server",
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_utf16_units() {
        let text = "ab\n\u{1F600}x\n";
        // The emoji is two units and four bytes.
        assert_eq!(offset(text, 1, 2), 7);
        assert_eq!(position(text, 7).text(), "{\"line\":1,\"character\":2}");
        assert_eq!(offset(text, 5, 0), text.len());
    }

    #[test]
    fn uris_and_paths() {
        assert_eq!(
            uri_to_path("file:///home/a%20b/main.grz"),
            Some(PathBuf::from("/home/a b/main.grz"))
        );
        assert_eq!(
            uri_to_path("file:///C:/x/main.grz"),
            Some(PathBuf::from("C:/x/main.grz"))
        );
        assert_eq!(
            path_to_uri(Path::new("/home/a b/m.grz")),
            "file:///home/a%20b/m.grz"
        );
    }

    #[test]
    fn frames() {
        let body = "{\"jsonrpc\":\"2.0\",\"method\":\"exit\"}";
        let raw = format!("Content-Length: {}\r\n\r\n{body}", body.len());
        let mut input = std::io::BufReader::new(raw.as_bytes());
        let msg = read_message(&mut input).unwrap();
        assert_eq!(msg.get("method").and_then(Json::as_str), Some("exit"));
        assert!(read_message(&mut input).is_none());
    }
}
