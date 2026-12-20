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
