//! Packages and their dependencies (`specs/019-packages/research.md` R2 to
//! R5): finds the package of a folder, resolves the dependencies its project
//! file declares, transitively, into a graph the loader reads, and keeps
//! `grizzly.lock`. Nothing here reads Grizzly code.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use crate::diag::{Diagnostic, Diags};
use crate::project::{self, Project, Source, Version, LOCK_FILE, PROJECT_FILE};
use crate::span::{SourceMap, Span};
use crate::toml::{self, Kind};

/// One package of a build.
#[derive(Debug)]
pub struct Package {
    /// The name `import` uses; for the root package, its own name, or empty
    /// when it has no project file.
    pub name: String,
    /// The folder, as messages name it: the path the command was given,
    /// joined with the paths of the project files, without `.` and `..`.
    pub root: PathBuf,
    /// Where the modules are: `src/` with a project file, the folder itself
    /// without one.
    pub src: PathBuf,
    pub project: Option<Project>,
    /// The dependencies by their name in `import`, and their package.
    pub deps: Vec<(String, usize)>,
}

/// The packages of a build; the first is the one being built.
#[derive(Debug, Default)]
pub struct Graph {
    pub packages: Vec<Package>,
}

impl Graph {
    /// A folder without a project file, or the folder of a program of one
    /// file: one package, as before packages (FR-013).
    pub fn plain(root: &Path) -> Graph {
        Graph {
            packages: vec![Package {
                name: String::new(),
                root: root.to_path_buf(),
                src: root.to_path_buf(),
                project: None,
                deps: Vec::new(),
            }],
        }
    }

    pub fn root(&self) -> &Package {
        &self.packages[0]
    }

    /// The package's own entry file: `src/main.grz`, or `src/lib.grz` for a
    /// library.
    pub fn entry(&self) -> (PathBuf, bool) {
        let src = &self.root().src;
        let main = src.join("main.grz");
        if self.root().project.is_some() && !main.is_file() && src.join("lib.grz").is_file() {
            (src.join("lib.grz"), true)
        } else {
            (main, false)
        }
    }
}

/// `a/./b/../c` is `a/c`; a `..` that has nothing to go back over stays.
pub fn normalize(p: &Path) -> PathBuf {
    let mut out: Vec<Component> = Vec::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => match out.last() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => out.push(c),
            },
            c => out.push(c),
        }
    }
    out.iter().collect()
}

/// The path from the folder `from` to `to`, both as [`normalize`] leaves
/// them, with `/` between the parts; `None` when there is no such path
/// without knowing the folders' names.
pub fn relative(from: &Path, to: &Path) -> Option<String> {
    let a: Vec<Component> = from.components().collect();
    let b: Vec<Component> = to.components().collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if a[common..]
        .iter()
        .any(|c| !matches!(c, Component::Normal(_)))
    {
        return None;
    }
    let mut parts: Vec<String> = vec!["..".to_string(); a.len() - common];
    parts.extend(
        b[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().to_string()),
    );
    Some(if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    })
}

/// Reads the package at `root` and every package it depends on. Errors of the
/// project files and of the dependencies go to `diags`.
pub fn resolve(root: &Path, sources: &mut SourceMap, diags: &mut Diags) -> Result<Graph, String> {
    let root = normalize(root);
    let display = root.join(PROJECT_FILE).display().to_string();
    let Some(project) = project::read(&root, display, sources, diags)? else {
        return Ok(Graph::plain(&root));
    };
    let mut graph = Graph::default();
    graph.packages.push(Package {
        name: project.name.clone(),
        src: root.join("src"),
        root: root.clone(),
        project: Some(project),
        deps: Vec::new(),
    });
    let mut r = Resolver {
        graph,
        sources,
        diags,
        stack: vec![0],
    };
    r.dependencies(0)?;
    Ok(r.graph)
}

struct Resolver<'a> {
    graph: Graph,
    sources: &'a mut SourceMap,
    diags: &'a mut Diags,
    /// The packages being resolved, the one that depends on the next first.
    stack: Vec<usize>,
}

fn same_folder(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

impl Resolver<'_> {
    fn error(&mut self, span: Span, msg: String) {
        self.diags.push(Diagnostic::new("E0307", span, msg));
    }

    fn dependencies(&mut self, id: usize) -> Result<(), String> {
        let deps = self.graph.packages[id]
            .project
            .as_ref()
            .map(|p| p.deps.clone())
            .unwrap_or_default();
        for dep in deps {
            if let Some(found) = self.dependency(id, &dep)? {
                self.graph.packages[id].deps.push((dep.name.clone(), found));
            }
        }
        Ok(())
    }

    /// The package a dependency names, read the first time it is reached.
    fn dependency(&mut self, from: usize, dep: &project::Dep) -> Result<Option<usize>, String> {
        let path = match &dep.source {
            Source::Path(p) => p.clone(),
            Source::Git { .. } => {
                self.error(
                    dep.span,
                    format!(
                        "`{}` comes from Git, which this build of grizzly does not read yet",
                        dep.name
                    ),
                );
                return Ok(None);
            }
        };
        let base = self.graph.packages[from].root.clone();
        let root = normalize(&base.join(path.replace('\\', "/")));
        if same_folder(&root, &base) {
            self.error(dep.span, format!("`{}` is this package itself", dep.name));
            return Ok(None);
        }
        if !root.is_dir() {
            self.error(
                dep.span,
                format!(
                    "the folder `{}` of `{}` does not exist",
                    root.display(),
                    dep.name
                ),
            );
            return Ok(None);
        }
        if let Some(i) = self
            .graph
            .packages
            .iter()
            .position(|p| same_folder(&p.root, &root))
        {
            if self.stack.contains(&i) {
                let names: Vec<String> = self.stack
                    [self.stack.iter().position(|s| *s == i).unwrap_or(0)..]
                    .iter()
                    .map(|s| self.graph.packages[*s].name.clone())
                    .chain(std::iter::once(self.graph.packages[i].name.clone()))
                    .collect();
                self.error(
                    dep.span,
                    format!("the packages depend on each other: {}", names.join(" -> ")),
                );
                return Ok(None);
            }
            return Ok(Some(i));
        }
        let display = root.join(PROJECT_FILE).display().to_string();
        let Some(project) = project::read(&root, display, self.sources, self.diags)? else {
            self.error(
                dep.span,
                format!(
                    "`{}` has no `{PROJECT_FILE}`: a dependency is a package",
                    root.display()
                ),
            );
            return Ok(None);
        };
        if project.name.is_empty() {
            // Its own project file has the error.
            return Ok(None);
        }
        if project.name != dep.name {
            self.error(
                dep.span,
                format!(
                    "the package in `{}` is called `{}`, not `{}`",
                    root.display(),
                    project.name,
                    dep.name
                ),
            );
            return Ok(None);
        }
        let src = root.join("src");
        if !src.join("lib.grz").is_file() {
            let what = if src.join("main.grz").is_file() {
                "is a program; a dependency is a library, with `src/lib.grz`"
            } else {
                "has no `src/lib.grz`"
            };
            self.error(dep.span, format!("`{}` {what}", dep.name));
            return Ok(None);
        }
        if let Some(other) = self.graph.packages.iter().find(|p| p.name == dep.name) {
            let msg = format!(
                "two packages are called `{}`: `{}` and `{}`; a build has one package of each name",
                dep.name,
                other.root.display(),
                root.display()
            );
            self.error(dep.span, msg);
            return Ok(None);
        }
        self.graph.packages.push(Package {
            name: project.name.clone(),
            root,
            src,
            project: Some(project),
            deps: Vec::new(),
        });
        let id = self.graph.packages.len() - 1;
        self.stack.push(id);
        self.dependencies(id)?;
        self.stack.pop();
        Ok(Some(id))
    }
}

/// One entry of `grizzly.lock`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locked {
    /// `path:<folder from the root package>` or `git:<url>`.
    pub source: String,
    pub version: Version,
}

/// What the lock of `graph` says: every package but the root, by name.
pub fn lock_of(graph: &Graph) -> BTreeMap<String, Locked> {
    let root = &graph.root().root;
    let mut out = BTreeMap::new();
    for p in &graph.packages[1..] {
        let Some(project) = &p.project else { continue };
        let folder = relative(root, &p.root)
            .unwrap_or_else(|| {
                p.root
                    .canonicalize()
                    .unwrap_or_else(|_| p.root.clone())
                    .display()
                    .to_string()
            })
            .replace('\\', "/");
        out.insert(
            p.name.clone(),
            Locked {
                source: format!("path:{folder}"),
                version: project.version,
            },
        );
    }
    out
}

/// The text of a lock.
pub fn lock_text(lock: &BTreeMap<String, Locked>) -> String {
    let mut out = String::from("# Written by grizzly. Do not edit.\nversion = 1\n");
    for (name, l) in lock {
        out += &format!(
            "\n[lock.{name}]\nsource = {}\nversion = {}\n",
            toml::quote(&l.source),
            toml::quote(&l.version.to_string())
        );
    }
    out
}

/// Reads `grizzly.lock` in `root`, when there is one. Its errors are `E0306`
/// at their line: the command never rewrites a lock it cannot read.
pub fn read_lock(
    root: &Path,
    sources: &mut SourceMap,
    diags: &mut Diags,
) -> Result<Option<BTreeMap<String, Locked>>, String> {
    let path = root.join(LOCK_FILE);
    if !path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read `{}`: {e}", path.display()))?;
    let file = sources.add(path.display().to_string(), text.clone());
    let before = diags.list.len();
    let doc = toml::parse(file, &text, diags);
    let mut out = BTreeMap::new();
    let bad = |diags: &mut Diags, span: Span, msg: &str| {
        diags.push(Diagnostic::new("E0306", span, msg.to_string()));
    };
    for e in &doc.root {
        if e.key != "version" || e.value.kind != Kind::Int(1) {
            bad(
                diags,
                e.key_span,
                "the lock has `version = 1` and one `[lock.<name>]` per dependency",
            );
        }
    }
    for t in &doc.tables {
        let [first, name] = t.name.as_slice() else {
            bad(diags, t.span, "a table of the lock is `[lock.<name>]`");
            continue;
        };
        if first != "lock" {
            bad(diags, t.span, "a table of the lock is `[lock.<name>]`");
            continue;
        }
        let (mut source, mut version) = (None, None);
        for e in &t.entries {
            match (e.key.as_str(), &e.value.kind) {
                ("source", Kind::Str(s)) => source = Some(s.clone()),
                ("version", Kind::Str(s)) => match Version::parse(s) {
                    Some(v) => version = Some(v),
                    None => bad(diags, e.value.span, "not a version of three numbers"),
                },
                _ => bad(diags, e.key_span, "not a field of the lock"),
            }
        }
        match (source, version) {
            (Some(source), Some(version)) => {
                out.insert(name.clone(), Locked { source, version });
            }
            _ => bad(
                diags,
                t.span,
                "an entry of the lock needs `source` and `version`",
            ),
        }
    }
    if diags.list.len() > before {
        return Ok(None);
    }
    Ok(Some(out))
}

/// Writes the lock of `graph` when it says something else than the one on
/// disk. A package with no dependencies and no lock gets none.
pub fn update_lock(
    graph: &Graph,
    sources: &mut SourceMap,
    diags: &mut Diags,
) -> Result<(), String> {
    let root = &graph.root().root;
    if graph.root().project.is_none() {
        return Ok(());
    }
    let want = lock_of(graph);
    let path = root.join(LOCK_FILE);
    let have = read_lock(root, sources, diags)?;
    if !diags.is_empty() {
        return Ok(());
    }
    match have {
        Some(have) if have == want => Ok(()),
        None if want.is_empty() => Ok(()),
        _ => std::fs::write(&path, lock_text(&want))
            .map_err(|e| format!("cannot write `{}`: {e}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_without_dots() {
        assert_eq!(normalize(Path::new("probe/../ansi")), PathBuf::from("ansi"));
        assert_eq!(normalize(Path::new("./a/./b/..")), PathBuf::from("a"));
        assert_eq!(
            normalize(Path::new("../x/../../y")),
            PathBuf::from("../../y")
        );
        assert_eq!(normalize(Path::new(".")), PathBuf::from(""));
    }

    #[test]
    fn paths_between_folders() {
        let r = |a: &str, b: &str| relative(Path::new(a), Path::new(b));
        assert_eq!(r("probe", "ansi").as_deref(), Some("../ansi"));
        assert_eq!(r("", "../ansi").as_deref(), Some("../ansi"));
        assert_eq!(r("..", "../../ansi").as_deref(), Some("../ansi"));
        assert_eq!(r("a/b", "a/b/vendor/c").as_deref(), Some("vendor/c"));
        assert_eq!(r("../a", "b"), None);
    }

    #[test]
    fn a_lock_reads_back_as_written() {
        let mut lock = BTreeMap::new();
        lock.insert(
            "ansi".to_string(),
            Locked {
                source: "path:../ansi".into(),
                version: Version::parse("0.1.0").unwrap(),
            },
        );
        let dir = std::env::temp_dir().join(format!("grizzly-lock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(LOCK_FILE), lock_text(&lock)).unwrap();
        let mut sources = SourceMap::default();
        let mut diags = Diags::default();
        let back = read_lock(&dir, &mut sources, &mut diags).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(diags.is_empty());
        assert_eq!(back, Some(lock));
    }
}
