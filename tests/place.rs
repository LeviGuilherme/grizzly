//! `process.executable()` (rules 1 to 4 of `specs/034-the-command`), where a
//! case of the suite cannot hold it: a program started from another folder,
//! through a link, with another name in `argv[0]`, in a path with spaces and
//! accents or longer than 260 characters, and one whose file is gone.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// It waits for a line before the first question, and answers twice.
const PROGRAM: &str = r#"import std.io;
import std.process;

void main() {
    io.println("ready");
    u8[8] buffer = {};
    _ = io.read_line(&buffer);
    for (_ in 0..2) {
        switch (process.executable()) {
            case ok path: io.println("{path}");
            case err e: io.println("{e}");
        }
    }
}
"#;

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

/// A folder of the test, by its real name, and the program built in it.
fn built(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("grizzly-place-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.grz"), PROGRAM).unwrap();
    let out = Command::new(bin())
        .args(["build", "p.grz"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let exe = dir.join(format!("p{}", std::env::consts::EXE_SUFFIX));
    (dir, exe)
}

/// What the program says of itself. `between` runs after it starts and before
/// it asks.
fn asked(cmd: &mut Command, between: impl FnOnce()) -> String {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut ready = String::new();
    out.read_line(&mut ready).unwrap();
    assert_eq!(ready.trim_end(), "ready");
    between();
    child.stdin.take().unwrap().write_all(b"\n").unwrap();
    let mut text = Vec::new();
    out.read_to_end(&mut text).unwrap();
    assert!(child.wait().unwrap().success());
    let text = String::from_utf8(text).unwrap().replace('\r', "");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert_eq!(lines[0], lines[1], "the same answer each time");
    lines[0].to_string()
}

/// The real path, as a program shows it: Windows' own has `\\?\` in front.
fn real(path: &Path) -> String {
    let path = path.canonicalize().unwrap();
    path.to_str().unwrap().trim_start_matches(r"\\?\").into()
}

#[test]
fn the_path_is_the_one_of_the_file() {
    let (dir, exe) = built("folder");
    let far = dir.join("uma pasta com ação");
    std::fs::create_dir_all(&far).unwrap();
    let moved = far.join(format!("programa é{}", std::env::consts::EXE_SUFFIX));
    std::fs::rename(&exe, &moved).unwrap();
    let elsewhere = std::env::temp_dir();
    let path = asked(Command::new(&moved).current_dir(&elsewhere), || {});
    assert_eq!(path, real(&moved));
    assert!(Path::new(&path).is_absolute());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_long_path_comes_whole() {
    let (dir, exe) = built("long");
    // Windows takes a path this long only with `\\?\` in front.
    let far = dir
        .canonicalize()
        .unwrap()
        .join("a".repeat(120))
        .join("b".repeat(120));
    std::fs::create_dir_all(&far).unwrap();
    let moved = far.join(exe.file_name().unwrap());
    std::fs::rename(&exe, &moved).unwrap();
    let start = Command::new(&moved)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status();
    // Not every Windows starts a program from there.
    if cfg!(windows) && start.is_err() {
        return;
    }
    assert_eq!(asked(&mut Command::new(&moved), || {}), real(&moved));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::process::CommandExt;

    #[test]
    fn links_are_resolved_and_the_name_given_is_not_read() {
        let (dir, exe) = built("link");
        let link = dir.join("link");
        std::os::unix::fs::symlink(&exe, &link).unwrap();
        let mut cmd = Command::new(&link);
        assert_eq!(asked(cmd.arg0("/bin/another"), || {}), real(&exe));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_is_gone_is_an_error() {
        let (dir, exe) = built("gone");
        let gone = asked(&mut Command::new(&exe), || {
            std::fs::remove_file(&exe).unwrap()
        });
        assert_eq!(gone, "Error.NotFound");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Another file took the place of the program while it ran.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_that_was_replaced_is_an_error() {
        let (dir, exe) = built("replaced");
        let gone = asked(&mut Command::new(&exe), || {
            std::fs::remove_file(&exe).unwrap();
            std::fs::write(&exe, "another").unwrap();
        });
        assert_eq!(gone, "Error.NotFound");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What Linux writes after the path of a deleted file may be in a name.
    #[test]
    fn a_name_may_end_as_the_one_of_a_deleted_file() {
        let (dir, exe) = built("deleted");
        let named = dir.join("p (deleted)");
        std::fs::rename(&exe, &named).unwrap();
        assert_eq!(asked(&mut Command::new(&named), || {}), real(&named));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The file systems of macOS take only names that are UTF-8.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_path_that_is_not_text_is_an_error() {
        use std::os::unix::ffi::OsStrExt;
        let (dir, exe) = built("bytes");
        let named = dir.join(std::ffi::OsStr::from_bytes(b"p\xff"));
        std::fs::rename(&exe, &named).unwrap();
        assert_eq!(asked(&mut Command::new(&named), || {}), "Error.NotText");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
