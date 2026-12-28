//! The command in a pipe whose reader went away, as in `grizzly emit-c p.grz
//! | head` (BUG-030, rule 17 of
//! `specs/023-text-promise-and-program-arguments`): it ends at once, with
//! exit code 141 and nothing on standard error.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("grizzly-pipe-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("grizzly.toml"),
        "[package]\nname = \"piped\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src").join("main.grz"),
        r#"/// The first of `list`.
pub i32 first(const i32[] list) {
    return list[0];
}

void main() {
    i32[2] list = {1, 2};
    _ = first(list);
}

@test void it_works() {
    i32[1] list = {3};
    assert(first(list) == 3);
}
"#,
    )
    .unwrap();
    dir
}

/// Runs `args` in `dir` with a standard output that nobody reads, and gives
/// the exit code and the standard error.
fn unread(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let out = Command::new(bin())
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(writer)
        .output()
        .unwrap();
    // The warning about a C compiler without support, in the run with GCC, is
    // not about the pipe.
    let error = String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|l| !l.starts_with("warning: CC is set") && !l.starts_with("warning: no Clang"))
        .collect::<Vec<_>>()
        .join("\n");
    (out.status.code(), error)
}

#[test]
fn a_command_nobody_reads_ends_in_silence() {
    let dir = folder("unread");
    let commands: [&[&str]; 8] = [
        &["--version"],
        &["help"],
        &["help", "E0101"],
        &["emit-c"],
        &["check", "--traps"],
        &["doc", "--list"],
        &["test", "--list"],
        &["test"],
    ];
    for args in commands {
        assert_eq!(
            unread(&dir, args),
            (Some(141), String::new()),
            "grizzly {}",
            args.join(" ")
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The error of the program matters more than a reader that went away, and a
/// command with nothing to write does not notice it.
#[test]
fn the_exit_code_stays_when_nothing_is_written() {
    let dir = folder("codes");
    assert_eq!(unread(&dir, &["check"]).0, Some(0));
    assert_eq!(unread(&dir, &["no-such-command"]).0, Some(2));
    std::fs::write(dir.join("src").join("main.grz"), "void main() { x; }\n").unwrap();
    let (code, error) = unread(&dir, &["check"]);
    assert_eq!(code, Some(1));
    assert!(error.contains("error["), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Standard error that nobody reads is ignored, and the exit code stays.
#[test]
fn a_standard_error_nobody_reads_is_ignored() {
    let dir = folder("errors");
    std::fs::write(dir.join("src").join("main.grz"), "void main() { x; }\n").unwrap();
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let status = Command::new(bin())
        .arg("check")
        .current_dir(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(writer)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
    let _ = std::fs::remove_dir_all(&dir);
}
