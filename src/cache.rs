//! What a package's build keeps in `build/cache/<profile>/` between builds
//! (`specs/019-packages/research.md` R7): a fingerprint of everything the
//! build read, so a build of an unchanged package does nothing; one object
//! file per module, compiled again only when its C changes, several at a
//! time; and a summary of each module's interface, with room for the pools
//! each public function changes, which stage 6 fills (IMP-006).

use std::path::{Path, PathBuf};

use crate::changes::Notes;
use crate::deps::Graph;
use crate::diag::Diags;
use crate::lexer::lex;
use crate::modules::Program;
use crate::sha256::{self, Sha256};
use crate::sigs::Sigs;
use crate::span::{SourceMap, Span};

/// The version of the summary format; a summary of another is not read.
pub const SUMMARY_FORMAT: u32 = 1;

/// The folder of one profile: `development` or `release`, inside the one of
/// the target when it is a chip.
pub fn dir(graph: &Graph, release: bool) -> PathBuf {
    let mut dir = graph.root().root.join("build").join("cache");
    if graph.target.is_board() {
        dir.push(graph.target.name());
    }
    dir.join(if release { "release" } else { "development" })
}

/// Every file of the packages' `src` folders, by path, in order.
fn sources_of(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            sources_of(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// Keeps the names of the files of C that the build read, for the next
/// fingerprint. Whether there is one, or was.
pub fn save_read(dir: &Path, files: &[PathBuf]) -> bool {
    let list = dir.join("c-files");
    if files.is_empty() {
        return std::fs::remove_file(list).is_ok();
    }
    let text: String = files.iter().map(|f| format!("{}\n", f.display())).collect();
    write(&list, &text).is_ok()
}

/// A hash of everything a build reads: the compiler, how it was asked, the
/// project files, the lock, every file of every package's `src` and the C
/// that the last build in `dir` read.
pub fn fingerprint(graph: &Graph, how: &str, dir: &Path) -> String {
    let mut h = Sha256::default();
    let mut add = |label: &str, data: &[u8]| {
        h.update(label.as_bytes());
        h.update(&[0]);
        h.update(data.len().to_string().as_bytes());
        h.update(&[0]);
        h.update(data);
    };
    add("compiler", env!("CARGO_PKG_VERSION").as_bytes());
    add("how", how.as_bytes());
    for p in &graph.packages {
        for f in ["grizzly.toml", "grizzly.lock"] {
            let path = p.root.join(f);
            add(
                &path.display().to_string(),
                &std::fs::read(&path).unwrap_or_default(),
            );
        }
        let mut files = Vec::new();
        sources_of(&p.src, &mut files);
        for f in files {
            add(
                &f.display().to_string(),
                &std::fs::read(&f).unwrap_or_default(),
            );
        }
    }
    let read = std::fs::read_to_string(dir.join("c-files")).unwrap_or_default();
    for f in read.lines() {
        add(f, &std::fs::read(f).unwrap_or_default());
    }
    format!("sha256:{}", sha256::to_hex(&h.finish()))
}

/// Whether the last build of this profile read the same things and left
/// its executable at `out`.
pub fn up_to_date(dir: &Path, print: &str, out: &Path) -> bool {
    let written = format!("{print}\n{}\n", out.display());
    let is = |file: PathBuf| std::fs::read_to_string(file).is_ok_and(|saved| saved == written);
    is(dir.join("fingerprint")) && is(last(dir)) && out.is_file()
}

pub fn save_fingerprint(dir: &Path, print: &str, out: &Path) -> Result<(), String> {
    let written = format!("{print}\n{}\n", out.display());
    write(&dir.join("fingerprint"), &written)?;
    write(&last(dir), &written)
}

/// Whether the executable in its place is the one of this profile.
pub fn own_program(dir: &Path) -> bool {
    std::fs::read(dir.join("fingerprint"))
        .is_ok_and(|own| std::fs::read(last(dir)).is_ok_and(|last| last == own))
}

/// The two profiles leave their executable in the same place: which build was
/// the last to do it.
fn last(dir: &Path) -> PathBuf {
    dir.with_file_name("last")
}

/// Writes through a file beside the destination, so a build that runs at
/// the same time never reads half of it.
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("cannot create `{}`: {e}", d.display()))?;
    }
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("cannot write `{}`: {e}", path.display())
        })
}

/// The interface of a module as text: its tokens, without the bodies of
/// functions that are not generic, so a change inside such a body, or in
/// spaces and comments, leaves it the same.
fn interface_text(m: &crate::modules::LoadedModule, sources: &SourceMap) -> String {
    let mut bodies: Vec<Span> = Vec::new();
    let mut add = |f: &crate::ast::FnDecl, generic: bool| {
        if !generic && f.generics.is_empty() && f.body.span.file == m.file {
            bodies.push(f.body.span);
        }
    };
    for item in &m.ast.items {
        match item {
            crate::ast::Item::Fn(f) => add(f, false),
            crate::ast::Item::Struct(s) => {
                for f in &s.fns {
                    add(f, !s.generics.is_empty());
                }
            }
            crate::ast::Item::Extend(e) => {
                for f in &e.fns {
                    add(f, false);
                }
            }
            _ => {}
        }
    }
    let file = sources.file(m.file);
    let mut quiet = Diags::default();
    let mut out = String::new();
    for t in lex(m.file, &file.text, &mut quiet) {
        if bodies
            .iter()
            .any(|b| t.span.lo >= b.lo && t.span.hi <= b.hi)
        {
            continue;
        }
        out += &file.text[t.span.lo as usize..t.span.hi as usize];
        out.push(' ');
    }
    out
}

/// Writes the summary of every module of the program's packages; a module
/// of the standard library has none.
pub fn save_summaries(
    dir: &Path,
    program: &Program,
    sources: &SourceMap,
    sigs: &Sigs,
    notes: &Notes,
    release: bool,
) -> Result<(), String> {
    // What the public functions of each module do to pools.
    let mut changes: Vec<Vec<String>> = vec![Vec::new(); program.modules.len()];
    for (_, f) in sigs.fns.all().filter(|(_, f)| f.is_pub) {
        if let Some(note) = notes.get(&f.span) {
            let owner = f.owner.as_ref().map(|t| sigs.type_name(t) + ".");
            let line = format!(
                "{}{} {}",
                owner.unwrap_or_default(),
                f.name,
                note.replace('\n', " ")
            );
            changes[f.module].push(line);
        }
    }
    for list in &mut changes {
        list.sort();
        list.dedup();
    }
    let hashes: Vec<String> = program
        .modules
        .iter()
        .zip(&changes)
        .map(|(m, changes)| {
            let text = interface_text(m, sources) + &changes.join("\n");
            format!("sha256:{}", sha256::hex(text.as_bytes()))
        })
        .collect();
    for (i, m) in program.modules.iter().enumerate() {
        if m.package == crate::modules::STD {
            continue;
        }
        let source = sha256::hex(sources.file(m.file).text.as_bytes());
        let mut imports: Vec<String> = m
            .imports
            .iter()
            .filter_map(|(_, t, _)| match t {
                crate::modules::Target::Module(j) => {
                    Some(format!("{} {}", program.modules[*j].key, hashes[*j]))
                }
                _ => None,
            })
            .collect();
        imports.sort();
        let list = |v: &[String]| {
            v.iter()
                .map(|s| crate::toml::quote(s))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let text = format!(
            "# The interface of a module, for the builds that follow.\nformat = {SUMMARY_FORMAT}\ncompiler = {}\nprofile = {}\nmodule = {}\nsource = {}\ninterface = {}\nimports = [{}]\n# The pools each public function changes.\nchanges = [{}]\n",
            crate::toml::quote(env!("CARGO_PKG_VERSION")),
            crate::toml::quote(if release { "release" } else { "development" }),
            crate::toml::quote(&m.key),
            crate::toml::quote(&format!("sha256:{source}")),
            crate::toml::quote(&hashes[i]),
            list(&imports),
            list(&changes[i]),
        );
        write(
            &dir.join("summaries").join(format!("{}.sum", m.c_prefix)),
            &text,
        )?;
    }
    Ok(())
}

/// One C compilation to make: the file, the object and the key that says
/// whether the object on disk is still the one it would make.
pub struct Unit {
    pub source: PathBuf,
    pub object: PathBuf,
    pub key: String,
}

/// The units whose object is missing or was made from other C or flags.
pub fn stale(units: &[Unit]) -> Vec<&Unit> {
    units
        .iter()
        .filter(|u| {
            let key = u.object.with_extension("key");
            !u.object.is_file()
                || std::fs::read_to_string(key).ok().as_deref() != Some(u.key.as_str())
        })
        .collect()
}

/// Writes the C files that changed, keeping the others as they are.
pub fn write_changed(dir: &Path, files: &[crate::emit::CFile]) -> Result<(), String> {
    for f in files {
        let p = dir.join(&f.name);
        if std::fs::read_to_string(&p).ok().as_deref() != Some(f.text.as_str()) {
            write(&p, &f.text)?;
        }
    }
    Ok(())
}
