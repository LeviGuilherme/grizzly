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
    /// What the name refers to; every place with the same one is renamed
    /// together.
    key: String,
    /// The key in `members` of what goes after the `.` of this name.
    members: Option<String>,
}

/// What the last check of a package found.
#[derive(Debug, Default, Clone)]
pub struct Index {
    /// The full path of each file of the check, by its number; `None` for
    /// the files of the standard library.
    paths: Vec<Option<PathBuf>>,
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
        if i == 0 || toks[i - 1].tok != Tok::Dot {
            let mut list = here.clone();
            list.extend(complete::language());
            return Some(list);
        }
        let Tok::Ident(base) = &toks.get(i.checked_sub(2)?)?.tok else {
            return None;
        };
        if i >= 3 && toks[i - 3].tok == Tok::Dot {
            return None;
        }
        let text = &self.texts[file];
        let value = self
            .names
            .iter()
            .filter(|n| n.file == file && text.get(n.lo..n.hi) == Some(base))
            .filter_map(|n| Some((n.lo.abs_diff(at), n.members.as_ref()?)))
            .min_by_key(|(far, _)| *far)
            .and_then(|(_, key)| self.members.get(key));
        value
            .or_else(|| self.members.get(&format!("m{module}:{base}")))
            .or_else(|| self.members.get(&format!("t{module}:{base}")))
            .cloned()
    }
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
        cursor: crate::cursor::take().map(|c| complete::at(sigs, &c)),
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
        let (decl, hover, value) = match &def {
            Def::Local { decl, ty } => {
                let name = text_of(*decl);
                (
                    *decl,
                    format!("{} {name}", sigs.type_name(ty)),
                    Some(ty.clone()),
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
                    Some(fi.ty.clone()),
                )
            }
            Def::Struct(s) => {
                let info = &sigs.structs[s.0];
                (info.span, format!("struct {}", info.name), None)
            }
            Def::Enum(e) => {
                let info = &sigs.enums[e.0];
                (info.span, format!("enum {}", info.name), None)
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
        let members = value.and_then(|ty| {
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
            decl: real.then_some((decl.file.0 as usize, decl.lo as usize, decl.hi as usize)),
            hover,
            key: format!("{}:{}:{}", decl.file.0, decl.lo, decl.hi),
            members,
        });
    }
    for (i, m) in sigs.modules.iter().enumerate() {
        if ix.paths[m.file.0 as usize].is_none() {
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
            ix.members
                .insert(format!("t{i}:{name}"), complete::of_type(sigs, i, &ty));
        }
        for t in crate::types::ALL_INTS {
            let ty = Ty::Int(t);
            ix.members.insert(
                format!("t{i}:{}", t.name()),
                complete::of_type(sigs, i, &ty),
            );
        }
        for (alias, target) in &m.imports {
            ix.members
                .insert(format!("m{i}:{alias}"), complete::of_module(sigs, *target));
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
        crate::modules::set_open_files(self.texts());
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
        let file = ix.file_of(&path)?;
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
        let list = self.complete(params).unwrap_or_default();
        Json::Arr(
            list.into_iter()
                .map(|i| {
                    // What the program names comes before the words of the
                    // language, and its variables before the rest.
                    let order = match i.kind {
                        kind::VARIABLE => "0",
                        kind::KEYWORD => "2",
                        _ => "1",
                    };
                    Json::obj([
                        ("sortText", Json::str(format!("{order}{}", i.label))),
                        ("label", Json::str(i.label)),
                        ("kind", Json::int(i.kind as usize)),
                        ("detail", Json::str(i.detail)),
                    ])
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
        let path = canonical(&uri_to_path(uri)?);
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
        let text = format!("{}{CURSOR}{}", &text[..lo], &text[hi..]);
        let toks = crate::lexer::lex(FileId(0), &text, &mut Diags::default());
        let word = toks
            .iter()
            .position(|t| matches!(&t.tok, Tok::Ident(n) if n == CURSOR));
        let (folder, entry, graph) = target_of(&path)?;
        match word {
            Some(i) => {
                if complete::is_new_name(&toks, i, &text) {
                    return None;
                }
                if let Some(before) = complete::import_path(&toks, i) {
                    return Some(complete::of_import(&before, &graph));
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
        let mut files = self.texts();
        files.insert(path.clone(), text);
        crate::modules::set_open_files(files);
        let mut now = crate::driver::check_at_cursor(&entry, &graph);
        // A file nothing imports yet is checked on its own.
        if now.file_of(&path).is_none() && entry != path {
            now = crate::driver::check_at_cursor(&path, &graph);
        }
        if let Some(list) = now.cursor.take() {
            return Some(list);
        }
        let i = word?;
        let last = self.index.get(&folder);
        let mut list = now.around(&path, &toks, i, lo).unwrap_or_default();
        // The mark may have broken the item it is in, or the ones after it.
        for old in last
            .and_then(|ix| ix.around(&path, &toks, i, lo))
            .unwrap_or_default()
        {
            if !list.iter().any(|n| n.label == old.label) {
                list.push(old);
            }
        }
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
