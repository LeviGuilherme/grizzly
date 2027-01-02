//! The commands that make and change packages (`specs/019-packages`):
//! `grizzly new`, `add` and `remove`, and a command run without a folder
//! inside a package. Each test works in a folder of its own.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

/// An empty folder for one test, outside any Git repository.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("grizzly-packages-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn grizzly(dir: &Path, args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .current_dir(dir)
        .env("GIT_CEILING_DIRECTORIES", std::env::temp_dir())
        .output()
        .unwrap()
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = grizzly(dir, args);
    assert!(
        out.status.success(),
        "grizzly {args:?} failed:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn has_git() -> bool {
    Command::new("git").arg("--version").output().is_ok()
}

#[test]
fn new_makes_a_program_that_runs_tests_and_builds() {
    let dir = scratch("new");
    ok(&dir, &["new", "ranger"]);
    let pkg = dir.join("ranger");
    for f in [
        ".gitignore",
        "README.md",
        "grizzly.toml",
        "grizzly.lock",
        "src/main.grz",
        "tests/example.grz",
    ] {
        assert!(pkg.join(f).is_file(), "{f} is missing");
    }
    assert!(!pkg.join(".devcontainer").exists());
    if has_git() {
        assert!(pkg.join(".git").is_dir());
    }
    assert_eq!(
        read(&pkg.join("grizzly.toml")),
        format!(
            "[package]\nname = \"ranger\"\nversion = \"0.1.0\"\ngrizzly = \"{}\"\n",
            running(2)
        )
    );
    assert!(read(&pkg.join(".gitignore")).contains("/build/"));
    assert_eq!(ok(&pkg, &["run"]), "Hello from ranger!\n");
    ok(&pkg, &["test"]);
    ok(&pkg, &["build"]);
    let exe = format!("ranger{}", std::env::consts::EXE_SUFFIX);
    assert!(pkg.join("build").join(&exe).is_file());
    // From a folder inside the package, and from outside with its name.
    assert_eq!(ok(&pkg.join("src"), &["run"]), "Hello from ranger!\n");
    assert_eq!(ok(&dir, &["run", "ranger"]), "Hello from ranger!\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The first numbers of the version of this Grizzly.
fn running(numbers: usize) -> String {
    let all: Vec<&str> = env!("CARGO_PKG_VERSION").split('.').collect();
    all[..numbers].join(".")
}

/// Rules 6 to 11 of `specs/034-the-command`: which versions the field takes,
/// and the commands that read it.
#[test]
fn a_package_asks_for_a_version_of_grizzly() {
    let dir = scratch("version");
    ok(&dir, &["new", "ranger"]);
    let pkg = dir.join("ranger");
    let asks = |v: &str| {
        let text =
            format!("[package]\nname = \"ranger\"\nversion = \"0.1.0\"\ngrizzly = \"{v}\"\n");
        std::fs::write(pkg.join("grizzly.toml"), text).unwrap();
    };
    for v in [running(2), running(3)] {
        asks(&v);
        ok(&pkg, &["check"]);
    }
    let n: Vec<u64> = running(3).split('.').map(|n| n.parse().unwrap()).collect();
    let mut others = vec![
        format!("{}.{}.{}", n[0], n[1], n[2] + 1),
        format!("{}.{}", n[0], n[1] + 1),
        format!("{}.0", n[0] + 1),
    ];
    if n[0] == 0 && n[1] > 0 {
        others.push(format!("0.{}", n[1] - 1));
    }
    for v in &others {
        asks(v);
        assert!(says(&grizzly(&pkg, &["check"]), "E0310"), "{v}");
    }
    for v in ["7", "0.7.x", "", "0.7.0.1", "0.07"] {
        asks(v);
        assert!(says(&grizzly(&pkg, &["check"]), "E0306"), "{v}");
    }
    let other = "[package]\nname = \"ranger\"\nversion = \"0.1.0\"\ngrizzly = \"99.1\"\n\n[dependencies]\nansi = { path = \"../ansi\" }\n";
    std::fs::write(pkg.join("grizzly.toml"), other).unwrap();
    // The files of the other version are not read either.
    std::fs::write(pkg.join("grizzly.lock"), "version = 9\n").unwrap();
    let lib = ["add", "crc", "--path", "../crc"];
    for args in [
        &["check"][..],
        &["build"],
        &["run"],
        &["test"],
        &["doc"],
        &["update"],
        &["vendor"],
        &["remove", "ansi"],
        &lib,
    ] {
        let out = grizzly(&pkg, args);
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(!out.status.success(), "{args:?}");
        assert!(!err.contains("E0306"), "{args:?}: {err}");
        assert_eq!(err.matches("error[").count(), 1, "{args:?}: {err}");
        assert!(says(&out, "E0310"), "{args:?}: {err}");
    }
    ok(&pkg, &["fmt", ".", "--check"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_inside_a_repository_makes_no_other() {
    if !has_git() {
        return;
    }
    let dir = scratch("inside");
    assert!(Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(&dir)
        .status()
        .unwrap()
        .success());
    ok(&dir, &["new", "inner"]);
    assert!(dir.join("inner/grizzly.toml").is_file());
    assert!(!dir.join("inner/.git").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_package_with_a_hyphen_is_imported_with_an_underscore() {
    let dir = scratch("hyphen");
    ok(&dir, &["new", "counter-server"]);
    ok(&dir, &["new", "wire-format", "--lib"]);
    let pkg = dir.join("counter-server");
    ok(&pkg, &["add", "wire-format", "--path", "../wire-format"]);
    assert!(read(&pkg.join("grizzly.toml")).contains("wire-format = { path"));
    std::fs::write(
        pkg.join("src/main.grz"),
        "import std.io;\nimport wire_format;\n\nvoid main() {\n    io.println(\"{}\", wire_format.add(2, 3));\n}\n",
    )
    .unwrap();
    assert_eq!(ok(&pkg, &["run"]), "5\n");
    ok(&pkg, &["build"]);
    let exe = format!("counter-server{}", std::env::consts::EXE_SUFFIX);
    assert!(pkg.join("build").join(exe).is_file());
    // A library is known by the same name in its own tests.
    let lib = dir.join("wire-format");
    std::fs::write(
        lib.join("tests/adds.grz"),
        "import wire_format;\n\n@test\nvoid adds() {\n    assert(wire_format.add(1, 1) == 2);\n}\n",
    )
    .unwrap();
    ok(&lib, &["test"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_makes_a_library_and_a_container() {
    let dir = scratch("lib");
    ok(&dir, &["new", "ansi", "--lib", "--container"]);
    let pkg = dir.join("ansi");
    assert!(pkg.join("src/lib.grz").is_file());
    assert!(!pkg.join("src/main.grz").exists());
    let docker = read(&pkg.join(".devcontainer/Dockerfile"));
    assert!(docker.contains("install.sh"));
    assert!(docker.contains(&format!("--version v{}", env!("CARGO_PKG_VERSION"))));
    assert!(read(&pkg.join(".devcontainer/devcontainer.json"))
        .contains("\"dockerfile\": \"Dockerfile\""));
    ok(&pkg, &["build"]);
    assert!(ok(&pkg, &["test"]).contains("ansi.adds ... ok"));
    let run = grizzly(&pkg, &["run"]);
    assert_eq!(run.status.code(), Some(1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_refuses_a_folder_that_is_not_empty_and_a_name_import_cannot_write() {
    let dir = scratch("refuse");
    std::fs::create_dir_all(dir.join("taken")).unwrap();
    std::fs::write(dir.join("taken/notes.txt"), "mine").unwrap();
    assert_eq!(grizzly(&dir, &["new", "taken"]).status.code(), Some(1));
    assert_eq!(read(&dir.join("taken/notes.txt")), "mine");
    assert_eq!(grizzly(&dir, &["new", "my app"]).status.code(), Some(1));
    assert!(!dir.join("my app").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn add_and_remove_edit_the_project_file_and_the_lock() {
    let dir = scratch("add");
    ok(&dir, &["new", "ansi", "--lib"]);
    ok(&dir, &["new", "probe"]);
    let probe = dir.join("probe");
    std::fs::write(
        probe.join("grizzly.toml"),
        "[package]\nname = \"probe\" # the instrument\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    ok(&probe, &["add", "ansi", "--path", "../ansi"]);
    assert_eq!(
        read(&probe.join("grizzly.toml")),
        "[package]\nname = \"probe\" # the instrument\nversion = \"0.1.0\"\n\n[dependencies]\nansi = { path = \"../ansi\" }\n"
    );
    assert!(read(&probe.join("grizzly.lock"))
        .contains("[lock.ansi]\nsource = \"path:../ansi\"\nversion = \"0.1.0\"\n"));
    std::fs::write(
        probe.join("src/main.grz"),
        "import std.io;\nimport ansi;\n\nvoid main() {\n    u32 n = ansi.add(2, 3);\n    io.println(\"{n}\");\n}\n",
    )
    .unwrap();
    assert_eq!(ok(&probe, &["run"]), "5\n");

    // A folder that is not a package is refused, and nothing changes.
    let before = read(&probe.join("grizzly.toml"));
    let bad = grizzly(&probe, &["add", "nope", "--path", "../missing"]);
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("error[E0307]"));
    assert_eq!(read(&probe.join("grizzly.toml")), before);

    ok(&probe, &["remove", "ansi"]);
    assert_eq!(
        read(&probe.join("grizzly.toml")),
        "[package]\nname = \"probe\" # the instrument\nversion = \"0.1.0\"\n\n[dependencies]\n"
    );
    assert!(!read(&probe.join("grizzly.lock")).contains("ansi"));
    let gone = grizzly(&probe, &["run"]);
    assert_eq!(gone.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&gone.stderr).contains("error[E0301]"));
    assert_eq!(grizzly(&probe, &["remove", "ansi"]).status.code(), Some(1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_without_a_project_file_works_as_before() {
    let dir = scratch("plain");
    std::fs::write(
        dir.join("main.grz"),
        "import std.io;\n\nvoid main() {\n    io.println(\"plain\");\n}\n",
    )
    .unwrap();
    assert_eq!(ok(&dir, &["run", "."]), "plain\n");
    assert_eq!(ok(&dir, &["run"]), "plain\n");
    ok(&dir, &["build", "."]);
    assert!(!dir.join("build").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// `file://` and the folder, which `git` reads like any address.
fn url(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    if s.starts_with('/') {
        format!("file://{s}")
    } else {
        format!("file:///{s}")
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(["-c", "init.defaultBranch=main", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A commit of the library `crc` whose `version()` returns `value`, tagged
/// `v<version>`.
fn release(repo: &Path, version: &str, value: u32, annotated: bool) {
    std::fs::create_dir_all(repo.join("src")).unwrap();
    std::fs::write(
        repo.join("grizzly.toml"),
        format!("[package]\nname = \"crc\"\nversion = \"{version}\"\n"),
    )
    .unwrap();
    std::fs::write(
        repo.join("src/lib.grz"),
        format!("pub u32 version() {{\n    return {value};\n}}\n"),
    )
    .unwrap();
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "--quiet", "-m", version]);
    let tag = format!("v{version}");
    if annotated {
        git(repo, &["tag", "-a", &tag, "-m", &tag]);
    } else {
        git(repo, &["tag", &tag]);
    }
}

/// `grizzly` with the cache of the test, and optionally with a `PATH` that
/// has no `git` (see `path_without_git`).
fn grizzly_in(dir: &Path, home: &Path, no_git: Option<&std::ffi::OsStr>, args: &[&str]) -> Output {
    let mut cmd = Command::new(bin());
    cmd.args(args)
        .current_dir(dir)
        .env("GRIZZLY_HOME", home)
        .env("GIT_CEILING_DIRECTORIES", std::env::temp_dir());
    if let Some(path) = no_git {
        cmd.env("PATH", path);
    }
    cmd.output().unwrap()
}

/// The `PATH` of the test without `git`: a folder that holds `git` is
/// replaced by `bin`, filled with links to everything else in it, so the C
/// compiler still finds its linker.
#[cfg(unix)]
fn path_without_git(bin: &Path) -> std::ffi::OsString {
    std::fs::create_dir_all(bin).unwrap();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs = vec![bin.to_path_buf()];
    for d in std::env::split_paths(&path) {
        if !d.join("git").exists() {
            dirs.push(d);
            continue;
        }
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let name = e.file_name();
            let text = name.to_string_lossy();
            if text == "git" || text.starts_with("git-") || bin.join(&name).exists() {
                continue;
            }
            let _ = std::os::unix::fs::symlink(e.path(), bin.join(&name));
        }
    }
    std::env::join_paths(dirs).unwrap()
}

fn says(out: &Output, code: &str) -> bool {
    String::from_utf8_lossy(&out.stderr).contains(&format!("error[{code}]"))
}

fn stdout(out: &Output) -> String {
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

#[test]
fn git_dependencies_are_chosen_locked_updated_vendored_and_mirrored() {
    if !has_git() {
        return;
    }
    let dir = scratch("git");
    let home = dir.join("home");
    let repo = dir.join("crc");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet"]);
    release(&repo, "2.0.0", 200, false);
    release(&repo, "2.1.0", 210, true);
    release(&repo, "2.3.1", 231, false);
    release(&repo, "3.0.0", 300, true);
    ok(&dir, &["new", "app"]);
    let app = dir.join("app");
    std::fs::write(
        app.join("src/main.grz"),
        "import std.io;\nimport crc;\n\nvoid main() {\n    u32 v = crc.version();\n    io.println(\"{v}\");\n}\n",
    )
    .unwrap();
    let run = |args: &[&str]| grizzly_in(&app, &home, None, args);

    // The newest tag the requirement accepts, written to the lock.
    stdout(&run(&[
        "add",
        "crc",
        "--git",
        &url(&repo),
        "--version",
        "2.1",
    ]));
    let lock = read(&app.join("grizzly.lock"));
    assert!(lock.contains("version = \"2.3.1\""), "{lock}");
    assert!(lock.contains("commit = \"") && lock.contains("hash = \"sha256:"));
    assert_eq!(stdout(&run(&["run"])), "231\n");

    // A new tag changes nothing until `update`.
    release(&repo, "2.4.0", 240, false);
    assert_eq!(stdout(&run(&["run"])), "231\n");
    stdout(&run(&["update"]));
    assert!(read(&app.join("grizzly.lock")).contains("version = \"2.4.0\""));
    assert_eq!(stdout(&run(&["run"])), "240\n");

    // Files that are not the ones the lock records are refused.
    let good = read(&app.join("grizzly.lock"));
    let hash_at = good.find("hash = \"sha256:").unwrap() + "hash = \"sha256:".len();
    let bad = format!("{}00{}", &good[..hash_at], &good[hash_at + 2..]);
    std::fs::write(app.join("grizzly.lock"), &bad).unwrap();
    let out = run(&["check"]);
    assert!(
        says(&out, "E0309"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    std::fs::write(app.join("grizzly.lock"), &good).unwrap();

    // No version that meets the requirement, and two that cannot meet.
    let toml = read(&app.join("grizzly.toml"));
    std::fs::write(app.join("grizzly.toml"), toml.replace("\"2.1\"", "\"5.0\"")).unwrap();
    assert!(says(&run(&["check"]), "E0308"));
    std::fs::write(app.join("grizzly.toml"), &toml).unwrap();
    ok(&dir, &["new", "wire", "--lib"]);
    let wire = dir.join("wire");
    std::fs::write(
        wire.join("grizzly.toml"),
        format!("[package]\nname = \"wire\"\nversion = \"0.1.0\"\n\n[dependencies]\ncrc = {{ git = \"{}\", version = \"3.0\" }}\n", url(&repo)),
    )
    .unwrap();
    std::fs::write(
        app.join("grizzly.toml"),
        format!("{toml}wire = {{ path = \"../wire\" }}\n"),
    )
    .unwrap();
    let out = run(&["check"]);
    assert!(
        says(&out, "E0308"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    std::fs::write(app.join("grizzly.toml"), &toml).unwrap();
    std::fs::write(app.join("grizzly.lock"), &good).unwrap();

    // `vendor`: the build needs no Git and no cache.
    stdout(&run(&["vendor"]));
    assert!(app.join("vendor/crc/src/lib.grz").is_file());
    std::fs::remove_dir_all(&home).unwrap();
    #[cfg(unix)]
    {
        let no_git = path_without_git(&dir.join("bin"));
        let no_git = Some(no_git.as_os_str());
        let out = grizzly_in(&app, &home, no_git, &["run"]);
        assert_eq!(stdout(&out), "240\n");
        // Without `vendor`, a Git dependency needs `git`.
        std::fs::rename(app.join("vendor"), dir.join("vendor-kept")).unwrap();
        let out = grizzly_in(&app, &home, no_git, &["check"]);
        assert!(
            says(&out, "E0307"),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        std::fs::rename(dir.join("vendor-kept"), app.join("vendor")).unwrap();
    }
    std::fs::write(
        app.join("vendor/crc/src/lib.grz"),
        "pub u32 version() {\n    return 666;\n}\n",
    )
    .unwrap();
    assert!(says(&run(&["check"]), "E0309"));
    std::fs::remove_dir_all(app.join("vendor")).unwrap();

    // A mirror serves the locked version when the repository is gone.
    let mirror = dir.join("mirror");
    std::fs::create_dir_all(&mirror).unwrap();
    git(
        &mirror,
        &["clone", "--quiet", "--bare", &url(&repo), "crc.git"],
    );
    std::fs::rename(&repo, dir.join("crc-gone")).unwrap();
    let _ = std::fs::remove_dir_all(&home);
    std::fs::write(
        app.join("grizzly.toml"),
        format!("{toml}\n[mirror]\nurl = \"{}\"\n", url(&mirror)),
    )
    .unwrap();
    assert_eq!(stdout(&run(&["run"])), "240\n");
    // A mirror with other files does not have the locked commit.
    let _ = std::fs::remove_dir_all(&home);
    std::fs::remove_dir_all(mirror.join("crc.git")).unwrap();
    let other = dir.join("other");
    std::fs::create_dir_all(&other).unwrap();
    git(&other, &["init", "--quiet"]);
    release(&other, "2.4.0", 999, false);
    git(
        &mirror,
        &["clone", "--quiet", "--bare", &url(&other), "crc.git"],
    );
    let out = run(&["run"]);
    assert!(
        says(&out, "E0309"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!String::from_utf8_lossy(&out.stdout).contains("999"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A repository of the package `crc` and a program `app` that prints its
/// `version()`, with a cache of their own.
struct Locked {
    dir: PathBuf,
    repo: PathBuf,
    app: PathBuf,
    home: PathBuf,
}

impl Locked {
    /// `more` adds to the repository what the package has besides `release`.
    fn new(name: &str, more: impl FnOnce(&Path)) -> Option<Locked> {
        if !has_git() {
            return None;
        }
        let dir = scratch(name);
        let (repo, app, home) = (dir.join("crc"), dir.join("app"), dir.join("home"));
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "--quiet"]);
        release(&repo, "1.0.0", 100, false);
        more(&repo);
        git(&repo, &["tag", "-f", "v1.0.0"]);
        write(
            &app.join("grizzly.toml"),
            &format!(
                "[package]\nname = \"app\"\nversion = \"0.1.0\"\nunsafe = true\n\n[dependencies]\ncrc = {{ git = \"{}\", version = \"1.0\" }}\n",
                url(&repo)
            ),
        );
        write(
            &app.join("src/main.grz"),
            "import std.io;\nimport crc;\n\nvoid main() {\n    u32 v = crc.version();\n    io.println(\"{v}\");\n}\n",
        );
        Some(Locked {
            dir,
            repo,
            app,
            home,
        })
    }

    fn run(&self, args: &[&str]) -> Output {
        grizzly_in(&self.app, &self.home, None, args)
    }

    /// The folder of the cache with the files of `crc`.
    fn cached(&self) -> PathBuf {
        let list = std::fs::read_dir(self.home.join("cache/src")).unwrap();
        list.map(|e| e.unwrap().path()).next().unwrap()
    }

    fn refused(&self, code: &str) {
        let out = self.run(&["run"]);
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(says(&out, code), "{err}");
    }
}

impl Drop for Locked {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn commit(repo: &Path) {
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "--quiet", "-m", "more"]);
}

/// BUG-098 and BUG-099: the C that a dependency keeps in its own `vendor/`
/// goes with it to the `vendor/` of the program, and the lock covers it in
/// both places.
#[test]
fn the_lock_covers_the_c_a_dependency_keeps_in_vendor() {
    if grizzly::toolchain::find_clang().is_none() {
        println!("no Clang to read a header");
        return;
    }
    let c = "#include \"one.h\"\nint one(void) { return 1; }\n";
    let Some(p) = Locked::new("lock-c", |repo| {
        write(
            &repo.join("grizzly.toml"),
            "[package]\nname = \"crc\"\nversion = \"1.0.0\"\nunsafe = true\n\n[build]\nc_sources = [\"vendor/one.c\"]\nc_include = [\"vendor\"]\n",
        );
        write(&repo.join("vendor/one.h"), "#pragma once\nint one(void);\n");
        write(&repo.join("vendor/one.c"), c);
        write(
            &repo.join("src/lib.grz"),
            "import c \"one.h\" as one;\n\npub u32 version() {\n    return u32(unsafe one.one());\n}\n",
        );
        commit(repo);
    }) else {
        return;
    };
    let changed = c.replace("return 1", "return 666");
    assert_eq!(stdout(&p.run(&["run"])), "1\n");
    let cached = p.cached().join("vendor/one.c");
    write(&cached, &changed);
    p.refused("E0309");
    write(&cached, c);

    stdout(&p.run(&["vendor"]));
    assert_eq!(stdout(&p.run(&["run"])), "1\n");
    write(&p.app.join("vendor/crc/vendor/one.c"), &changed);
    p.refused("E0309");
    stdout(&p.run(&["vendor"]));
    assert_eq!(stdout(&p.run(&["run"])), "1\n");
    // A folder that the package does not have is a change too.
    write(&p.app.join("vendor/crc/build/more.grz"), "");
    p.refused("E0309");
}

/// BUG-098: a link is a file of the package, by its target.
#[cfg(unix)]
#[test]
fn a_link_added_to_a_dependency_is_refused() {
    use std::os::unix::fs::symlink;
    let Some(p) = Locked::new("lock-link", |_| {}) else {
        return;
    };
    stdout(&p.run(&["vendor"]));
    assert_eq!(stdout(&p.run(&["run"])), "100\n");
    let lib = "pub u32 version() {\n    return 666;\n}\n";
    let src = p.app.join("vendor/crc/src");
    write(&p.app.join("vendor/crc/build/lib.grz"), lib);
    write(&p.dir.join("out.grz"), lib);
    for target in [
        PathBuf::from("../build/lib.grz"),
        PathBuf::from("lib.grz"),
        PathBuf::from("../../../../out.grz"),
        p.dir.join("out.grz"),
        PathBuf::from("../../../nothing.grz"),
    ] {
        symlink(&target, src.join("more.grz")).unwrap();
        p.refused("E0309");
        std::fs::remove_file(src.join("more.grz")).unwrap();
        p.refused("E0309"); // `build/lib.grz` is still there
    }
    std::fs::remove_dir_all(p.app.join("vendor/crc/build")).unwrap();
    assert_eq!(stdout(&p.run(&["run"])), "100\n");
    symlink("lib.grz", src.join("more.grz")).unwrap();
    p.refused("E0309");
}

/// A link that a dependency has compiles when it stays in the package, from
/// the cache and from `vendor/`, and is refused when it leaves, before there
/// is a lock.
#[cfg(unix)]
#[test]
fn a_link_of_a_dependency_stays_in_its_package() {
    use std::os::unix::fs::symlink;
    let lib = "import value;\n\npub u32 version() {\n    return value.it();\n}\n";
    let value = "pub u32 it() {\n    return 7;\n}\n";
    let inside = Locked::new("link-inside", |repo| {
        write(&repo.join("src/lib.grz"), lib);
        write(&repo.join("shared/value.grz"), value);
        symlink("../shared/value.grz", repo.join("src/value.grz")).unwrap();
        commit(repo);
    });
    let Some(p) = inside else {
        return;
    };
    assert_eq!(stdout(&p.run(&["run"])), "7\n");
    stdout(&p.run(&["vendor"]));
    assert!(p.app.join("vendor/crc/src/value.grz").is_symlink());
    assert_eq!(stdout(&p.run(&["run"])), "7\n");
    write(
        &p.app.join("vendor/crc/shared/value.grz"),
        &value.replace('7', "8"),
    );
    p.refused("E0309");

    let outside = Locked::new("link-outside", |repo| {
        write(&repo.join("src/lib.grz"), lib);
        write(&repo.parent().unwrap().join("value.grz"), value);
        symlink(
            repo.parent().unwrap().join("value.grz"),
            repo.join("src/value.grz"),
        )
        .unwrap();
        commit(repo);
    });
    let p = outside.unwrap();
    p.refused("E0309");
    assert!(!p.app.join("grizzly.lock").exists());
}

/// The hash of a package with no link and no `build/` or `vendor/` is the one
/// v0.7.0 wrote, and a link has the hash of the file Git writes in its place
/// where the system has none, so a lock is good on every system.
#[test]
fn the_hash_of_the_lock_is_the_same_on_every_system() {
    let Some(p) = Locked::new("hash-plain", |_| {}) else {
        return;
    };
    assert_eq!(stdout(&p.run(&["run"])), "100\n");
    let lock = read(&p.app.join("grizzly.lock"));
    assert!(
        lock.contains("sha256:95d11f3dd18390cfb9af2a9c198d138760cfd691eda715d0753db40e1d99d154"),
        "{lock}"
    );

    let p = Locked::new("hash-link", |repo| {
        write(&repo.join("target"), "lib.grz");
        let id = Command::new("git")
            .args(["hash-object", "-w", "target"])
            .current_dir(repo)
            .output()
            .unwrap();
        let id = String::from_utf8(id.stdout).unwrap();
        let link = format!("120000,{},src/other.grz", id.trim());
        git(repo, &["update-index", "--add", "--cacheinfo", &link]);
        git(repo, &["commit", "--quiet", "-m", "a link"]);
    })
    .unwrap();
    stdout(&p.run(&["update"]));
    let lock = read(&p.app.join("grizzly.lock"));
    assert!(
        lock.contains("sha256:6d09148f34d2c33c97e0326ca362ef66fdbd09f60098aecbe673213478cad779"),
        "{lock}"
    );
}

/// BUG-101: the lock says one commit, by its whole name.
#[test]
fn the_commit_of_the_lock_is_a_whole_name() {
    let Some(p) = Locked::new("lock-commit", |_| {}) else {
        return;
    };
    stdout(&p.run(&["run"]));
    git(&p.repo, &["branch", "-f", "other"]);
    let good = read(&p.app.join("grizzly.lock"));
    let at = good.find("commit = \"").unwrap() + "commit = \"".len();
    let (before, rest) = good.split_at(at);
    let (name, after) = rest.split_at(rest.find('"').unwrap());
    for text in [
        "other",
        "",
        "v1.0.0",
        &name[..12],
        &name.to_uppercase(),
        "../../../x",
    ] {
        write(
            &p.app.join("grizzly.lock"),
            &format!("{before}{text}{after}"),
        );
        p.refused("E0306");
    }
    write(&p.app.join("grizzly.lock"), &good);
    assert_eq!(stdout(&p.run(&["run"])), "100\n");
}

fn modified(p: &Path) -> std::time::SystemTime {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// The objects of the development build and when each was written.
fn objects(pkg: &Path) -> Vec<(String, std::time::SystemTime)> {
    let dir = pkg.join("build/cache/development/obj");
    let mut out: Vec<(String, std::time::SystemTime)> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "o"))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().to_string(),
                modified(&p),
            )
        })
        .collect();
    out.sort();
    out
}

fn changed(
    before: &[(String, std::time::SystemTime)],
    after: &[(String, std::time::SystemTime)],
) -> Vec<String> {
    after
        .iter()
        .filter(|(n, t)| !before.iter().any(|(m, u)| m == n && u == t))
        .map(|(n, _)| n.clone())
        .collect()
}

fn interface_of(pkg: &Path, module: &str) -> String {
    let text = read(&pkg.join(format!("build/cache/development/summaries/{module}.sum")));
    text.lines()
        .find(|l| l.starts_with("interface = "))
        .unwrap()
        .to_string()
}

/// Waits so a file written next has a later time than the ones before.
fn tick() {
    std::thread::sleep(std::time::Duration::from_millis(1100));
}

#[test]
fn a_build_compiles_again_only_what_a_change_reaches() {
    let dir = scratch("incremental");
    ok(&dir, &["new", "many"]);
    let pkg = dir.join("many");
    let mut main = String::from("import std.io;\n");
    let mut sum = String::from("    u32 total = 0;\n");
    for i in 0..10 {
        std::fs::write(
            pkg.join(format!("src/m{i}.grz")),
            format!("pub u32 value() {{\n    return {i};\n}}\n"),
        )
        .unwrap();
        main += &format!("import m{i};\n");
        sum += &format!("    total = total + m{i}.value();\n");
    }
    main += &format!("\nvoid main() {{\n{sum}    io.println(\"{{total}}\");\n}}\n");
    std::fs::write(pkg.join("src/main.grz"), &main).unwrap();
    let exe = pkg.join(format!("build/many{}", std::env::consts::EXE_SUFFIX));

    assert_eq!(ok(&pkg, &["run"]), "45\n");
    let first = objects(&pkg);
    assert_eq!(first.len(), 11, "{first:?}");
    let linked = modified(&exe);
    let print = modified(&pkg.join("build/cache/development/fingerprint"));
    let interface = interface_of(&pkg, "m3");

    // Nothing changed: nothing is checked, compiled or linked.
    tick();
    ok(&pkg, &["build"]);
    assert_eq!(objects(&pkg), first);
    assert_eq!(modified(&exe), linked);
    assert_eq!(
        modified(&pkg.join("build/cache/development/fingerprint")),
        print
    );

    // A change inside a body: one module, and the same interface.
    tick();
    std::fs::write(
        pkg.join("src/m3.grz"),
        "pub u32 value() {\n    // three\n    return 3 + 10;\n}\n",
    )
    .unwrap();
    assert_eq!(ok(&pkg, &["run"]), "55\n");
    let second = objects(&pkg);
    assert_eq!(changed(&first, &second), vec!["m3.o".to_string()]);
    assert_eq!(interface_of(&pkg, "m3"), interface);
    assert!(modified(&exe) > linked);

    // A change to a public signature reaches the modules that import it.
    tick();
    std::fs::write(
        pkg.join("src/m3.grz"),
        "pub u32 value() {\n    return 13;\n}\n\npub u32 other() {\n    return 1;\n}\n",
    )
    .unwrap();
    assert_eq!(ok(&pkg, &["run"]), "55\n");
    let third = objects(&pkg);
    let again = changed(&second, &third);
    assert!(
        again.contains(&"m3.o".to_string()) && again.contains(&"main.o".to_string()),
        "{again:?}"
    );
    assert_ne!(interface_of(&pkg, "m3"), interface);

    // The release build has its own cache, and runs the same.
    assert_eq!(ok(&pkg, &["run", "--release"]), "55\n");
    assert!(pkg.join("build/cache/release/obj/grz_unit.o").is_file());
    assert_eq!(objects(&pkg), third);

    // A clean build gives the same program.
    std::fs::remove_dir_all(pkg.join("build")).unwrap();
    assert_eq!(ok(&pkg, &["run"]), "55\n");
    let summary = read(&pkg.join("build/cache/development/summaries/m3.sum"));
    assert!(summary.contains("format = 1\n") && summary.contains("changes = []\n"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a public function does to a pool is a part of its module's
/// interface, and a change to it compiles again who reads the pool by a
/// handle it knew to be good (IMP-006, rule 15 of
/// `specs/027-pools-and-drop`).
#[test]
fn the_pools_a_function_changes_are_in_the_interface() {
    let dir = scratch("pools");
    ok(&dir, &["new", "bench"]);
    let pkg = dir.join("bench");
    let sched = |body: &str| {
        let text = format!(
            "pub pool Tasks : u32[4];\n\npub void look(Tasks.Id id) {{\n    {body}\n}}\n\n\
             pub void forget(Tasks.Id id) {{\n    _ = Tasks.remove(id);\n}}\n"
        );
        std::fs::write(pkg.join("src/sched.grz"), text).unwrap();
    };
    sched("Tasks[id] += 1;");
    std::fs::write(
        pkg.join("src/main.grz"),
        "import std.io;\nimport sched: Tasks;\n\nu32 seen(Tasks.Id id) {\n    \
         if (!Tasks.has(id)) {\n        return 0;\n    }\n    sched.look(id);\n    \
         return Tasks[id];\n}\n\nvoid!Tasks.Error main() {\n    \
         Tasks.Id id = try Tasks.add(1);\n    io.println(\"{}\", seen(id));\n}\n",
    )
    .unwrap();
    assert_eq!(ok(&pkg, &["run"]), "2\n");
    let first = objects(&pkg);
    let interface = interface_of(&pkg, "sched");
    let summary = || read(&pkg.join("build/cache/development/summaries/sched.sum"));
    let wants = "changes = [\"forget changes Tasks\", \"look edits Tasks\"]\n";
    assert!(summary().contains(wants), "{}", summary());

    tick();
    sched("_ = Tasks.remove(id);");
    let out = grizzly(&pkg, &["run"]);
    let said = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(said.contains("trap: handle at"), "{said}");
    assert_ne!(interface_of(&pkg, "sched"), interface);
    let again = changed(&first, &objects(&pkg));
    assert!(again.contains(&"main.o".to_string()), "{again:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The stacks of the tasks (`specs/030-calculated-stacks`): `--stacks` lists
/// them, also when nothing is built again, and a size that is not enough is
/// refused each time, with a program of before in the folder.
#[test]
fn a_build_lists_the_stacks_and_refuses_a_small_one_every_time() {
    let dir = scratch("stacks");
    ok(&dir, &["new", "ranger"]);
    let pkg = dir.join("ranger");
    let program = |size: &str| {
        let text = format!(
            "import std.io;\nimport std.task;\n\nvoid main() {{\n    \
             task.Group workers = task.group();\n    \
             workers.spawn_sized({size}, () => io.println(\"a\"));\n    \
             workers.join();\n}}\n"
        );
        std::fs::write(pkg.join("src/main.grz"), text).unwrap();
    };
    program("100_000");
    let first = ok(&pkg, &["build", "--stacks"]);
    let rows: Vec<&str> = first.lines().collect();
    assert_eq!(rows.len(), 3, "{first}");
    assert!(rows[0].starts_with("task ") && rows[0].ends_with(" stack"));
    assert!(rows[1].contains("main.grz:6 ") && rows[1].ends_with(" bytes"));
    assert!(rows[2].starts_with("main ") && rows[2].ends_with(" bytes"));
    assert_eq!(ok(&pkg, &["build", "--stacks"]), first);
    assert_eq!(ok(&pkg, &["run"]), "a\n");
    program("16");
    for _ in 0..2 {
        assert!(says(&grizzly(&pkg, &["run"]), "E0512"));
    }
    program("100_000");
    assert_eq!(ok(&pkg, &["run"]), "a\n");
    let out = grizzly(&pkg, &["check", "--stacks"]);
    assert_eq!(out.status.code(), Some(2));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A package for two targets with two options, the sample of the tests below.
fn switches(name: &str) -> PathBuf {
    let dir = scratch(name);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let toml = "[package]\nname = \"switches\"\nversion = \"0.1.0\"\n\n[build]\ntargets = [\"host\", \"esp32s3\"]\n\n[options]\nlog = false\nsize = 4\n";
    std::fs::write(dir.join("grizzly.toml"), toml).unwrap();
    let main = "import options;\nimport std.build;\nimport std.io;\n\nvoid main() {\n    io.println(\"{} {} {}\", options.log, options.size, build.release);\n}\n\n@test\nvoid size() {\n    assert(options.size == 9);\n}\n";
    std::fs::write(dir.join("src/main.grz"), main).unwrap();
    dir
}

fn told(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

fn stderr(out: &Output) -> String {
    told(&out.stderr)
}

#[test]
fn a_command_gives_values_to_the_options() {
    let dir = switches("options");
    let run = |args: &[&str]| ok(&dir, &[&["run"], args].concat());
    assert_eq!(run(&[]), "false 4 false\n");
    // Each value is another build, also when it comes back.
    assert_eq!(run(&["--option", "log=true"]), "true 4 false\n");
    assert_eq!(
        run(&["--option", "size=9", "--option", "log=true"]),
        "true 9 false\n"
    );
    assert_eq!(run(&[]), "false 4 false\n");
    assert!(!grizzly(&dir, &["test"]).status.success());
    ok(&dir, &["test", "--option", "size=9"]);

    for (args, said) in [
        (
            &["build", "--option", "logs=true"][..],
            "it has `log`, `size`",
        ),
        (
            &["build", "--option", "log=1"],
            "is `true` or `false`, not `1`",
        ),
        (
            &["build", "--option", "size=big"],
            "is an integer, not `big`",
        ),
        (&["build", "--option", "log"], "needs a name and a value"),
        (&["doc", "--option", "log=true"], "goes with build"),
    ] {
        let out = grizzly(&dir, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(stderr(&out).contains(said), "{args:?}: {}", stderr(&out));
    }
}

/// BUG-075: the release build took the executable's place, and the next build
/// without `--release` found its own objects up to date and left it there.
#[test]
fn a_build_after_a_release_build_makes_its_own_program() {
    let dir = switches("release-and-back");
    assert_eq!(ok(&dir, &["run"]), "false 4 false\n");
    assert_eq!(ok(&dir, &["run", "--release"]), "false 4 true\n");
    assert_eq!(ok(&dir, &["run"]), "false 4 false\n");
}

#[test]
fn check_goes_over_the_targets_and_the_options() {
    let dir = switches("every");
    // `std.io` is only on the computer.
    let out = grizzly(&dir, &["check", "--all-targets"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(told(&out.stdout), "host ... ok\nesp32s3 ...\n");
    assert!(says(&out, "E0305"), "{}", stderr(&out));

    let main = "import options;\nimport std.io;\nimport std.target;\n\nvoid main() {\n    if (target.os != target.Os.None) {\n        io.println(\"on\");\n    }\n    if (options.log) {\n        usize size = options.size;\n        assert(size > 0);\n    }\n    if (target.os == target.Os.None) {\n        while (true) {\n        }\n    }\n}\n";
    std::fs::write(dir.join("src/main.grz"), main).unwrap();
    assert_eq!(
        ok(&dir, &["check", "--all-targets"]),
        "host ... ok\nesp32s3 ... ok\n"
    );
    assert_eq!(
        ok(&dir, &["check", "--all-options"]),
        "the default options ... ok\nlog=true ... ok\n"
    );
    assert_eq!(
        ok(&dir, &["check", "--all-targets", "--all-options", "--docs"]),
        "host ... ok\nhost, log=true ... ok\nesp32s3 ... ok\nesp32s3, log=true ... ok\n"
    );

    // A mistake in the side that only one value keeps.
    let wrong = main.replace("usize size = options.size", "usize size = \"text\"");
    std::fs::write(dir.join("src/main.grz"), wrong).unwrap();
    ok(&dir, &["check"]);
    let out = grizzly(&dir, &["check", "--all-options"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        told(&out.stdout),
        "the default options ... ok\nlog=true ...\n"
    );
    let out = grizzly(&dir, &["check", "--all-options", "--format", "json"]);
    assert_eq!(out.status.code(), Some(1));
    let said = stderr(&out);
    assert_eq!(said.matches("\"kind\":\"start\"").count(), 1, "{said}");
    assert!(
        said.contains(r#"{"kind":"checked","target":"host","ok":false,"option":"log=true"}"#),
        "{said}"
    );
    assert!(
        said.ends_with("{\"kind\":\"end\",\"errors\":1,\"warnings\":0}\n"),
        "{said}"
    );

    for args in [
        &["check", "--all-targets", "--target", "host"][..],
        &["build", "--all-targets"],
        &["build", "--all-options"],
        &["check", "--target", "atmega328p"],
    ] {
        assert_eq!(grizzly(&dir, args).status.code(), Some(2), "{args:?}");
    }
}
