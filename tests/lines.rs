//! Lines that are not valid UTF-8, which a case of the suite cannot hold
//! (rule 7 of `specs/023-text-promise-and-program-arguments`): `fs.read_line`
//! reports them, `io.read_line` and `io.ask_str` put `?` in their place, and
//! a line longer than the buffer ends at the last whole letter.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("grizzly-lines-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs `text` in `dir` with `input`, and gives what it writes.
fn run(dir: &Path, text: &str, input: &[u8]) -> String {
    std::fs::write(dir.join("p.grz"), text).unwrap();
    let mut child = Command::new(bin())
        .args(["run", "p.grz"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // Every line a program prints is text, whatever it read.
    String::from_utf8(out.stdout).unwrap().replace('\r', "")
}

#[test]
fn a_file_in_latin_1_is_read_line_by_line() {
    let dir = folder("latin");
    std::fs::write(
        dir.join("data.txt"),
        b"plain\na\xe7\xe3o\nl\xc3\xa1\n\xf0\x9f\x98\nend".as_slice(),
    )
    .unwrap();
    let out = run(
        &dir,
        r#"import std.fs;
import std.io;

void main() {
    fs.File f = try fs.open("data.txt") else { panic("open"); }
    u8[32] buffer = {};
    for (_ in 0..5) {
        switch (fs.read_line(&f, &buffer)) {
            case ok line: io.println("[{line}]");
            case err fs.Error.NotText: io.println("not text");
            case err _: io.println("other");
        }
    }
}
"#,
        b"",
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out, "[plain]\nnot text\n[lá]\nnot text\n[end]\n");
}

#[test]
fn a_line_longer_than_the_buffer_ends_at_a_whole_letter() {
    let dir = folder("long");
    let line = "aç日😀b\n";
    std::fs::write(dir.join("data.txt"), line.repeat(12)).unwrap();
    let out = run(
        &dir,
        r#"import std.fs;
import std.io;

void main() {
    fs.File f = try fs.open("data.txt") else { panic("open"); }
    for (i in 0..12) {
        u8[12] space = {};
        usize n = usize(i);
        str s = try fs.read_line(&f, &space[0..n]) else { panic("read"); }
        io.println("{s}");
        str t = io.read_line(&space[0..n]);
        io.println("{t}");
    }
}
"#,
        line.repeat(12).as_bytes(),
    );
    let whole = [
        "",
        "a",
        "a",
        "aç",
        "aç",
        "aç",
        "aç日",
        "aç日",
        "aç日",
        "aç日",
        "aç日😀",
        "aç日😀b",
    ];
    let _ = std::fs::remove_dir_all(&dir);
    let twice: Vec<&str> = whole.iter().flat_map(|w| [*w, *w]).collect();
    assert_eq!(out.lines().collect::<Vec<_>>(), twice);
}

#[test]
fn a_typed_line_shows_a_mark_for_each_wrong_byte() {
    let dir = folder("typed");
    let out = run(
        &dir,
        r#"import std.io;

void main() {
    u8[8] buffer = {};
    for (_ in 0..3) {
        str s = io.read_line(&buffer);
        io.println("[{s}]");
    }
    str t = io.ask_str("name: ", &buffer);
    io.println("[{t}]");
}
"#,
        b"a\xe7\xe3o\n\xff\xfe\n1234567\xc3\xa7\nl\xc3\xa1\xc3\n",
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out, "[a??o]\n[??]\n[1234567]\nname: [lá?]\n");
}
