//! `--cpu` (rules 25 and 26 of `specs/041-restrictions-and-vectors`): a
//! program compiled for a processor by its name, and what it says on a
//! processor that does not serve.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const PROGRAM: &str = r#"import std.io;
import std.vector;

void main() {
    f32[8] xs = { 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0 };
    io.println("{}", vector.dot(xs, xs));
}
"#;

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

/// A folder with the program `p.grz`.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("grizzly-cpu-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.grz"), PROGRAM).unwrap();
    dir
}

fn grizzly(dir: &Path, args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn code(dir: &Path, args: &[&str]) -> Option<i32> {
    grizzly(dir, args).status.code()
}

#[test]
fn the_processor_of_the_computer_gives_the_same_result() {
    let dir = folder("native");
    for args in [
        &["run", "--cpu", "native", "p.grz"][..],
        &["run", "--release", "--cpu", "native", "p.grz"],
        &["run", "p.grz"],
    ] {
        let out = grizzly(&dir, args);
        let (stdout, stderr) = (out.stdout.trim_ascii(), out.stderr);
        assert_eq!(stdout, b"204", "{}", String::from_utf8_lossy(&stderr));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_name_or_a_command_that_does_not_serve_is_refused() {
    let dir = folder("refused");
    for args in [
        &["build", "--cpu", "no-such-processor", "p.grz"][..],
        &["build", "--cpu", "a b", "p.grz"],
    ] {
        assert_eq!(code(&dir, args), Some(1), "{args:?}");
    }
    for args in [
        &["check", "--cpu", "native", "p.grz"][..],
        &["build", "--cpu"],
        &[
            "build",
            "--cpu",
            "native",
            "--target",
            "atmega328p",
            "p.grz",
        ],
    ] {
        assert_eq!(code(&dir, args), Some(2), "{args:?}");
    }
    assert!(!dir.join("p").exists() && !dir.join("p.exe").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// `bdver4` has instructions that no other family of processors has (`xop`,
/// `fma4`, `tbm`), so the program does not start on any machine in use.
#[test]
#[cfg(target_arch = "x86_64")]
fn a_processor_that_does_not_serve_is_said_at_the_start() {
    let dir = folder("other");
    for mode in [&["build"][..], &["build", "--release"]] {
        let args = [mode, &["--cpu", "bdver4", "p.grz"]].concat();
        let out = grizzly(&dir, &args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let program = dir.join(format!("p{}", std::env::consts::EXE_SUFFIX));
        let out = Command::new(program).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(1), "{said}");
        assert!(out.stdout.is_empty(), "{said}");
        assert!(said.contains("xop") && said.contains("bdver4"), "{said}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
