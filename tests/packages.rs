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
        "[package]\nname = \"ranger\"\nversion = \"0.1.0\"\n"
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
    assert_eq!(grizzly(&dir, &["new", "my-app"]).status.code(), Some(1));
    assert!(!dir.join("my-app").exists());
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

/// `grizzly` with the cache of the test, and optionally without `git`: the
/// `PATH` is then an empty folder and `CC` names the C compiler.
fn grizzly_in(dir: &Path, home: &Path, no_git: Option<&Path>, args: &[&str]) -> Output {
    let mut cmd = Command::new(bin());
    cmd.args(args)
        .current_dir(dir)
        .env("GRIZZLY_HOME", home)
        .env("GIT_CEILING_DIRECTORIES", std::env::temp_dir());
    if let Some(empty) = no_git {
        cmd.env("PATH", empty).env("CC", clang());
    }
    cmd.output().unwrap()
}

fn clang() -> PathBuf {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|d| d.join(format!("clang{}", std::env::consts::EXE_SUFFIX)))
        .find(|c| c.is_file())
        .unwrap_or_else(|| PathBuf::from("clang"))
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
    if cfg!(unix) {
        let empty = dir.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let out = grizzly_in(&app, &home, Some(&empty), &["run"]);
        assert_eq!(stdout(&out), "240\n");
        // Without `vendor`, a Git dependency needs `git`.
        std::fs::rename(app.join("vendor"), dir.join("vendor-kept")).unwrap();
        let out = grizzly_in(&app, &home, Some(&empty), &["check"]);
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
