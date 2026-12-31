//! The headers of C that a program imports (Chapter 30, rules 4 to 12 of
//! `specs/040-c-both-ways`): Clang reads each one, and what the program uses
//! of it becomes a module of Grizzly.

mod bind;
mod clang;
mod read;
mod store;
mod types;
mod write;

use std::collections::{HashMap, HashSet};

pub use bind::{Bind, BoundFn, Line, Says, Wrong};
pub use clang::{files_of, set_compiler, Clang};
pub use read::{header, Header};
pub use types::Widths;
pub use write::{c_names, grz_name, place_of, Import, Modules, CALLED};

/// The name a header imports the types of its package by.
pub const TYPES: &str = "c_types";

/// What a module made of a header has that its text does not say.
#[derive(Debug, Clone, Default)]
pub struct Side {
    /// What comes after `#include`; nothing in the module of the types.
    pub include: String,
    /// The files read, in the module of the types.
    pub files: Vec<std::path::PathBuf>,
    pub fns: HashMap<String, Crossing>,
    /// The names in the object file of the variables.
    pub vars: HashMap<String, String>,
    /// The names, and the fields as `struct.field`, that have no form in
    /// Grizzly, and why (`E0805`).
    pub refused: HashMap<String, String>,
    /// The texts that a function takes for C, by the place of each one.
    pub texts: HashMap<String, Vec<usize>>,
    /// The types whose fields the header does not have.
    pub blind: HashSet<String>,
    /// The types that stand for a function C receives, and whether it takes
    /// more arguments.
    pub calls: HashMap<String, bool>,
    /// What C calls each type, where it has a name for it.
    pub spelled: HashMap<String, String>,
    /// The size and the alignment of each struct, the header it is of, and
    /// what holds them in C.
    pub sizes: HashMap<String, (u64, u64, usize, String)>,
}

impl Side {
    /// Whether C has what is behind a function of the module.
    pub fn has(&self, name: &str) -> bool {
        self.fns.contains_key(name) || self.vars.contains_key(name)
    }
}

/// A function of C, as the generated C declares and calls it.
#[derive(Debug, Clone)]
pub struct Crossing {
    pub name: String,
    /// Its name in the object file.
    pub symbol: String,
    /// It is only in the header: a file that includes it has another that
    /// calls it.
    pub inside: bool,
    pub ret: Passed,
    pub params: Vec<Passed>,
    /// It takes more arguments after its parameters.
    pub more: bool,
}

/// How C passes a value.
#[derive(Debug, Clone, PartialEq)]
pub enum Passed {
    Nothing,
    /// The type as C writes it.
    Number(String),
    Address,
    Struct(String),
}

/// Why a header was not read.
#[derive(Debug, Clone)]
pub enum Unread {
    Absent,
    /// What Clang said, with the place.
    Wrong(String),
    Failed(String),
}

/// Reads the headers of a package and writes the modules of what is used of
/// them; with `every`, of all that they have. An error says of which one it
/// is. `kept` is the file of the last reading, for the next one.
pub fn read_kept(
    imports: &[Import],
    clang: &Clang,
    widths: Widths,
    every: bool,
    kept: Option<&std::path::Path>,
) -> Result<Modules, (usize, Unread)> {
    let Some(kept) = kept else {
        return read_all(imports, clang, widths, every);
    };
    let key = store::key(imports, &clang.how(), every);
    if let Some(made) = store::load(kept, &key) {
        return Ok(made);
    }
    let made = read_all(imports, clang, widths, every)?;
    if made.wrong.is_empty() {
        store::save(kept, &key, &made);
    }
    Ok(made)
}

/// The same, with nothing kept.
pub fn read_all(
    imports: &[Import],
    clang: &Clang,
    widths: Widths,
    every: bool,
) -> Result<Modules, (usize, Unread)> {
    let failed = |i: usize| move |e: String| (i, Unread::Failed(e));
    let dir = Folder::new().map_err(failed(0))?;
    let mut headers = Vec::new();
    let mut files = Vec::new();
    for (i, imp) in imports.iter().enumerate() {
        let file = dir.0.join(format!("read-{i}.c"));
        let text = format!("#include {}\n", imp.include);
        std::fs::write(&file, text).map_err(|e| failed(i)(e.to_string()))?;
        let tree = clang.tree(&file, None).map_err(failed(i))?;
        if !tree.ok {
            let said = tree.error().unwrap_or("the C compiler failed");
            let own = file.display().to_string();
            return Err(
                match said.starts_with(&own) && said.contains("file not found") {
                    true => (i, Unread::Absent),
                    false => (i, Unread::Wrong(said.to_string())),
                },
            );
        }
        files.extend(tree.files.iter().filter(|f| **f != file).cloned());
        headers.push(header(&tree.json().map_err(failed(i))?, widths));
    }
    let mut own = imports.to_vec();
    if every {
        for (imp, h) in own.iter_mut().zip(&headers) {
            imp.names.extend(h.names());
            let own = imp.include.trim_matches(['"', '<', '>']);
            let file = files.iter().find(|f| f.ends_with(own));
            let text = file.map(std::fs::read_to_string);
            imp.names
                .extend(macros(&text.and_then(Result::ok).unwrap_or_default()));
        }
    }
    let all: Vec<(&Import, &Header)> = own.iter().zip(&headers).collect();
    let mut made = write::modules(&all, clang, widths, &dir.0).map_err(failed(0))?;
    made.types.1.files = files;
    Ok(made)
}

/// The names that a header defines with a value.
fn macros(text: &str) -> Vec<String> {
    let one = |l: &str| {
        let l = l.trim_start().strip_prefix('#')?.trim_start();
        let (name, value) = l.strip_prefix("define")?.trim().split_once([' ', '\t'])?;
        (!name.contains('(') && !value.trim().is_empty()).then(|| name.to_string())
    };
    text.lines().filter_map(one).collect()
}

/// A folder that goes with its owner.
struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Result<Folder, String> {
        static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = format!("grizzly-c-{}-{n}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let made = std::fs::create_dir_all(&dir);
        made.map_err(|e| format!("cannot create `{}`: {e}", dir.display()))?;
        Ok(Folder(dir))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
