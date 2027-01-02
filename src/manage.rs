//! The commands that manage a package (Chapters 14 and 34): `new` creates
//! one, `add` and `remove` edit its dependencies, `update` chooses their
//! versions again, and `vendor` copies them into the package; every one
//! keeps `grizzly.lock`.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::deps::{self, Graph, Options};
use crate::diag::Diags;
use crate::git::{self, TreeError};
use crate::project::{self, LOCK_FILE, PROJECT_FILE};
use crate::span::SourceMap;
use crate::toml;

/// Runs `grizzly <command> <args>` and returns the exit code.
pub fn run(command: &str, args: &[String]) -> i32 {
    match command {
        "new" => new(args),
        "add" => add(args),
        "update" => update(args),
        "vendor" => vendor(args),
        _ => remove(args),
    }
}

fn usage(msg: &str) -> i32 {
    errln!("error: {msg}");
    2
}

fn fail(msg: impl std::fmt::Display) -> i32 {
    errln!("error: {msg}");
    1
}

/// `grizzly new <name> [--lib] [--container]`.
fn new(args: &[String]) -> i32 {
    let (mut lib, mut container, mut folder) = (false, false, None);
    for a in args {
        match a.as_str() {
            "--lib" => lib = true,
            "--container" => container = true,
            _ if a.starts_with('-') => return usage(&format!("unexpected argument `{a}`")),
            _ if folder.is_none() => folder = Some(PathBuf::from(a)),
            _ => return usage(&format!("unexpected argument `{a}`")),
        }
    }
    let Some(folder) = folder else {
        return usage("`grizzly new` needs the name of the package");
    };
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    if !project::valid_name(&name) || project::RESERVED.contains(&name.as_str()) {
        return fail(format!(
            "`{name}` cannot be a package name: it has letters, digits and `_`, with hyphens between words, and does not start with a digit"
        ));
    }
    if std::fs::read_dir(&folder).is_ok_and(|mut d| d.next().is_some()) {
        return fail(format!(
            "`{}` already exists and is not empty",
            folder.display()
        ));
    }
    match create(&folder, &name, lib, container) {
        Ok(()) => 0,
        Err(e) => fail(e),
    }
}

/// The files of a new package, as Chapter 14 lists them.
pub fn files(name: &str, lib: bool, container: bool) -> Vec<(String, String)> {
    let mut out = vec![
        (
            PROJECT_FILE.to_string(),
            format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\ngrizzly = \"{}\"\n",
                project::this_grizzly()
            ),
        ),
        (LOCK_FILE.to_string(), deps::lock_text(&Default::default())),
        (".gitignore".to_string(), "/build/\n".to_string()),
    ];
    let run = if lib { "" } else { "grizzly run\n" };
    out.push((
        "README.md".to_string(),
        format!(
            "# {name}\n\nA package of the Grizzly language.\n\n```console\ngrizzly build\n{run}grizzly test\n```\n"
        ),
    ));
    if lib {
        out.push((
            "src/lib.grz".to_string(),
            "pub u32 add(u32 a, u32 b) {\n    return a + b;\n}\n\n@test\nvoid adds() {\n    assert(add(2, 3) == 5);\n}\n"
                .to_string(),
        ));
    } else {
        out.push((
            "src/main.grz".to_string(),
            format!(
                "import std.io;\n\nvoid main() {{\n    io.println(\"Hello from {name}!\");\n}}\n"
            ),
        ));
    }
    out.push((
        "tests/example.grz".to_string(),
        "@test\nvoid example() {\n    assert(1 + 1 == 2);\n}\n".to_string(),
    ));
    if container {
        let version = env!("CARGO_PKG_VERSION");
        out.push((
            ".devcontainer/Dockerfile".to_string(),
            format!(
                "FROM ubuntu:24.04\n\nRUN apt-get update \\\n    && apt-get install -y --no-install-recommends ca-certificates curl git libc6-dev \\\n    && rm -rf /var/lib/apt/lists/*\n\nRUN curl -fsSL https://github.com/LeviGuilherme/grizzly/releases/download/v{version}/install.sh \\\n    | sh -s -- --version v{version} --prefix /opt/grizzly --no-modify-path --with-c-compiler\n\nENV PATH=\"/opt/grizzly/bin:${{PATH}}\"\n"
            ),
        ));
        out.push((
            ".devcontainer/devcontainer.json".to_string(),
            format!(
                "{{\n  \"name\": \"{name}\",\n  \"build\": {{ \"dockerfile\": \"Dockerfile\" }},\n  \"customizations\": {{\n    \"vscode\": {{ \"extensions\": [\"leviguilherme.grizzly\"] }}\n  }}\n}}\n"
            ),
        ));
    }
    out
}

fn create(folder: &Path, name: &str, lib: bool, container: bool) -> Result<(), String> {
    for (path, text) in files(name, lib, container) {
        let p = folder.join(&path);
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("cannot create `{}`: {e}", dir.display()))?;
        }
        std::fs::write(&p, text).map_err(|e| format!("cannot write `{}`: {e}", p.display()))?;
    }
    // A new repository, unless the folder is already inside one.
    let inside = Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(folder)
        .output();
    match inside {
        Err(_) => errln!("warning: `git` was not found; the package has no repository"),
        Ok(o) if o.status.success() => {}
        Ok(_) => {
            let init = Command::new("git")
                .args(["init", "--quiet"])
                .current_dir(folder)
                .status();
            if !init.is_ok_and(|s| s.success()) {
                errln!("warning: `git init` failed; the package has no repository");
            }
        }
    }
    Ok(())
}

/// The package root of the current folder, for `add` and `remove`.
fn here() -> Result<PathBuf, String> {
    let mut dir = PathBuf::new();
    let mut at = std::env::current_dir().map_err(|e| e.to_string())?;
    loop {
        if at.join(PROJECT_FILE).is_file() {
            return Ok(dir);
        }
        if !at.pop() {
            return Err(format!("there is no `{PROJECT_FILE}` here or above"));
        }
        dir.push("..");
    }
}

/// `grizzly add <name> --path <folder>`, `--git <url> [--version <v>]`.
fn add(args: &[String]) -> i32 {
    let (mut name, mut path, mut git, mut version) = (None, None, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let slot = match a.as_str() {
            "--path" => &mut path,
            "--git" => &mut git,
            "--version" => &mut version,
            _ if a.starts_with('-') => return usage(&format!("unexpected argument `{a}`")),
            _ if name.is_none() => {
                name = Some(a.clone());
                continue;
            }
            _ => return usage(&format!("unexpected argument `{a}`")),
        };
        match it.next() {
            Some(v) => *slot = Some(v.clone()),
            None => return usage(&format!("`{a}` needs a value")),
        }
    }
    let Some(name) = name else {
        return usage("`grizzly add` needs the name of the dependency");
    };
    let value = match (path.clone(), git.clone(), version.clone()) {
        (Some(p), None, None) => format!("{{ path = {} }}", toml::quote(&p.replace('\\', "/"))),
        (None, Some(g), None) => format!("{{ git = {} }}", toml::quote(&g)),
        (None, Some(g), Some(v)) => {
            format!(
                "{{ git = {}, version = {} }}",
                toml::quote(&g),
                toml::quote(&v)
            )
        }
        (Some(_), _, Some(_)) => return usage("`--version` goes with `--git`"),
        (Some(_), Some(_), _) => return usage("a dependency comes from `--path` or from `--git`"),
        (None, None, _) => return usage("`grizzly add` needs `--path <folder>` or `--git <url>`"),
    };
    let no_version = git.is_some() && version.is_none();
    let code = edit(|text| project::with_dependency(text, &name, &value).map(Some));
    if code != 0 || !no_version {
        return code;
    }
    // Without `--version`, the project file accepts the version chosen and
    // the ones after it up to the next breaking one.
    let Ok(root) = here() else { return 1 };
    let mut sources = SourceMap::default();
    let mut diags = Diags::default();
    let Ok(Some((lock, _))) = deps::read_lock(&root, &mut sources, &mut diags) else {
        return 0;
    };
    let (Some(l), Some(g)) = (lock.get(&name), git.as_ref()) else {
        return 0;
    };
    let v = format!("{}.{}", l.version.major, l.version.minor);
    let value = format!(
        "{{ git = {}, version = {} }}",
        toml::quote(g),
        toml::quote(&v)
    );
    let path = root.join(PROJECT_FILE);
    let written = std::fs::read_to_string(&path)
        .map_err(|e| e.to_string())
        .and_then(|t| project::with_dependency(&t, &name, &value))
        .and_then(|t| std::fs::write(&path, t).map_err(|e| e.to_string()));
    match written {
        Ok(()) => 0,
        Err(e) => fail(e),
    }
}

/// `grizzly remove <name>`.
fn remove(args: &[String]) -> i32 {
    let [name] = args else {
        return usage("`grizzly remove` takes the name of one dependency");
    };
    let mut missing = false;
    let code = edit(|text| {
        let r = project::without_dependency(text, name)?;
        missing = r.is_none();
        Ok(r)
    });
    if missing {
        return fail(format!("`{PROJECT_FILE}` has no dependency `{name}`"));
    }
    code
}

/// Resolves the package at `root` and writes its lock; the diagnostics are
/// written, and the exit code returned, when it does not resolve.
fn resolve_and_lock(root: &Path, opts: &Options) -> Result<Graph, i32> {
    let mut sources = SourceMap::default();
    let mut diags = Diags::default();
    let result = deps::resolve(root, opts, &mut sources, &mut diags).and_then(|g| {
        if diags.is_empty() {
            deps::update_lock(&g, &mut sources, &mut diags)?;
        }
        Ok(g)
    });
    match result {
        Ok(g) if diags.is_empty() => Ok(g),
        Ok(_) => {
            err!("{}", diags.render(&sources));
            Err(1)
        }
        Err(e) => {
            err!("{}", diags.render(&sources));
            errln!("error: {e}");
            Err(1)
        }
    }
}

/// Changes the project file, resolves the dependencies again and writes the
/// lock; when they do not resolve, the project file is put back as it was.
fn edit(change: impl FnOnce(&str) -> Result<Option<String>, String>) -> i32 {
    let root = match here() {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    let path = root.join(PROJECT_FILE);
    let before = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => return fail(format!("cannot read `{}`: {e}", path.display())),
    };
    let after = match change(&before) {
        Ok(Some(t)) => t,
        Ok(None) => return 1,
        Err(e) => return fail(e),
    };
    if let Err(e) = std::fs::write(&path, &after) {
        return fail(format!("cannot write `{}`: {e}", path.display()));
    }
    if resolve_and_lock(&root, &Options::default()).is_err() {
        let _ = std::fs::write(&path, &before);
        errln!("error: `{PROJECT_FILE}` was left as it was");
        return 1;
    }
    0
}

/// `grizzly update [name...]`: the newest versions the project file
/// accepts, for every Git dependency or for those named.
fn update(args: &[String]) -> i32 {
    if let Some(a) = args.iter().find(|a| a.starts_with('-')) {
        return usage(&format!("unexpected argument `{a}`"));
    }
    let root = match here() {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    let opts = Options {
        update: Some(args.to_vec()),
        ..Options::default()
    };
    match resolve_and_lock(&root, &opts) {
        Ok(g) => {
            for name in args {
                if !g.packages.iter().skip(1).any(|p| &p.name == name) {
                    return fail(format!("the package has no dependency `{name}`"));
                }
            }
            0
        }
        Err(code) => code,
    }
}

/// `grizzly vendor`: every Git dependency, at its locked version, copied
/// into `vendor/<name>`, so the build needs neither the network nor Git.
/// Folder dependencies are already on the machine and stay where they are.
fn vendor(args: &[String]) -> i32 {
    if let Some(a) = args.first() {
        return usage(&format!("unexpected argument `{a}`"));
    }
    let root = match here() {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    let opts = Options {
        ignore_vendor: true,
        ..Options::default()
    };
    let graph = match resolve_and_lock(&root, &opts) {
        Ok(g) => g,
        Err(code) => return code,
    };
    let dir = root.join("vendor");
    let _ = std::fs::remove_dir_all(&dir);
    for p in &graph.packages[1..] {
        let from_git = p
            .locked
            .as_ref()
            .is_some_and(|l| l.source.starts_with("git:"));
        if !from_git {
            continue;
        }
        if let Err(e) = git::copy_tree(&p.root, &dir.join(&p.name)) {
            let e = match e {
                TreeError::LinkOut(link) => format!("the link `{link}` leaves the package"),
                TreeError::Failed(e) => e.to_string(),
            };
            return fail(format!("cannot copy `{}` into `vendor`: {e}", p.name));
        }
    }
    0
}
