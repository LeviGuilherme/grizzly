//! Packages and their dependencies (`specs/019-packages/research.md` R2 to
//! R5): finds the package of a folder, resolves the dependencies its project
//! file declares, transitively, into a graph the loader reads, and keeps
//! `grizzly.lock`. Nothing here reads Grizzly code.

use std::collections::{BTreeMap, HashMap};
use std::path::{Component, Path, PathBuf};

use crate::diag::{Diagnostic, Diags};
use crate::git::{self, GitError, TreeError};
use crate::project::{self, PackageOption, Project, Req, Source, Version, LOCK_FILE, PROJECT_FILE};
use crate::span::{SourceMap, Span};
use crate::target::Target;
use crate::toml::{self, Kind};

/// One package of a build.
#[derive(Debug)]
pub struct Package {
    /// The name in its project file; empty for a root package that has none.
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
    /// What the lock records for it; none for the root package.
    pub locked: Option<Locked>,
    /// Where a project file asks for it first; none for the root package.
    pub asked: Option<Span>,
    /// Its options, with the values of this build (Chapter 32).
    pub options: Vec<PackageOption>,
    /// The first requirement that chose its version, for a later one that
    /// asks for another (`E0308`).
    pub chosen_by: Option<(Span, Req)>,
}

impl Package {
    /// The name `import` uses: hyphens become underscores, as in the name of
    /// a file.
    pub fn module(&self) -> String {
        project::module_name(&self.name)
    }
}

/// The packages of a build; the first is the one being built.
#[derive(Debug, Default)]
pub struct Graph {
    pub packages: Vec<Package>,
    /// What the program is compiled for: `--target`, or the one of the
    /// project file.
    pub target: Target,
    /// The project files read: a compilation starts from them, so what they
    /// declare has a place there too.
    pub files: SourceMap,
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
                locked: None,
                asked: None,
                options: Vec::new(),
                chosen_by: None,
            }],
            target: Target::Host,
            files: SourceMap::default(),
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

/// How a resolution treats the lock and `vendor/`.
#[derive(Debug, Default, Clone)]
pub struct Options {
    /// `grizzly update`: the Git dependencies whose version is chosen again,
    /// all of them when the list is empty.
    pub update: Option<Vec<String>>,
    /// `grizzly vendor`: the dependencies come from their sources, not from
    /// `vendor/`.
    pub ignore_vendor: bool,
}

/// Reads the package at `root` and every package it depends on. Errors of the
/// project files, of the lock and of the dependencies go to `diags`.
pub fn resolve(
    root: &Path,
    opts: &Options,
    sources: &mut SourceMap,
    diags: &mut Diags,
) -> Result<Graph, String> {
    let root = normalize(root);
    let display = root.join(PROJECT_FILE).display().to_string();
    let Some(project) = project::read(&root, display, sources, diags)? else {
        return Ok(Graph::plain(&root));
    };
    // The lock of a package for another version of Grizzly may be another too.
    let another = diags.list.iter().any(|d| d.code == "E0310");
    let lock = match another {
        true => None,
        false => read_lock(&root, sources, diags)?,
    };
    let (lock, lock_spans) = lock.unwrap_or_default();
    if !diags.is_empty() {
        let mut g = Graph::default();
        g.packages.push(Package {
            name: project.name.clone(),
            src: root.join("src"),
            root,
            project: Some(project),
            deps: Vec::new(),
            locked: None,
            asked: None,
            options: Vec::new(),
            chosen_by: None,
        });
        return Ok(g);
    }
    let mirror = project.mirror.clone();
    let vendor = Some(root.join("vendor")).filter(|v| v.is_dir() && !opts.ignore_vendor);
    let mut graph = Graph {
        target: project.target,
        ..Graph::default()
    };
    graph.packages.push(Package {
        name: project.name.clone(),
        src: root.join("src"),
        root: root.clone(),
        options: project.options.clone(),
        asked: None,
        project: Some(project),
        deps: Vec::new(),
        locked: None,
        chosen_by: None,
    });
    let mut r = Resolver {
        graph,
        sources,
        diags,
        stack: vec![0],
        lock,
        lock_spans,
        opts: opts.clone(),
        mirror,
        vendor,
        cache: git::cache_dir(),
    };
    r.dependencies(0)?;
    let mut graph = r.graph;
    name_targets(&mut graph, diags);
    choose_options(&mut graph, sources, diags);
    graph.files = sources.clone();
    Ok(graph)
}

/// The targets that are dependencies: the chips that they describe.
fn name_targets(graph: &mut Graph, diags: &mut Diags) {
    for k in 0..graph.packages.len() {
        let named = match &mut graph.packages[k].project {
            Some(p) => std::mem::take(&mut p.named),
            None => continue,
        };
        for (place, name, span) in named {
            let module = project::module_name(&name);
            let deps = &graph.packages[k].deps;
            // One that was not found has its own error.
            let Some((_, d)) = deps.iter().find(|(n, _)| *n == module) else {
                continue;
            };
            let chip = graph.packages[*d].project.as_ref().and_then(|p| p.chip);
            let Some((chip, _)) = chip else {
                diags.push(
                    project::no_target(&name, span).label("no `[target]` in its grizzly.toml"),
                );
                continue;
            };
            let Some(p) = &mut graph.packages[k].project else {
                continue;
            };
            match place {
                Some(at) => p.targets.insert(at.min(p.targets.len()), chip),
                None => p.target = chip,
            }
            if let Some(first) = p.targets.first() {
                p.target = *first;
            }
        }
    }
    if let Some(p) = &graph.packages[0].project {
        graph.target = p.target;
    }
}

/// `E0904`: a name that is not of an option of the package.
pub fn no_option(options: &[PackageOption], name: &str, span: Span) -> Diagnostic {
    let d = Diagnostic::new(
        "E0904",
        span,
        format!("this package has no option named `{name}`"),
    )
    .label("not declared under `[options]` in grizzly.toml");
    let names = || options.iter().map(|o| o.name.as_str());
    // `buffer` for `buffer_size` is a slip as common as a wrong letter.
    let near = crate::diag::closest(name, names())
        .or_else(|| names().find(|n| n.starts_with(name) || name.starts_with(n)));
    match near {
        Some(c) => d.help(format!("there is an option named `{c}`")),
        None => d,
    }
}

/// Gives each package the values that the others ask for in their
/// `[dependencies]`. A program has one copy of each package, so two values
/// for one option are `E0306`, unless the program itself gives one.
fn choose_options(graph: &mut Graph, sources: &SourceMap, diags: &mut Diags) {
    // The package and the option, and who asked for the value.
    let mut chosen: HashMap<(usize, usize), (usize, PackageOption)> = HashMap::new();
    for (from, package) in graph.packages.iter().enumerate() {
        for dep in package.project.iter().flat_map(|p| &p.deps) {
            let name = project::module_name(&dep.name);
            let Some((_, to)) = package.deps.iter().find(|(n, _)| *n == name) else {
                continue;
            };
            let options = &graph.packages[*to].options;
            for asked in &dep.options {
                let Some(k) = options.iter().position(|o| o.name == asked.name) else {
                    diags.push(
                        no_option(options, &asked.name, asked.span)
                            .label(format!("`{}` does not declare it", dep.name)),
                    );
                    continue;
                };
                if !options[k].value.same_type(&asked.value) {
                    let msg = format!(
                        "the option `{}` of `{}` is {}, and this is {}",
                        asked.name,
                        dep.name,
                        options[k].value.what(),
                        asked.value.what()
                    );
                    diags.push(Diagnostic::new("E0306", asked.value_span, msg));
                    continue;
                }
                let first = chosen
                    .entry((*to, k))
                    .or_insert_with(|| (from, asked.clone()));
                if first.0 != 0 && first.1.value != asked.value {
                    let at = first.1.value_span;
                    let (line, _) = sources.line_col(at.file, at.lo);
                    let file = &sources.file(at.file).display;
                    diags.push(
                        Diagnostic::new(
                            "E0306",
                            asked.value_span,
                            format!(
                                "two packages ask for different values of the option `{}` of `{}`",
                                asked.name, dep.name
                            ),
                        )
                        .label(format!("this one asks for {}", asked.value))
                        .note(format!("{file}:{line} asks for {}", first.1.value))
                        .help(format!(
                            "a program has one copy of `{0}`: put `{0}` in the `[dependencies]` of the program, with the value to use",
                            dep.name
                        )),
                    );
                }
            }
        }
    }
    for ((package, option), (_, asked)) in chosen {
        graph.packages[package].options[option].value = asked.value;
    }
}

impl Graph {
    /// The target with a name: one of the compiler's, or a package that
    /// describes a chip, this one or a dependency of its own.
    pub fn target_named(&self, name: &str) -> Option<Target> {
        let module = project::module_name(name);
        let root = &self.packages[0];
        let deps = root.deps.iter().filter(|(n, _)| *n == module);
        let own = (root.name == name).then_some(root);
        let all = own.into_iter().chain(deps.map(|(_, d)| &self.packages[*d]));
        let chips = all.filter_map(|p| p.project.as_ref()?.chip);
        Target::from_name(name).or_else(|| chips.map(|(t, _)| t).next())
    }

    /// The package that describes the target, and where it does.
    pub fn describes(&self) -> Option<(usize, Span)> {
        self.target.described()?;
        let mut all = self.packages.iter().enumerate();
        all.find_map(|(k, p)| {
            let (t, at) = p.project.as_ref()?.chip?;
            (t == self.target).then_some((k, at))
        })
    }

    /// `E0307` for each dependency that lists its targets without the one of
    /// the program (Chapter 31).
    pub fn check_targets(&self, diags: &mut Diags) {
        for p in &self.packages[1..] {
            let mut targets = p.project.as_ref().map_or(&[][..], |p| &p.targets);
            // What describes a chip is made for it.
            let own = p.project.as_ref().and_then(|p| p.chip).map(|(t, _)| t);
            if targets.is_empty() {
                targets = own.as_slice();
            }
            let Some(asked) = p.asked.filter(|_| !targets.is_empty()) else {
                continue;
            };
            if !targets.contains(&self.target) {
                let names: Vec<String> =
                    targets.iter().map(|t| format!("`{}`", t.name())).collect();
                diags.push(
                    Diagnostic::new(
                        "E0307",
                        asked,
                        format!(
                            "`{}` is not made for the target `{}`",
                            p.name,
                            self.target.name()
                        ),
                    )
                    .note(format!("its `targets` are {}", names.join(", "))),
                );
            }
        }
    }

    /// Gives an option of the package being built the value written in a
    /// command. The error is what is wrong with it.
    pub fn set_option(&mut self, name: &str, text: &str) -> Result<(), String> {
        let options = &mut self.packages[0].options;
        let Some(o) = options.iter_mut().find(|o| o.name == name) else {
            let names: Vec<String> = options.iter().map(|o| format!("`{}`", o.name)).collect();
            return Err(match names.is_empty() {
                true => format!(
                    "this package has no option named `{name}`: its grizzly.toml declares none"
                ),
                false => format!(
                    "this package has no option named `{name}`: it has {}",
                    names.join(", ")
                ),
            });
        };
        o.value = o
            .value
            .read(text)
            .ok_or_else(|| format!("the option `{name}` is {}, not `{text}`", o.value.what()))?;
        Ok(())
    }

    /// The values of every option, for what tells one build from another.
    pub fn options_text(&self) -> String {
        let all = self.packages.iter().enumerate();
        all.flat_map(|(i, p)| {
            p.options
                .iter()
                .map(move |o| format!("{i}.{}={}", o.name, o.value))
        })
        .collect::<Vec<_>>()
        .join(",")
    }
}

struct Resolver<'a> {
    graph: Graph,
    sources: &'a mut SourceMap,
    diags: &'a mut Diags,
    /// The packages being resolved, the one that depends on the next first.
    stack: Vec<usize>,
    lock: BTreeMap<String, Locked>,
    lock_spans: HashMap<String, Span>,
    opts: Options,
    /// The root package's `[mirror] url`.
    mirror: Option<String>,
    /// The root package's `vendor/`, when the build uses it.
    vendor: Option<PathBuf>,
    cache: PathBuf,
}

fn same_folder(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Where a dependency's files are and what the lock says of them.
struct Found {
    root: PathBuf,
    locked: Locked,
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
                let name = project::module_name(&dep.name);
                self.graph.packages[id].deps.push((name, found));
            }
        }
        Ok(())
    }

    /// Where a line of a file is, for a note.
    fn place(&self, span: Span) -> String {
        let (line, _) = self.sources.line_col(span.file, span.lo);
        format!("{}:{line}", self.sources.file(span.file).display)
    }

    /// The package a dependency names, read the first time it is reached.
    fn dependency(&mut self, from: usize, dep: &project::Dep) -> Result<Option<usize>, String> {
        let from_git = self.graph.packages[from]
            .locked
            .as_ref()
            .is_some_and(|l| l.source.starts_with("git:"));
        let found = match &dep.source {
            Source::Path(_) if from_git => {
                self.error(
                    dep.span,
                    format!("`{}` comes from a folder, and a package from Git cannot depend on a folder", dep.name),
                );
                return Ok(None);
            }
            Source::Path(p) => {
                let base = self.graph.packages[from].root.clone();
                let root = normalize(&base.join(p.replace('\\', "/")));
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
                    return Ok(self.again(i, dep));
                }
                Found {
                    root,
                    locked: Locked {
                        source: String::new(),
                        version: Version {
                            major: 0,
                            minor: 0,
                            patch: 0,
                        },
                        commit: None,
                        hash: None,
                    },
                }
            }
            Source::Git { url, req } => {
                let source = format!("git:{url}");
                if let Some(i) = self
                    .graph
                    .packages
                    .iter()
                    .position(|p| p.locked.as_ref().is_some_and(|l| l.source == source))
                {
                    let v = self.graph.packages[i].locked.as_ref().map(|l| l.version);
                    if let (Some(r), Some(v)) = (req, v) {
                        if !r.accepts(v) {
                            let mut d = Diagnostic::new(
                                "E0308",
                                dep.span,
                                format!(
                                    "`{}` {r} cannot be used: the build already has `{}` {v}",
                                    dep.name, dep.name
                                ),
                            );
                            if let Some((at, other)) = self.graph.packages[i].chosen_by {
                                d = d.note(format!(
                                    "{} asks for `{}` {other}",
                                    self.place(at),
                                    dep.name
                                ));
                            }
                            self.diags.push(d);
                            return Ok(None);
                        }
                    }
                    return Ok(self.again(i, dep));
                }
                match self.git_dependency(dep, url, *req) {
                    Some(f) => f,
                    None => return Ok(None),
                }
            }
        };
        let root = found.root;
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
        let module = project::module_name(&dep.name);
        if let Some(other) = self.graph.packages.iter().find(|p| p.module() == module) {
            let msg = format!(
                "two packages are called `{module}`: `{}` and `{}`; a build has one package of each name",
                other.root.display(),
                root.display()
            );
            self.error(dep.span, msg);
            return Ok(None);
        }
        let mut locked = found.locked;
        if locked.source.is_empty() {
            locked.source = format!("path:{}", self.folder_source(&root));
            locked.version = project.version;
        }
        let chosen_by = match &dep.source {
            Source::Git { req: Some(r), .. } => Some((dep.span, *r)),
            _ => None,
        };
        self.graph.packages.push(Package {
            name: project.name.clone(),
            root,
            src,
            options: project.options.clone(),
            asked: Some(dep.span),
            project: Some(project),
            deps: Vec::new(),
            locked: Some(locked),
            chosen_by,
        });
        let id = self.graph.packages.len() - 1;
        self.stack.push(id);
        self.dependencies(id)?;
        self.stack.pop();
        Ok(Some(id))
    }

    /// A package reached a second time: the same one, unless it closes a
    /// circle.
    fn again(&mut self, i: usize, dep: &project::Dep) -> Option<usize> {
        if self.stack.contains(&i) {
            let start = self.stack.iter().position(|s| *s == i).unwrap_or(0);
            let names: Vec<String> = self.stack[start..]
                .iter()
                .map(|s| self.graph.packages[*s].name.clone())
                .chain(std::iter::once(self.graph.packages[i].name.clone()))
                .collect();
            self.error(
                dep.span,
                format!("the packages depend on each other: {}", names.join(" -> ")),
            );
            return None;
        }
        Some(i)
    }

    /// The folder of a package, from the root package's folder.
    fn folder_source(&self, root: &Path) -> String {
        let base = &self.graph.root().root;
        relative(base, root)
            .unwrap_or_else(|| {
                root.canonicalize()
                    .unwrap_or_else(|_| root.to_path_buf())
                    .display()
                    .to_string()
            })
            .replace('\\', "/")
    }

    fn git_error(&mut self, dep: &project::Dep, url: &str, e: GitError) {
        let msg = match e {
            GitError::Missing => format!(
                "`{}` comes from Git, and there is no `git` on the PATH: install Git, or use `grizzly vendor` on a machine that has it",
                dep.name
            ),
            GitError::Failed(why) => format!("cannot fetch `{url}` for `{}`: {why}", dep.name),
        };
        self.error(dep.span, msg);
    }

    /// The lock's entry for a dependency, when the build keeps it: the same
    /// source, a version the requirement accepts, and no `update` of it.
    fn kept(&self, dep: &project::Dep, source: &str, req: Option<Req>) -> Option<Locked> {
        let l = self.lock.get(&dep.name)?;
        let updating = self
            .opts
            .update
            .as_ref()
            .is_some_and(|names| names.is_empty() || names.contains(&dep.name));
        (l.source == source
            && !updating
            && req.is_none_or(|r| r.accepts(l.version))
            && l.commit.is_some())
        .then(|| l.clone())
    }

    fn hash_error(&mut self, dep: &project::Dep, from: &str) {
        let span = self.lock_spans.get(&dep.name).copied().unwrap_or(dep.span);
        self.diags.push(
            Diagnostic::new(
                "E0309",
                span,
                format!(
                    "the files of `{}` from {from} are not the ones `{LOCK_FILE}` records",
                    dep.name
                ),
            )
            .label("the hash differs"),
        );
    }

    /// The hash of a dependency's files, or the error that says why it has
    /// none.
    fn hash(&mut self, dep: &project::Dep, from: &str, root: &Path) -> Option<String> {
        let (msg, label) = match git::hash_tree(root) {
            Ok(h) => return Some(h),
            Err(TreeError::LinkOut(link)) => (
                format!(
                    "`{}` from {from} has the link `{link}` to a file outside the package",
                    dep.name
                ),
                "no hash covers what the link leads to",
            ),
            Err(TreeError::Failed(e)) => (
                format!("cannot read the files of `{}` from {from}: {e}", dep.name),
                "no hash without them",
            ),
        };
        let span = self.lock_spans.get(&dep.name).copied().unwrap_or(dep.span);
        self.diags
            .push(Diagnostic::new("E0309", span, msg).label(label));
        None
    }

    /// A Git dependency: from `vendor/`, from the cache, or fetched.
    fn git_dependency(&mut self, dep: &project::Dep, url: &str, req: Option<Req>) -> Option<Found> {
        let source = format!("git:{url}");
        let kept = self.kept(dep, &source, req);
        if let Some(vendor) = self.vendor.clone() {
            let root = vendor.join(&dep.name);
            let Some(locked) = kept.filter(|_| root.is_dir()) else {
                self.error(
                    dep.span,
                    format!(
                        "`{}` is not in `vendor`: run `grizzly vendor` again",
                        dep.name
                    ),
                );
                return None;
            };
            let hash = self.hash(dep, "`vendor`", &root)?;
            if Some(hash) != locked.hash {
                self.hash_error(dep, "`vendor`");
                return None;
            }
            return Some(Found { root, locked });
        }
        let repo = git::repo_dir(&self.cache, url);
        let locked = match kept {
            Some(l) => l,
            None => self.choose(dep, url, req, &repo)?,
        };
        let commit = locked.commit.clone().unwrap_or_default();
        let short: String = commit.chars().take(12).collect();
        let root = self
            .cache
            .join("src")
            .join(format!("{}-{}-{short}", dep.name, locked.version));
        if !root.is_dir() {
            if !git::has_commit(&repo, &commit) {
                let fetched = git::fetch(&repo, url);
                let fetched = match (fetched, self.mirror.clone()) {
                    (Ok(()), _) => Ok(()),
                    (Err(GitError::Missing), _) => Err(GitError::Missing),
                    (Err(e), Some(m)) => {
                        git::fetch(&repo, &mirror_url(&m, &dep.name)).map_err(|_| e)
                    }
                    (Err(e), None) => Err(e),
                };
                if let Err(e) = fetched {
                    self.git_error(dep, url, e);
                    return None;
                }
                if !git::has_commit(&repo, &commit) {
                    let span = self.lock_spans.get(&dep.name).copied().unwrap_or(dep.span);
                    self.diags.push(Diagnostic::new(
                        "E0309",
                        span,
                        format!(
                            "the commit `{short}` that `{LOCK_FILE}` records for `{}` is not in its repository or its mirror",
                            dep.name
                        ),
                    ));
                    return None;
                }
            }
            if let Err(e) = git::extract(&repo, &commit, &root) {
                self.git_error(dep, url, e);
                return None;
            }
        }
        let hash = self.hash(dep, &format!("`{url}`"), &root)?;
        match &locked.hash {
            Some(h) if *h != hash => {
                self.hash_error(dep, &format!("`{url}`"));
                None
            }
            Some(_) => Some(Found { root, locked }),
            None => Some(Found {
                root,
                locked: Locked {
                    hash: Some(hash),
                    ..locked
                },
            }),
        }
    }

    /// Chooses the newest version the requirement accepts, from the tags of
    /// the repository itself: a mirror is never asked for a version the lock
    /// does not have.
    fn choose(
        &mut self,
        dep: &project::Dep,
        url: &str,
        req: Option<Req>,
        repo: &Path,
    ) -> Option<Locked> {
        if let Err(e) = git::fetch(repo, url) {
            let e = match (e, &self.mirror) {
                (GitError::Failed(why), Some(_)) => GitError::Failed(format!(
                    "{why}; a mirror only serves versions that `{LOCK_FILE}` records"
                )),
                (e, _) => e,
            };
            self.git_error(dep, url, e);
            return None;
        }
        let versions = match git::versions(repo) {
            Ok(v) => v,
            Err(e) => {
                self.git_error(dep, url, e);
                return None;
            }
        };
        let pick = versions
            .iter()
            .rev()
            .find(|(v, _)| req.is_none_or(|r| r.accepts(*v)));
        let Some((version, commit)) = pick else {
            let have: Vec<String> = versions.iter().map(|(v, _)| format!("v{v}")).collect();
            let wanted = req.map_or("a version".to_string(), |r| format!("`{r}`"));
            let have = if have.is_empty() {
                "it has no tag `vX.Y.Z`".to_string()
            } else {
                format!("it has {}", have.join(", "))
            };
            self.diags.push(Diagnostic::new(
                "E0308",
                dep.span,
                format!("no tag of `{url}` is {wanted} of `{}`: {have}", dep.name),
            ));
            return None;
        };
        Some(Locked {
            source: format!("git:{url}"),
            version: *version,
            commit: Some(commit.clone()),
            hash: None,
        })
    }
}

/// Where a mirror keeps a dependency: `<url>/<name>.git`.
pub fn mirror_url(mirror: &str, name: &str) -> String {
    format!("{}/{name}.git", mirror.trim_end_matches('/'))
}

/// One entry of `grizzly.lock`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locked {
    /// `path:<folder from the root package>` or `git:<url>`.
    pub source: String,
    pub version: Version,
    /// For Git: the commit of the version's tag.
    pub commit: Option<String>,
    /// For Git: the hash of the files (`sha256:<hex>`).
    pub hash: Option<String>,
}

/// What the lock of `graph` says: every package but the root, by name.
pub fn lock_of(graph: &Graph) -> BTreeMap<String, Locked> {
    graph.packages[1..]
        .iter()
        .filter_map(|p| Some((p.name.clone(), p.locked.clone()?)))
        .collect()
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
        if let Some(c) = &l.commit {
            out += &format!("commit = {}\n", toml::quote(c));
        }
        if let Some(h) = &l.hash {
            out += &format!("hash = {}\n", toml::quote(h));
        }
    }
    out
}

/// Reads `grizzly.lock` in `root`, when there is one. Its errors are `E0306`
/// at their line: the command never rewrites a lock it cannot read.
/// The lock's entries, and where each one is written.
type Lock = (BTreeMap<String, Locked>, HashMap<String, Span>);

pub fn read_lock(
    root: &Path,
    sources: &mut SourceMap,
    diags: &mut Diags,
) -> Result<Option<Lock>, String> {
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
    let mut spans = HashMap::new();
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
        let (mut source, mut version, mut commit, mut hash) = (None, None, None, None);
        for e in &t.entries {
            match (e.key.as_str(), &e.value.kind) {
                ("source", Kind::Str(s)) => source = Some(s.clone()),
                ("commit", Kind::Str(s)) if git::is_commit(s) => commit = Some(s.clone()),
                ("commit", Kind::Str(s)) => {
                    commit = Some(s.clone());
                    let msg = "not the whole name of a commit, 40 or 64 digits of 0-9 and a-f";
                    bad(diags, e.value.span, msg);
                }
                ("hash", Kind::Str(s)) if s.starts_with("sha256:") => hash = Some(s.clone()),
                ("version", Kind::Str(s)) => match Version::parse(s) {
                    Some(v) => version = Some(v),
                    None => bad(diags, e.value.span, "not a version of three numbers"),
                },
                _ => bad(diags, e.key_span, "not a field of the lock"),
            }
        }
        match (source, version) {
            (Some(source), Some(version)) => {
                if source.starts_with("git:") && (commit.is_none() || hash.is_none()) {
                    bad(diags, t.span, "an entry from Git needs `commit` and `hash`");
                }
                spans.insert(name.clone(), t.span);
                out.insert(
                    name.clone(),
                    Locked {
                        source,
                        version,
                        commit,
                        hash,
                    },
                );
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
    Ok(Some((out, spans)))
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
    let have = read_lock(root, sources, diags)?.map(|(l, _)| l);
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
                commit: None,
                hash: None,
            },
        );
        lock.insert(
            "crc".to_string(),
            Locked {
                source: "git:https://example.com/crc.git".into(),
                version: Version::parse("2.3.1").unwrap(),
                commit: Some("0123456789abcdef0123456789abcdef01234567".into()),
                hash: Some("sha256:00ff".into()),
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
        assert_eq!(back.map(|(l, _)| l), Some(lock));
    }
}
