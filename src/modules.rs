//! Finds and loads the modules of a program: the entry file and every file it
//! imports, directly or not. Each file is read and parsed on its own (phase 1).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::ast;
use crate::diag::{Diagnostic, Diags};
use crate::lexer::{lex, Tok};
use crate::parser::parse;
use crate::span::{FileId, SourceMap, Span};

/// What an `import` refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Module(usize),
    StdIo,
    StdFs,
}

pub struct LoadedModule {
    /// The dotted path, such as `geom.vec`, or the entry file's name.
    pub key: String,
    /// The prefix of the C names of its items, such as `geom_vec`.
    pub c_prefix: String,
    pub file: FileId,
    pub ast: ast::Module,
    /// The name each import is reachable by (its last segment), and its target.
    pub imports: Vec<(String, Target, Span)>,
}

pub struct Program {
    pub modules: Vec<LoadedModule>,
    /// The module that holds `main`.
    pub entry: usize,
}

/// The modules of the standard library written in Grizzly, embedded in the
/// compiler (R9 of `specs/015-generics-and-collections`): `std.<name>`.
pub const STD_MODULES: &[(&str, &str)] = &[
    ("list", include_str!("std/list.grz")),
    ("text", include_str!("std/text.grz")),
    ("map", include_str!("std/map.grz")),
    ("mem", include_str!("std/mem.grz")),
];

/// The name a second declaration of a struct takes inside the compiler: its
/// own name, `#` and its number of parameters, as `List#1` for `List<T>`
/// beside `List<T, N>`. Only the standard library declares a name twice
/// (R10), and the written arguments pick the form.
pub fn form_name(name: &str, arity: usize) -> String {
    format!("{name}#{arity}")
}

/// The name a program writes for a struct: `List` for `List#1`.
pub fn plain_name(name: &str) -> &str {
    name.split('#').next().unwrap_or(name)
}

/// Gives a struct declared a second time, with another number of
/// parameters, its `form_name`.
fn second_forms(ast: &mut ast::Module) {
    let mut seen = std::collections::HashSet::new();
    for item in &mut ast.items {
        if let ast::Item::Struct(s) = item {
            if !seen.insert(s.name.clone()) {
                s.name = form_name(&s.name, s.generics.len());
            }
        }
    }
}

/// Whether a module key names a module of the standard library.
pub fn is_std(key: &str) -> bool {
    key.strip_prefix("std.")
        .is_some_and(|n| STD_MODULES.iter().any(|(m, _)| *m == n))
}

/// Turns a file name into a module name: hyphens become underscores (FR-045).
pub fn module_name(stem: &str) -> String {
    stem.replace('-', "_")
}

/// Loads the program whose entry point is `entry` (a `.grz` file). Imports are
/// relative to the entry file's folder; circular imports are allowed.
pub fn load(entry: &Path, sources: &mut SourceMap, diags: &mut Diags) -> Result<Program, String> {
    let text = std::fs::read_to_string(entry)
        .map_err(|e| format!("cannot read `{}`: {e}", entry.display()))?;
    let root = entry.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = entry
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("main")
        .to_string();
    let name = module_name(&stem);
    let mut loader = Loader {
        root,
        sources,
        diags,
        modules: Vec::new(),
        by_key: HashMap::new(),
        parse_on: Default::default(),
    };
    let display = entry.display().to_string();
    let first = loader.add(name.clone(), name, display, text);
    let mut next = 0;
    loop {
        while next < loader.modules.len() {
            loader.resolve_imports(next);
            next += 1;
        }
        if loader.by_key.contains_key("std.text") || !loader.wants_text() {
            break;
        }
        let (_, text) = STD_MODULES
            .iter()
            .find(|(m, _)| *m == "text")
            .expect("std.text is embedded");
        loader.add(
            "std.text".into(),
            "grz_text".into(),
            "std/text.grz".into(),
            text.to_string(),
        );
    }
    Ok(Program {
        modules: loader.modules,
        entry: first,
    })
}

struct Loader<'a> {
    root: PathBuf,
    sources: &'a mut SourceMap,
    diags: &'a mut Diags,
    modules: Vec<LoadedModule>,
    by_key: HashMap<String, usize>,
    /// The names `parse` or `parse_base` is called on, as `u32` in
    /// `u32.parse(...)`.
    parse_on: std::collections::HashSet<String>,
}

impl Loader<'_> {
    fn add(&mut self, key: String, c_prefix: String, display: String, text: String) -> usize {
        let file = self.sources.add(display, text);
        let src = self.sources.file(file).text.clone();
        let toks = lex(file, &src, self.diags);
        // `u32.parse(...)` needs `std.text`, imported or not (Chapter 16).
        for w in toks.windows(4) {
            if let (Tok::Ident(t), Tok::Dot, Tok::Ident(n), Tok::LParen) =
                (&w[0].tok, &w[1].tok, &w[2].tok, &w[3].tok)
            {
                if n == "parse" || n == "parse_base" {
                    self.parse_on.insert(t.clone());
                }
            }
        }
        let mut ast = parse(toks, self.diags);
        if key.starts_with("std.") {
            second_forms(&mut ast);
        }
        self.modules.push(LoadedModule {
            key: key.clone(),
            c_prefix,
            file,
            ast,
            imports: Vec::new(),
        });
        let id = self.modules.len() - 1;
        self.by_key.insert(key, id);
        id
    }

    /// Whether a module calls `parse` on a number type, primitive or with a
    /// range, which `std.text` provides (Chapter 16).
    fn wants_text(&self) -> bool {
        self.parse_on.iter().any(|t| {
            matches!(crate::types::Ty::from_primitive(t), Some(ty) if !ty.is_slice())
                || self.modules.iter().any(|m| {
                    m.ast
                        .items
                        .iter()
                        .any(|i| matches!(i, crate::ast::Item::Range(r) if r.name == *t))
                })
        })
    }

    fn resolve_imports(&mut self, id: usize) {
        let imports = self.modules[id].ast.imports.clone();
        let mut resolved = Vec::new();
        for imp in imports {
            let alias = imp.path.last().cloned().unwrap_or_default();
            if resolved
                .iter()
                .any(|(a, _, _): &(String, Target, Span)| *a == alias)
            {
                self.diags.push(Diagnostic::new(
                    "E0102",
                    imp.span,
                    format!("the name `{alias}` is imported twice"),
                ));
                continue;
            }
            if imp.path == ["std", "io"] {
                resolved.push((alias, Target::StdIo, imp.span));
                continue;
            }
            if imp.path == ["std", "fs"] {
                resolved.push((alias, Target::StdFs, imp.span));
                continue;
            }
            let key = imp.path.join(".");
            if let Some(&m) = self.by_key.get(&key) {
                resolved.push((alias, Target::Module(m), imp.span));
                continue;
            }
            if let [first, name] = imp.path.as_slice() {
                if let Some((_, text)) = STD_MODULES
                    .iter()
                    .find(|(m, _)| first == "std" && m == name)
                {
                    let display = format!("std/{name}.grz");
                    let m = self.add(key, format!("grz_{name}"), display, text.to_string());
                    resolved.push((alias, Target::Module(m), imp.span));
                    continue;
                }
            }
            match self.find_file(&imp.path) {
                Some(path) => match std::fs::read_to_string(&path) {
                    Ok(text) => {
                        let display = path.display().to_string();
                        let m = self.add(key, imp.path.join("_"), display, text);
                        resolved.push((alias, Target::Module(m), imp.span));
                    }
                    Err(e) => self.diags.push(Diagnostic::new(
                        "E0301",
                        imp.span,
                        format!("cannot read module `{}`: {e}", imp.path.join(".")),
                    )),
                },
                None => self.diags.push(
                    Diagnostic::new(
                        "E0301",
                        imp.span,
                        format!("module `{}` not found", imp.path.join(".")),
                    )
                    .label(format!(
                        "looked for `{}.grz` next to the entry file",
                        imp.path.join("/")
                    )),
                ),
            }
        }
        self.modules[id].imports = resolved;
    }

    /// `a.b` is `a/b.grz`; a module name with underscores may be a file name
    /// with hyphens (`unit_square` is `unit-square.grz`).
    fn find_file(&self, path: &[String]) -> Option<PathBuf> {
        let mut dir = self.root.clone();
        for seg in &path[..path.len() - 1] {
            dir.push(seg);
        }
        let last = &path[path.len() - 1];
        for name in [last.replace('_', "-"), last.clone()] {
            let candidate = dir.join(format!("{name}.grz"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }
}
