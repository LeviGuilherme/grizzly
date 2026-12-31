//! The language server on every program of the repository (BUG-034 and
//! BUG-035). A program that is right says itself what the editor must
//! answer: each name written in it has a hover and a declaration, is in the
//! list the editor offers where it is written, and is renamed without
//! breaking the program. No failure is accepted.
//!
//! `cargo test` asks about a part of the names of each program, always the
//! same; with `GRIZZLY_EDITOR_ALL=1` it asks about all of them, and
//! `GRIZZLY_EDITOR_ONLY=etapa-6/pass/p20` keeps the programs whose path has it.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use grizzly::json::Json;
use grizzly::lexer::{lex, Tok, Token};
use grizzly::span::FileId;

mod lsp_client;
use lsp_client::{at, uri_of, Client};

/// One name of how many is asked about, when it is not all of them.
const PART: usize = 12;

fn all() -> bool {
    std::env::var_os("GRIZZLY_EDITOR_ALL").is_some()
}

/// Whether the name number `n` of the file number `file` is asked about.
fn asked(file: usize, n: usize) -> bool {
    all() || (n + file).is_multiple_of(PART)
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn files_in(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut list: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    list.sort();
    for p in list {
        if p.is_dir() {
            files_in(&p, out);
        } else if p.extension().is_some_and(|x| x == "grz") {
            out.push(p);
        }
    }
}

/// The programs with an error on purpose in a file of `tests/`, which only
/// `grizzly test` and the editor read.
const REFUSED: &[&str] = &[
    "p24_build_does_not_read_the_tests_folder",
    "t07_a_test_file_sees_only_what_is_pub",
    "t08_a_test_file_named_as_a_module",
    "t12_a_test_file_does_not_see_the_dependencies_of_a_dependency",
];

/// The programs in the folders named `kind` of the suite, of the book and of
/// the integration program; `true` also takes the ones of `bench/`.
fn programs(kinds: &[&str], bench: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    files_in(&root().join("tests"), &mut out);
    if bench {
        files_in(&root().join("bench").join("programs"), &mut out);
    }
    let base = root();
    let only = std::env::var("GRIZZLY_EDITOR_ONLY").unwrap_or_default();
    let clang = grizzly::toolchain::find_clang().is_some();
    out.retain(|p| {
        if !p.to_string_lossy().contains(&only) {
            return false;
        }
        let rel: Vec<String> = p
            .strip_prefix(&base)
            .unwrap()
            .iter()
            .map(|c| c.to_string_lossy().into_owned())
            .collect();
        if rel.iter().any(|c| REFUSED.contains(&c.as_str())) {
            return false;
        }
        // Only Clang reads a header of C, which any file of the case may import.
        if !clang {
            let case = base.join(rel.iter().take(4).collect::<PathBuf>());
            let mut all = Vec::new();
            match case.is_dir() {
                true => files_in(&case, &mut all),
                false => all.push(case),
            }
            if all.iter().any(|f| read(f).contains("\nimport c \"")) {
                return false;
            }
        }
        // A file with no project is for the computer in the editor: what is
        // for a chip is asked about in the package of `etapa-8/build`.
        if read(p)
            .lines()
            .any(|l| l.starts_with("// target: ") && !l.contains("host"))
            && !p.iter().any(|c| c == "src")
        {
            return false;
        }
        // The Portuguese book and its translation have the same programs.
        match rel[0].as_str() {
            "bench" => true,
            _ => rel.len() > 3 && rel[1] != "book" && kinds.contains(&rel[2].as_str()),
        }
    });
    out
}

/// Runs `job` on each file, one server for each, on every core.
fn each(files: &[PathBuf], job: impl Fn(usize, &Path) -> Vec<String> + Sync) {
    let some = std::env::var_os("GRIZZLY_EDITOR_ONLY").is_some();
    assert!(some || files.len() > 20, "only {} programs", files.len());
    let next = AtomicUsize::new(0);
    let failed: Mutex<Vec<String>> = Mutex::default();
    let threads = std::thread::available_parallelism().map_or(2, usize::from);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(f) = files.get(i) else {
                    return;
                };
                let shown = f.strip_prefix(root()).unwrap().display().to_string();
                let list = job(i, f);
                let mut all = failed.lock().unwrap();
                all.extend(list.into_iter().map(|x| format!("{shown}: {x}")));
            });
        }
    });
    let mut failed = failed.into_inner().unwrap();
    failed.sort();
    let shown = &failed[..failed.len().min(40)];
    assert!(
        failed.is_empty(),
        "{} failures:\n{}",
        failed.len(),
        shown.join("\n")
    );
}

struct Program {
    client: Client,
    uri: String,
    text: String,
    toks: Vec<Token>,
}

impl Program {
    fn open(path: &Path) -> Program {
        let text = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        let uri = uri_of(path);
        let mut client = Client::start();
        client.request(
            "initialize",
            Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
        );
        client.notify("initialized", Json::obj([]));
        client.open(&uri, &text);
        let toks = lex(FileId(0), &text, &mut Default::default());
        Program {
            client,
            uri,
            text,
            toks,
        }
    }

    /// Asks about the offset `o` of `text`, which the editor has.
    fn ask(&mut self, what: &str, text: &str, o: usize, more: Option<(&str, Json)>) -> Json {
        let (line, col) = position(text, o);
        let mut params = at(&self.uri, line, col);
        if let (Json::Obj(list), Some((k, v))) = (&mut params, more) {
            list.push((k.to_string(), v));
        }
        self.client.request(&format!("textDocument/{what}"), params)
    }

    /// The errors of the files of the program, after a check.
    fn errors(&mut self, text: &str) -> Vec<String> {
        self.client.pending.clear();
        self.ask("hover", text, 0, None);
        let mut last: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for v in &self.client.pending {
            let p = v.get("params").unwrap();
            let Some(Json::Arr(list)) = p.get("diagnostics") else {
                continue;
            };
            let uri = p.get("uri").and_then(Json::as_str).unwrap().to_string();
            let errors = list
                .iter()
                .filter(|d| d.get("severity").and_then(Json::as_usize) == Some(1))
                .map(|d| format!("{} {}", str_of(d, "code"), str_of(d, "message")))
                .collect();
            last.insert(uri, errors);
        }
        last.into_values().flatten().collect()
    }

    /// The places of the names, with their tokens. The primitive types and
    /// the words the grammar knows by their place have nothing to say.
    fn names(&self) -> Vec<(usize, String, usize)> {
        let mut out = Vec::new();
        for (i, t) in self.toks.iter().enumerate() {
            let Tok::Ident(n) = &t.tok else {
                continue;
            };
            let after_dot = i > 0 && self.toks[i - 1].tok == Tok::Dot;
            #[rustfmt::skip]
            let word = matches!(
                n.as_str(),
                "_" | "u8" | "u16" | "u32" | "u64" | "usize" | "i8" | "i16" | "i32" | "i64" | "f32"
                    | "f64" | "bool" | "rune" | "str" | "Self" | "some" | "ok" | "err" | "as" | "from"
            );
            // `c` in `import c "file.h"`.
            let header = i > 0
                && self.toks[i - 1].tok == Tok::Import
                && matches!(self.toks.get(i + 1).map(|t| &t.tok), Some(Tok::Str(..)));
            if after_dot || !(word || header) {
                out.push((i, n.clone(), t.span.lo as usize));
            }
        }
        out
    }
}

fn str_of<'a>(v: &'a Json, key: &str) -> &'a str {
    v.get(key).and_then(Json::as_str).unwrap_or("")
}

fn position(text: &str, o: usize) -> (usize, usize) {
    let before = &text[..o];
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    let col = before[start..].chars().map(char::len_utf16).sum();
    (before.matches('\n').count(), col)
}

fn offset(text: &str, p: &Json) -> usize {
    let n = |k: &str| p.get(k).and_then(Json::as_usize).unwrap();
    let mut lo = 0;
    for _ in 0..n("line") {
        lo += text[lo..].find('\n').unwrap() + 1;
    }
    let mut units = n("character");
    for (i, c) in text[lo..].char_indices() {
        if units == 0 {
            return lo + i;
        }
        units -= c.len_utf16();
    }
    text.len()
}

/// The text of a range of the protocol.
fn range(text: &str, r: &Json) -> (usize, usize) {
    let side = |k: &str| offset(text, r.get(k).unwrap());
    (side("start"), side("end"))
}

fn line_of(text: &str, o: usize) -> &str {
    let lo = text[..o].rfind('\n').map_or(0, |i| i + 1);
    text[lo..].lines().next().unwrap_or("").trim()
}

fn path_of(uri: &str) -> PathBuf {
    let p = uri.strip_prefix("file://").unwrap().replace("%3A", ":");
    let windows = p.as_bytes().get(2) == Some(&b':');
    PathBuf::from(if windows { &p[1..] } else { &p })
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The folder of the package a file is in.
fn package(path: &Path) -> &Path {
    path.ancestors()
        .find(|d| d.join("grizzly.toml").is_file())
        .unwrap_or(path)
}

/// A file of the library, which the server wrote for the editor to open.
fn of_library(uri: &str) -> bool {
    uri.contains("/std/") && uri.contains(env!("CARGO_PKG_VERSION"))
}

const RIGHT: &[&str] = &["pass", "trap", "build", "test"];

/// Whether the name at an offset is the one a pool is declared with.
fn text_of_pool(text: &str, o: usize) -> bool {
    text[..o].trim_end().ends_with("pool")
}

/// Each name has a hover, and a declaration with the same name.
#[test]
fn every_name_says_what_it_is() {
    each(&programs(RIGHT, true), |file, path| {
        let mut p = Program::open(path);
        let text = p.text.clone();
        let mut out: Vec<String> = p.errors(&text);
        for (n, (_, name, o)) in p.names().into_iter().enumerate() {
            if !asked(file, n) {
                continue;
            }
            let mut wrong = |what: &str| {
                out.push(format!("`{name}` {what} in `{}`", line_of(&text, o)));
            };
            let hover = p.ask("hover", &text, o, None);
            if !matches!(hover.get("result"), Some(Json::Obj(_))) {
                wrong("has no hover");
            }
            let to = p.ask("definition", &text, o, None);
            let Some(to @ Json::Obj(_)) = to.get("result") else {
                wrong("has no declaration");
                continue;
            };
            let uri = str_of(to, "uri");
            let target = if uri == p.uri {
                text.clone()
            } else {
                read(&path_of(uri))
            };
            let (lo, hi) = range(&target, to.get("range").unwrap());
            // A module is declared by its whole file.
            let module = (lo, hi) == (0, 0);
            if !module && target[lo..hi] != name {
                // An attribute's argument, or a module named with `as`.
                // What every pool has is declared by the pool.
                let line = line_of(&text, o);
                let pool = text_of_pool(&target, lo);
                // `ref_` is the `ref` of a header, and `box_owned` the
                // resource of its `box`.
                let of_c = name.strip_prefix(&target[lo..hi]);
                let of_c = uri.ends_with(".h") && matches!(of_c, Some("_" | "_owned"));
                if !line.starts_with("@trap") && !line.starts_with("import") && !pool && !of_c {
                    wrong(&format!("goes to `{}`", &target[lo..hi]));
                }
            }
        }
        p.client.stop();
        out
    });
}

/// Each name the program declares can be renamed, and the program with the
/// new name has no error.
#[test]
fn every_rename_keeps_the_program_right() {
    // The names the interfaces of the language give, and the entry point.
    #[rustfmt::skip]
    const FIXED: &[&str] = &[
        "main", "eq", "less", "hash", "show", "add", "sub", "mul", "allocate", "grow",
        "release", "free", "next", "drop", "run", "handle",
    ];
    each(&programs(RIGHT, true), |file, path| {
        let mut p = Program::open(path);
        let text = p.text.clone();
        let mut out = Vec::new();
        let mut done = HashSet::new();
        for (n, (_, name, o)) in p.names().into_iter().enumerate() {
            if !asked(file, n) || FIXED.contains(&name.as_str()) {
                continue;
            }
            let to = p.ask("definition", &text, o, None);
            let Some(to @ Json::Obj(_)) = to.get("result") else {
                continue;
            };
            let place = to.text();
            let uri = str_of(to, "uri").to_string();
            let r = to.get("range").unwrap();
            let module = r.get("start") == r.get("end");
            // `Id`, `add` and the others are of every pool.
            let target = match uri == p.uri {
                true => text.clone(),
                false => read(&path_of(&uri)),
            };
            let (lo, hi) = range(&target, r);
            if text_of_pool(&target, lo) && target[lo..hi] != name {
                continue;
            }
            if of_library(&uri) || module || !done.insert(place) {
                continue;
            }
            let mut wrong = |what: String| {
                out.push(format!("`{name}` {what} in `{}`", line_of(&text, o)));
            };
            let new = Some(("newName", Json::str("renamed_here")));
            let got = p.ask("rename", &text, o, new);
            let Some(Json::Obj(files)) = got.get("result").and_then(|r| r.get("changes")) else {
                let why = got.get("error").map_or("", |e| str_of(e, "message"));
                if why.contains("in a dependency") && !path_of(&uri).starts_with(package(path)) {
                    continue;
                }
                // The header is of C, whose files call it too.
                if why.contains("outside the package") && uri.ends_with(".h") {
                    continue;
                }
                // A folder in `import util.text as words;`.
                if why.contains("rename `") {
                    continue;
                }
                wrong(format!("is not renamed ({why})"));
                continue;
            };
            let mut before = Vec::new();
            for (uri, edits) in files {
                let old = if *uri == p.uri {
                    text.clone()
                } else {
                    read(&path_of(uri))
                };
                let mut edits: Vec<(usize, usize)> = edits
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| range(&old, e.get("range").unwrap()))
                    .collect();
                edits.sort_unstable();
                let mut new = old.clone();
                for (lo, hi) in edits.into_iter().rev() {
                    if old[lo..hi] != name {
                        wrong(format!("changes `{}`", &old[lo..hi]));
                    }
                    new.replace_range(lo..hi, "renamed_here");
                }
                if *uri == p.uri {
                    p.client.change(uri, &new);
                } else {
                    p.client.open(uri, &new);
                }
                before.push((uri.clone(), old));
            }
            for e in p.errors("") {
                wrong(format!("renamed gives {e}"));
            }
            for (uri, old) in before {
                p.client.change(&uri, &old);
            }
        }
        p.client.stop();
        out
    });
}

/// Where a name is written, the editor offers it: with the word begun in the
/// program as it is, with the rest of the line not written yet, and right
/// after the `.`.
#[test]
fn every_name_is_offered_where_it_is_written() {
    each(&programs(RIGHT, true), |file, path| {
        let mut p = Program::open(path);
        let text = p.text.clone();
        let mut out = Vec::new();
        for (n, (i, name, o)) in p.names().into_iter().enumerate() {
            if !asked(file, n) {
                continue;
            }
            let end = text[o..].find('\n').map_or(text.len(), |k| o + k);
            // The list has what exists: not the name being declared, nor one
            // the rest of the line declares.
            let to = p.ask("definition", &text, o, None);
            let to = to.get("result").unwrap();
            let mut cut = true;
            if str_of(to, "uri") == p.uri {
                let (lo, _) = range(&text, to.get("range").unwrap());
                if lo == o {
                    continue;
                }
                cut = !(o..end).contains(&lo);
            }
            let first = o + name.chars().next().unwrap().len_utf8();
            let mut ways = vec![("begun", text.clone(), first)];
            if cut {
                let without = |upto: usize| format!("{}{}", &text[..upto], &text[end..]);
                ways.push(("begun at the end", without(first), first));
                if i > 0 && p.toks[i - 1].tok == Tok::Dot {
                    ways.push(("after the `.`", without(o), o));
                }
            }
            for (how, edited, o2) in ways {
                p.client.change(&p.uri.clone(), &edited);
                let got = p.ask("completion", &edited, o2, None);
                let list = got.get("result").and_then(Json::as_array);
                let found = list.is_some_and(|l| l.iter().any(|x| str_of(x, "label") == name));
                if !found {
                    let line = line_of(&text, o);
                    let seen = list.map_or(0, |l| l.len());
                    out.push(format!("`{name}` {how} is not in the {seen} of `{line}`"));
                }
            }
            p.client.change(&p.uri.clone(), &text);
        }
        p.client.stop();
        out
    });
}

/// A program cut anywhere, or without a piece, never stops the server nor a
/// request, and the names after an error of syntax keep what they are.
#[test]
fn a_broken_program_is_answered() {
    each(&programs(RIGHT, true), |file, path| {
        let mut p = Program::open(path);
        let text = p.text.clone();
        let mut out = Vec::new();
        p.errors(&text);
        // An error of syntax between the imports and the first item.
        let names = p.names();
        let first = p
            .toks
            .iter()
            .rposition(|t| t.tok == Tok::Import)
            .and_then(|i| p.toks[i..].iter().find(|t| t.tok == Tok::Semi))
            .map_or(0, |t| t.span.hi as usize);
        const WRONG: &str = "\nstruct { ã\n";
        let broken = format!("{}{WRONG}{}", &text[..first], &text[first..]);
        p.client.change(&p.uri.clone(), &broken);
        for (n, (_, name, o)) in names.into_iter().enumerate() {
            if o < first || !asked(file, n) {
                continue;
            }
            let got = p.ask("hover", &broken, o + WRONG.len(), None);
            let r = got.get("result").and_then(|r| r.get("range"));
            let word = r.map(|r| range(&broken, r)).map(|(a, b)| &broken[a..b]);
            if word != Some(name.as_str()) {
                out.push(format!("`{name}` is {word:?} after an error of syntax"));
            }
        }
        // The places come from the text, so a failure repeats.
        let mut seed = text.len() * 7919 + file;
        let mut random = |below: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff;
            (seed >> 8) % below
        };
        let floor = |mut o: usize| {
            while !text.is_char_boundary(o) {
                o -= 1;
            }
            o
        };
        for _ in 0..if all() { 25 } else { 2 } {
            let a = floor(random(text.len()));
            let b = floor((a + 1 + random(40)).min(text.len()));
            for edited in [
                text[..a].to_string(),
                format!("{}{}", &text[..a], &text[b..]),
            ] {
                p.client.change(&p.uri.clone(), &edited);
                for what in ["completion", "hover", "definition", "formatting"] {
                    let got = p.ask(what, &edited, a, None);
                    if let Some(e) = got.get("error") {
                        let e = str_of(e, "message");
                        out.push(format!("{what} at {a}, without {a}..{b}: {e}"));
                    }
                }
            }
        }
        p.client.stop();
        out
    });
}

/// A name bound inside an argument that is only tried, to find the types of
/// a generic call, is forgotten with its local (BUG-073).
#[test]
fn a_name_bound_in_a_tried_argument_is_forgotten() {
    let path = root().join("tests/etapa-7/trap/t20_a_stuck_supervised_group.grz");
    let mut p = Program::open(&path);
    let text = p.text.clone();
    let a = text
        .find("reader);\n    while (workers.failed() is some info)")
        .unwrap();
    let b = a + "reader);\n    w".len();
    let edited = format!("{}{}", &text[..a], &text[b..]);
    p.client.change(&p.uri.clone(), &edited);
    let got = p.ask("completion", &edited, a, None);
    p.client.stop();
    assert!(
        got.get("error").is_none(),
        "{:?}",
        got.get("error").map(|e| str_of(e, "message"))
    );
}

/// The editor shows the errors `grizzly check` gives.
#[test]
fn the_editor_and_the_terminal_show_the_same_errors() {
    let entries: Vec<PathBuf> = programs(&["fail"], false)
        .into_iter()
        .filter(|p| {
            // A folder is one program, checked by its `main.grz`.
            p.ancestors().skip(1).take(3).all(|dir| {
                let main = dir.join("main.grz");
                !main.is_file() || main == **p
            })
        })
        .filter(|p| p.parent().unwrap().file_name().unwrap() != "src")
        .collect();
    each(&entries, |_, path| {
        let mut p = Program::open(path);
        let text = p.text.clone();
        let mut editor = p.errors(&text);
        p.client.stop();
        let done = std::process::Command::new(lsp_client::bin())
            .args(["check", "--format", "json"])
            .arg(path)
            .output()
            .unwrap();
        let mut terminal: Vec<String> = String::from_utf8_lossy(&done.stderr)
            .lines()
            .filter_map(|l| Json::parse(l).ok())
            .filter(|v| str_of(v, "kind") == "diagnostic" && str_of(v, "severity") == "error")
            .map(|v| format!("{} {}", str_of(&v, "code"), str_of(&v, "message")))
            .collect();
        // The editor adds the notes to the message.
        for e in &mut editor {
            e.truncate(e.find("\nnote: ").unwrap_or(e.len()));
            e.truncate(e.find("\nhelp: ").unwrap_or(e.len()));
        }
        editor.sort();
        terminal.sort();
        if editor == terminal {
            return Vec::new();
        }
        vec![format!("editor {editor:?}, terminal {terminal:?}")]
    });
}
