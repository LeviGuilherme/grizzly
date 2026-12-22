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

use crate::diag::Diags;
use crate::json::Json;
use crate::modules::Target;
use crate::names::Def;
use crate::sigs::{FnInfo, ItemRef, Sigs};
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
    /// What the name refers to; every place with the same one is renamed
    /// together.
    key: String,
    /// The members of the value's type or of the type named, for `.`.
    members: Option<String>,
}

#[derive(Debug, Clone)]
struct Item {
    label: String,
    kind: u32,
    detail: String,
}

/// What the last check of a package found.
#[derive(Debug, Default, Clone)]
pub struct Index {
    /// The full path of each file of the check, by its number; `None` for
    /// the files of the standard library.
    paths: Vec<Option<PathBuf>>,
    texts: Vec<String>,
    names: Vec<Name>,
    /// The members of each struct (`s<id>`) and enum (`e<id>`), and the
    /// public items of each module (`m<id>`).
    members: HashMap<String, Vec<Item>>,
    /// The items each file can name without a module, and where each of
    /// its functions starts.
    items: HashMap<usize, Vec<Item>>,
    fn_starts: HashMap<usize, Vec<usize>>,
    /// Variables: their file, where they are declared, name and type.
    locals: Vec<(usize, usize, String, String)>,
    /// The key of each module, by its number.
    module_keys: Vec<String>,
}

thread_local! {
    static KEPT: RefCell<Option<Index>> = const { RefCell::new(None) };
}

fn full_path(display: &str) -> Option<PathBuf> {
    let p = Path::new(display);
    if !p.is_file() {
        return None;
    }
    std::fs::canonicalize(p)
        .or_else(|_| std::path::absolute(p))
        .ok()
}

/// Called by the checks when names are recorded: keeps what the requests
/// need from the signatures and the names.
pub fn keep(sigs: &Sigs, sources: &SourceMap, records: Vec<(Span, Def)>) {
    let mut ix = Index {
        module_keys: sigs.modules.iter().map(|m| m.key.clone()).collect(),
        ..Index::default()
    };
    for n in 0..sources.len() {
        let id = FileId(n as u32);
        let f = sources.file(id);
        let is_std = sigs
            .modules
            .iter()
            .any(|m| m.file == id && crate::modules::is_std(&m.key));
        ix.paths
            .push(if is_std { None } else { full_path(&f.display) });
        ix.texts.push(f.text.clone());
    }
    let text_of = |s: Span| -> String {
        let t = &sources.file(s.file).text;
        t.get(s.lo as usize..s.hi as usize)
            .unwrap_or("")
            .to_string()
    };
    let doc_of = |s: Span| -> Option<String> {
        if s == Span::default() {
            return None;
        }
        crate::docs::comment_before(&sources.file(s.file).text, s.lo as usize)
    };
    for (span, def) in records {
        let (decl, hover, members) = match &def {
            Def::Local { decl, ty } => {
                let name = text_of(*decl);
                ix.locals.push((
                    decl.file.0 as usize,
                    decl.lo as usize,
                    name.clone(),
                    sigs.type_name(ty),
                ));
                (
                    *decl,
                    format!("{} {name}", sigs.type_name(ty)),
                    members_of(ty),
                )
            }
            Def::Fn(f) => {
                let info = &sigs.fns[*f];
                (info.span, fn_sig(sigs, info), None)
            }
            Def::Field(s, i) => {
                let fi = &sigs.structs[s.0].fields[*i];
                (
                    fi.span,
                    format!("{} {}", sigs.type_name(&fi.ty), fi.name),
                    members_of(&fi.ty),
                )
            }
            Def::Struct(s) => {
                let info = &sigs.structs[s.0];
                (
                    info.span,
                    format!("struct {}", info.name),
                    Some(format!("s{}", s.0)),
                )
            }
            Def::Enum(e) => {
                let info = &sigs.enums[e.0];
                (
                    info.span,
                    format!("enum {}", info.name),
                    Some(format!("e{}", e.0)),
                )
            }
            Def::Variant(e, i) => {
                let info = &sigs.enums[e.0];
                (
                    info.variants[*i].span,
                    format!("{}.{}", info.name, info.variants[*i].name),
                    None,
                )
            }
            Def::Const(c) => {
                let info = &sigs.consts[*c];
                (
                    info.span,
                    format!("const {} {}", sigs.type_name(&info.ty), info.name),
                    None,
                )
            }
        };
        let mut hover = format!("```grizzly\n{hover}\n```");
        if let Some(d) = doc_of(decl) {
            hover.push_str("\n\n");
            hover.push_str(&d);
        }
        let real = decl != Span::default()
            && ix
                .paths
                .get(decl.file.0 as usize)
                .is_some_and(Option::is_some);
        ix.names.push(Name {
            file: span.file.0 as usize,
            lo: span.lo as usize,
            hi: span.hi as usize,
            decl: real.then_some((decl.file.0 as usize, decl.lo as usize, decl.hi as usize)),
            hover,
            key: format!("{}:{}:{}", decl.file.0, decl.lo, decl.hi),
            members,
        });
    }
    // Members of types and modules, and what each file names directly.
    for (i, s) in sigs.structs.iter().enumerate() {
        let mut list: Vec<Item> = s
            .fields
            .iter()
            .map(|f| Item {
                label: f.name.clone(),
                kind: 5,
                detail: sigs.type_name(&f.ty),
            })
            .collect();
        list.extend(fn_items(sigs, s.fns.values()));
        ix.members.insert(format!("s{i}"), list);
    }
    for (i, e) in sigs.enums.iter().enumerate() {
        let mut list: Vec<Item> = e
            .variants
            .iter()
            .map(|v| Item {
                label: v.name.clone(),
                kind: 20,
                detail: format!("{}.{}", e.name, v.name),
            })
            .collect();
        list.extend(fn_items(sigs, e.fns.values()));
        ix.members.insert(format!("e{i}"), list);
    }
    ix.members.insert("std.io".into(), std_io_items());
    ix.members.insert("std.fs".into(), std_fs_items());
    for (i, m) in sigs.modules.iter().enumerate() {
        let all = module_items(sigs, i, false);
        ix.members
            .insert(format!("m{i}"), module_items(sigs, i, true));
        let mut here = all;
        for (alias, target) in &m.imports {
            let detail = match target {
                Target::Module(t) => sigs.modules[*t].key.clone(),
                Target::StdIo => "std.io".into(),
                Target::StdFs => "std.fs".into(),
            };
            here.push(Item {
                label: alias.clone(),
                kind: 9,
                detail,
            });
        }
        ix.items.insert(m.file.0 as usize, here);
    }
    for f in &sigs.fns {
        if f.span != Span::default() {
            ix.fn_starts
                .entry(f.span.file.0 as usize)
                .or_default()
                .push(line_start(
                    &sources.file(f.span.file).text,
                    f.span.lo as usize,
                ));
        }
    }
    for v in ix.fn_starts.values_mut() {
        v.sort_unstable();
        v.dedup();
    }
    KEPT.with(|k| *k.borrow_mut() = Some(ix));
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at.min(text.len())].rfind('\n').map_or(0, |i| i + 1)
}

/// The members a value of `ty` has after `.`.
fn members_of(ty: &Ty) -> Option<String> {
    match ty {
        Ty::Struct(s) => Some(format!("s{}", s.0)),
        Ty::Enum(e) => Some(format!("e{}", e.0)),
        _ => None,
    }
}

fn fn_items<'a>(sigs: &Sigs, fns: impl Iterator<Item = &'a usize>) -> Vec<Item> {
    let mut list: Vec<Item> = fns
        .map(|f| Item {
            label: sigs.fns[*f].name.clone(),
            kind: 2,
            detail: fn_sig(sigs, &sigs.fns[*f]),
        })
        .collect();
    list.sort_by(|a, b| a.label.cmp(&b.label));
    list
}

/// The functions of `std.io`, which the checks know by name (Chapters 3
/// and 4).
fn std_io_items() -> Vec<Item> {
    let mut list: Vec<Item> = [
        ("print", "void print(str format, ...)"),
        ("println", "void println(str format, ...)"),
        ("read_line", "str read_line(ref u8[] buffer)"),
        ("ask_str", "str ask_str(str prompt, ref u8[] buffer)"),
    ]
    .iter()
    .map(|(label, detail)| Item {
        label: label.to_string(),
        kind: 3,
        detail: detail.to_string(),
    })
    .collect();
    for t in crate::types::ALL_INTS {
        list.push(Item {
            label: format!("ask_{}", t.name()),
            kind: 3,
            detail: format!("{0} ask_{0}(str prompt)", t.name()),
        });
    }
    list.sort_by(|a, b| a.label.cmp(&b.label));
    list
}

/// The functions of `std.fs` (Chapter 6).
fn std_fs_items() -> Vec<Item> {
    [
        ("create", "File!fs.Error create(str path)"),
        ("open", "File!fs.Error open(str path)"),
        (
            "read_line",
            "str!fs.Error read_line(ref File file, ref u8[] buffer)",
        ),
        ("write", "void write(ref File file, str text)"),
    ]
    .iter()
    .map(|(label, detail)| Item {
        label: label.to_string(),
        kind: 3,
        detail: detail.to_string(),
    })
    .collect()
}

fn module_items(sigs: &Sigs, m: usize, only_pub: bool) -> Vec<Item> {
    let mut list = Vec::new();
    for (name, item) in &sigs.modules[m].items {
        let (kind, detail, public) = match item {
            ItemRef::Fn(f) => (3, fn_sig(sigs, &sigs.fns[*f]), sigs.fns[*f].is_pub),
            ItemRef::Struct(s) => (22, format!("struct {name}"), sigs.structs[s.0].is_pub),
            ItemRef::Enum(e) => (13, format!("enum {name}"), sigs.enums[e.0].is_pub),
            ItemRef::Const(c) => (
                21,
                format!("const {} {name}", sigs.type_name(&sigs.consts[*c].ty)),
                sigs.consts[*c].is_pub,
            ),
            ItemRef::Range(r) => (22, format!("type {name}"), sigs.ranges[r.0].is_pub),
            ItemRef::Template(t) => (22, name.clone(), sigs.templates[*t].is_pub),
            ItemRef::Iface(i) => (8, format!("interface {name}"), sigs.ifaces[*i].is_pub),
        };
        if public || !only_pub {
            list.push(Item {
                label: name.clone(),
                kind,
                detail,
            });
        }
    }
    list.sort_by(|a, b| a.label.cmp(&b.label));
    list
}

/// `u32 add(u32 a, ref Point p)`.
fn fn_sig(sigs: &Sigs, f: &FnInfo) -> String {
    let params: Vec<String> = f
        .params
        .iter()
        .map(|p| {
            let mode = match p.mode {
                crate::ast::ParamMode::Value => "",
                crate::ast::ParamMode::Ref => "ref ",
                crate::ast::ParamMode::ConstRef => "const ref ",
            };
            format!("{mode}{} {}", sigs.type_name(&p.ty), p.name)
        })
        .collect();
    format!(
        "{} {}({})",
        sigs.type_name(&f.ret),
        f.name,
        params.join(", ")
    )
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
    let at = at.min(text.len());
    let before = &text[..at];
    let line = before.matches('\n').count();
    let start = line_start(text, at);
    let col: usize = before[start..].chars().map(char::len_utf16).sum();
    Json::obj([("line", Json::int(line)), ("character", Json::int(col))])
}

fn range(text: &str, lo: usize, hi: usize) -> Json {
    Json::obj([("start", position(text, lo)), ("end", position(text, hi))])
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

fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p)
        .or_else(|_| std::path::absolute(p))
        .unwrap_or_else(|_| p.to_path_buf())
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
    out: Box<dyn Write>,
}

/// What a file belongs to: the folder of its package or the file itself,
/// and the entry and graph to check.
fn target_of(path: &Path) -> Option<(PathBuf, PathBuf, crate::deps::Graph)> {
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
    let entry = if main.is_file() || canonical(&main) == canonical(path) {
        main
    } else {
        path.to_path_buf()
    };
    Some((entry.clone(), entry, crate::deps::Graph::plain(&folder)))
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
        let files: HashMap<PathBuf, String> = self
            .open
            .iter()
            .map(|(p, o)| (p.clone(), o.text.clone()))
            .collect();
        crate::modules::set_open_files(files);
        let mut targets: Vec<(PathBuf, PathBuf, crate::deps::Graph)> = Vec::new();
        for p in self.open.keys() {
            if let Some(t) = target_of(p) {
                if !targets.iter().any(|(k, _, _)| *k == t.0) {
                    targets.push(t);
                }
            }
        }
        let mut by_uri: HashMap<String, Vec<Json>> = HashMap::new();
        self.fixes.clear();
        for (key, entry, graph) in targets {
            let (sources, diags) = crate::driver::check_for_server(&entry, &graph);
            // The names come from the last check whose files parse.
            let parsed = !diags.list.iter().any(|d| d.code.starts_with("E00"));
            if let Some(ix) = KEPT.with(|k| k.borrow_mut().take()) {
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
    /// byte offset of a position.
    fn locate(&mut self, params: &Json) -> Option<(Index, usize, usize)> {
        if self.dirty {
            self.check();
        }
        let doc = params.get("textDocument")?;
        let path = canonical(&uri_to_path(doc.get("uri")?.as_str()?)?);
        let pos = params.get("position")?;
        let line = pos.get("line")?.as_usize()?;
        let col = pos.get("character")?.as_usize()?;
        let (key, _, _) = target_of(&path)?;
        let ix = self.index.get(&key)?.clone();
        let file = ix.paths.iter().position(|p| p.as_deref() == Some(&path))?;
        let at = offset(&ix.texts[file], line, col);
        Some((ix, file, at))
    }

    fn name_at(ix: &Index, file: usize, at: usize) -> Option<&Name> {
        ix.names
            .iter()
            .filter(|n| n.file == file && n.lo <= at && at <= n.hi)
            .min_by_key(|n| n.hi - n.lo)
    }

    fn location(ix: &Index, file: usize, lo: usize, hi: usize) -> Option<Json> {
        let path = ix.paths.get(file)?.as_ref()?;
        Some(Json::obj([
            ("uri", Json::str(path_to_uri(path))),
            ("range", range(&ix.texts[file], lo, hi)),
        ]))
    }

    fn definition(&mut self, params: &Json) -> Json {
        let Some((ix, file, at)) = self.locate(params) else {
            return Json::Null;
        };
        Self::name_at(&ix, file, at)
            .and_then(|n| n.decl)
            .and_then(|(f, lo, hi)| Self::location(&ix, f, lo, hi))
            .unwrap_or(Json::Null)
    }

    fn hover(&mut self, params: &Json) -> Json {
        let Some((ix, file, at)) = self.locate(params) else {
            return Json::Null;
        };
        match Self::name_at(&ix, file, at) {
            Some(n) => Json::obj([
                (
                    "contents",
                    Json::obj([
                        ("kind", Json::str("markdown")),
                        ("value", Json::str(n.hover.clone())),
                    ]),
                ),
                ("range", range(&ix.texts[file], n.lo, n.hi)),
            ]),
            None => Json::Null,
        }
    }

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
        if name.decl.is_none() {
            return Err("this name is declared outside the package".into());
        }
        let mut changes: Vec<(String, Json)> = Vec::new();
        let mut by_file: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
        for n in ix.names.iter().filter(|n| n.key == name.key) {
            by_file.entry(n.file).or_default().push((n.lo, n.hi));
        }
        if let Some((f, lo, hi)) = name.decl {
            by_file.entry(f).or_default().push((lo, hi));
        }
        for (f, mut places) in by_file {
            let Some(path) = ix.paths.get(f).and_then(Option::as_ref) else {
                continue;
            };
            places.sort_unstable();
            places.dedup();
            let edits = places
                .into_iter()
                .map(|(lo, hi)| {
                    Json::obj([
                        ("range", range(&ix.texts[f], lo, hi)),
                        ("newText", Json::str(new.clone())),
                    ])
                })
                .collect();
            changes.push((path_to_uri(path), Json::Arr(edits)));
        }
        Ok(Json::obj([("changes", Json::Obj(changes))]))
    }

    fn completion(&mut self, params: &Json) -> Json {
        let Some((ix, file, at)) = self.locate(params) else {
            return Json::Arr(vec![]);
        };
        // The text as it is now in the editor, which may be newer than the
        // last check that parsed.
        let path = ix.paths[file].clone();
        let (text, at) = match path.as_ref().and_then(|p| self.open.get(p)) {
            Some(o) => {
                let pos = params.get("position");
                let line = pos
                    .and_then(|p| p.get("line"))
                    .and_then(Json::as_usize)
                    .unwrap_or(0);
                let col = pos
                    .and_then(|p| p.get("character"))
                    .and_then(Json::as_usize)
                    .unwrap_or(0);
                (o.text.clone(), offset(&o.text, line, col))
            }
            None => (ix.texts[file].clone(), at),
        };
        let text = text.as_str();
        // The word being written, and whether a `.` comes before it.
        let word_start = text[..at]
            .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .map_or(0, |i| i + 1);
        let mut items: Vec<Item> = Vec::new();
        if word_start > 0 && text.as_bytes()[word_start - 1] == b'.' {
            let base_end = word_start - 1;
            let base_start = text[..base_end]
                .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .map_or(0, |i| i + 1);
            let base = &text[base_start..base_end];
            let key = Self::name_at(&ix, file, base_start)
                .and_then(|n| n.members.clone())
                .or_else(|| {
                    // A module reached by its import.
                    let here = ix.items.get(&file)?;
                    let m = here.iter().find(|i| i.kind == 9 && i.label == base)?;
                    // `std.io` and `std.fs` are part of the language, with
                    // no module of their own.
                    if ix.members.contains_key(&m.detail) {
                        return Some(m.detail.clone());
                    }
                    let n = ix.module_keys.iter().position(|k| *k == m.detail)?;
                    Some(format!("m{n}"))
                });
            if let Some(list) = key.and_then(|k| ix.members.get(&k)) {
                items.extend(list.iter().cloned());
            }
        } else {
            let start = ix
                .fn_starts
                .get(&file)
                .and_then(|v| v.iter().rev().find(|s| **s <= at).copied())
                .unwrap_or(0);
            let mut seen = BTreeSet::new();
            for (f, lo, name, ty) in ix.locals.iter().rev() {
                if *f == file && *lo >= start && *lo < at && seen.insert(name.clone()) {
                    items.push(Item {
                        label: name.clone(),
                        kind: 6,
                        detail: ty.clone(),
                    });
                }
            }
            if let Some(list) = ix.items.get(&file) {
                items.extend(list.iter().cloned());
            }
        }
        Json::Arr(
            items
                .into_iter()
                .map(|i| {
                    Json::obj([
                        ("label", Json::str(i.label)),
                        ("kind", Json::int(i.kind as usize)),
                        ("detail", Json::str(i.detail)),
                    ])
                })
                .collect(),
        )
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
            .map(|p| canonical(&p))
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

    /// Handles one message; `false` when the server ends.
    fn handle(&mut self, msg: &Json) -> bool {
        let method = msg.get("method").and_then(Json::as_str).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Json::Null);
        let id = msg.get("id").cloned();
        match method {
            "initialize" => {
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
                        self.open.insert(canonical(&p), Open { uri, text });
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
                    self.open.insert(canonical(&p), Open { uri, text });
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
                    self.open.remove(&canonical(&p));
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
        out: Box::new(std::io::stdout()),
    };
    loop {
        let msg = if server.dirty {
            match rx.recv_timeout(QUIET) {
                Ok(m) => m,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    server.check();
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
        if !server.handle(&msg) {
            return 0;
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
