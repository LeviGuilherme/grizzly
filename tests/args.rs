//! The arguments of a program and of `grizzly run` (rules 12 to 16, 18 and
//! 19 of `specs/023-text-promise-and-program-arguments`), where a case of
//! the suite cannot hold them: what `run` keeps and what it hands over, many
//! and long arguments, those that are not text, and paths with accents.

use std::ffi::OsString;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const PROGRAM: &str = r#"import std.io;

void main(const str[] args) {
    io.println("{}", args.len());
    for (a in args) {
        io.println("[{a}]");
    }
}
"#;

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

/// A folder with `text` as the program `p.grz`.
fn folder(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("grizzly-args-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.grz"), text).unwrap();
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

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

/// What the program printed for `args`, all of them after `grizzly`.
fn printed(dir: &Path, args: &[&str]) -> Vec<String> {
    let out = grizzly(dir, args);
    assert!(out.status.success(), "{args:?}: {}", text(&out.stderr));
    text(&out.stdout)
        .lines()
        .skip(1)
        .map(String::from)
        .collect()
}

/// Builds `p.grz` of `dir` and gives the executable.
fn build(dir: &Path) -> PathBuf {
    let out = grizzly(dir, &["build", "p.grz"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    dir.join(format!("p{}", std::env::consts::EXE_SUFFIX))
}

#[test]
fn run_hands_over_the_arguments_of_the_program() {
    let dir = folder("run", PROGRAM);
    assert!(printed(&dir, &["run", "p.grz"]).is_empty());
    assert_eq!(
        printed(&dir, &["run", "p.grz", "a", "b c", ""]),
        ["[a]", "[b c]", "[]"]
    );
    // An option of the command stays its own before `--`, anywhere.
    assert_eq!(
        printed(&dir, &["run", "p.grz", "a", "--release", "b"]),
        ["[a]", "[b]"]
    );
    // After `--` nothing is the command's, another `--` included.
    assert_eq!(
        printed(
            &dir,
            &[
                "run",
                "p.grz",
                "a",
                "--",
                "--watch",
                "--format",
                "--",
                "--release"
            ]
        ),
        ["[a]", "[--watch]", "[--format]", "[--]", "[--release]"]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_package_receives_them_too() {
    let dir = folder("package", PROGRAM);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::rename(dir.join("p.grz"), dir.join("src").join("main.grz")).unwrap();
    std::fs::write(
        dir.join("grizzly.toml"),
        "[package]\nname = \"given\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    // With no folder named, only what follows `--` is the program's.
    assert_eq!(
        printed(&dir, &["run", "--", "--port", "8080"]),
        ["[--port]", "[8080]"]
    );
    assert_eq!(printed(&dir, &["run", ".", "8080"]), ["[8080]"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_run_of_watch_receives_them() {
    let dir = folder("watch", PROGRAM);
    let mut child = Command::new(bin())
        .args(["run", "p.grz", "first", "--watch", "--", "--second"])
        .current_dir(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let (tx, rx) = mpsc::channel();
    let stdout = child.stdout.take().unwrap();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut runs = Vec::new();
    for turn in 0..2 {
        let mut lines = Vec::new();
        while let Ok(line) = rx.recv_timeout(Duration::from_secs(60)) {
            let last = line == "[--second]";
            lines.push(line);
            if last {
                break;
            }
        }
        runs.push(lines);
        if turn == 0 {
            // The files are looked at after the run ends.
            std::thread::sleep(Duration::from_millis(500));
            std::fs::write(dir.join("p.grz"), format!("{PROGRAM}\n// Changed.\n")).unwrap();
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
    for lines in runs {
        assert_eq!(lines, ["2", "[first]", "[--second]"]);
    }
}

#[test]
fn an_unknown_option_is_a_usage_error() {
    let dir = folder("usage", PROGRAM);
    for args in [
        &["run", "p.grz", "--port"][..],
        &["build", "p.grz", "a"],
        &["check", "p.grz", "--", "a"],
        &["test", "p.grz", "--", "a"],
        &["fmt", "--", "p.grz"],
        &["help", "--"],
    ] {
        let out = grizzly(&dir, args);
        assert_eq!(
            out.status.code(),
            Some(2),
            "{args:?}: {}",
            text(&out.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn many_and_long_arguments_arrive_whole() {
    let dir = folder("many", PROGRAM);
    let exe = build(&dir);
    // Windows takes a line of 32767 characters.
    let (long, many) = if cfg!(windows) {
        (30_000, 5_000)
    } else {
        (50_000, 10_000)
    };
    let a = "é".repeat(long);
    let out = Command::new(&exe).arg(&a).output().unwrap();
    assert!(text(&out.stdout) == format!("1\n[{a}]\n"));
    let out = Command::new(&exe)
        .args((0..many).map(|n| n.to_string()))
        .output()
        .unwrap();
    let mut want = format!("{many}\n");
    for n in 0..many {
        want += &format!("[{n}]\n");
    }
    assert!(text(&out.stdout) == want);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An argument no text can hold: a byte that is not UTF-8, or half of a
/// surrogate pair.
#[cfg(unix)]
fn not_text() -> OsString {
    std::os::unix::ffi::OsStringExt::from_vec(b"a\xff".to_vec())
}
#[cfg(windows)]
fn not_text() -> OsString {
    std::os::windows::ffi::OsStringExt::from_wide(&[0x61, 0xD800])
}

#[test]
fn an_argument_that_is_not_text_stops_the_program_before_main() {
    let dir = folder("bytes", PROGRAM);
    let exe = build(&dir);
    let run = |mut c: Command| {
        let out = c.arg("fine").arg(not_text()).output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(text(&out.stderr).contains("argument 2"));
    };
    run(Command::new(&exe));
    // `grizzly run` hands it over as it is.
    let mut c = Command::new(bin());
    c.args(["run", "p.grz"]).current_dir(&dir);
    run(c);
    // A program that takes no arguments does not look at them.
    std::fs::write(dir.join("p.grz"), "void main() {\n}\n").unwrap();
    let status = Command::new(build(&dir)).arg(not_text()).status().unwrap();
    assert_eq!(status.code(), Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// BUG-042: `grizzly` panicked on it.
#[test]
fn the_command_refuses_an_argument_that_is_not_text() {
    for before in [&[][..], &["check"], &["run"], &["build", "-o"]] {
        let out = Command::new(bin())
            .args(before)
            .arg(not_text())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{before:?}");
        assert!(!text(&out.stderr).contains("panicked"), "{before:?}");
    }
}

/// BUG-041: on Windows the C library reads a path in the code page of the
/// system, so the file got another name.
#[test]
fn a_path_with_accents_names_the_file() {
    let dir = folder(
        "path",
        r#"import std.fs;
import std.io;

void!fs.Error main(const str[] args) {
    u8[32] buffer = {};
    {
        fs.File f = try fs.open(args[0]);
        str line = try fs.read_line(&f, &buffer);
        io.println("{line}");
    }
    fs.File made = try fs.create("日本.txt");
    fs.write(&made, "made\n");
}
"#,
    );
    std::fs::write(dir.join("ação.txt"), "read\n").unwrap();
    let out = grizzly(&dir, &["run", "p.grz", "ação.txt"]);
    let made = std::fs::read_to_string(dir.join("日本.txt"));
    let names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(text(&out.stdout), "read\n", "{}", text(&out.stderr));
    assert_eq!(made.ok().as_deref(), Some("made\n"), "{names:?}");
}
