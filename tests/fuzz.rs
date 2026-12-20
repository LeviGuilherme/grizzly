//! `grizzly test --fuzz` (Chapter 20, `specs/022-integration-tests-and-fuzzing`
//! R3): the search finds the defect of the book's example and reduces it,
//! stops at `--seconds` on a function without one, saves a hang, and refuses
//! what it cannot do. Each test works in a package of its own.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

/// The book's packet reader (Chapter 20), with or without its defect: it
/// believes the size the packet declares.
fn packet(checked: bool) -> String {
    let check = if checked {
        "    if (packet.len() - 3 < size) {\n        return PacketError.BadHeader;\n    }\n"
    } else {
        ""
    };
    format!(
        "pub enum PacketError {{\n    BadHeader,\n}}\n\npub u32!PacketError sum(const u8[] packet) {{\n    if (packet.len() < 3 || packet[0] != 'G' || packet[1] != 'Z') {{\n        return PacketError.BadHeader;\n    }}\n    usize size = packet[2];\n{check}    u32 total = 0;\n    for (b in packet[3..3 + size]) {{\n        total += b;\n    }}\n    return total;\n}}\n\n@test\nvoid sum_survives_anything(const u8[] data) {{\n    _ = sum(data);\n}}\n"
    )
}

/// A library `wire` with `src/lib.grz`, in a folder of its own.
fn package(name: &str, lib: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("grizzly-fuzz-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("grizzly.toml"),
        "[package]\nname = \"wire\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/lib.grz"), lib).unwrap();
    dir
}

fn grizzly(dir: &Path, args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

/// Whether the C compiler the tests use is Clang: `CC` when it is set, as
/// in the GCC run of CI, where only the refusal is tested.
fn clang() -> bool {
    match std::env::var("CC") {
        Ok(cc) if !cc.is_empty() => Command::new(&cc)
            .arg("--version")
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("clang")),
        _ => true,
    }
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn shown(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn the_search_finds_the_defect_of_the_book_and_reduces_it() {
    if !clang() {
        return;
    }
    let dir = package("finds", &packet(false));
    let out = grizzly(
        &dir,
        &[
            "test",
            ".",
            "--fuzz",
            "sum_survives_anything",
            "--seconds",
            "120",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "{}", shown(&out));
    let text = stdout(&out);
    assert!(text.contains("trap: bounds at "), "{text}");
    assert!(
        text.contains("input saved to tests/inputs/sum_survives_anything/001"),
        "{text}"
    );
    // `G`, `Z` and a size past the end: nothing shorter fails this way.
    let saved = std::fs::read(dir.join("tests/inputs/sum_survives_anything/001")).unwrap();
    assert_eq!(saved.len(), 3, "{saved:?}");
    assert_eq!(&saved[..2], b"GZ");
    assert!(saved[2] > 0);
    // From then on, every `grizzly test` runs it.
    let out = grizzly(&dir, &["test", "."]);
    assert_eq!(out.status.code(), Some(1), "{}", shown(&out));
    assert!(stdout(&out).contains("input tests/inputs/sum_survives_anything/001"));
    // The fix makes the saved input pass.
    std::fs::write(dir.join("src/lib.grz"), packet(true)).unwrap();
    let out = grizzly(&dir, &["test", "."]);
    assert_eq!(out.status.code(), Some(0), "{}", shown(&out));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_search_ends_at_its_seconds_when_nothing_fails() {
    if !clang() {
        return;
    }
    let dir = package("clean", &packet(true));
    let out = grizzly(
        &dir,
        &[
            "test",
            ".",
            "--fuzz",
            "wire.sum_survives_anything",
            "--seconds",
            "2",
        ],
    );
    assert_eq!(out.status.code(), Some(0), "{}", shown(&out));
    assert!(stdout(&out).contains("no input made it fail"));
    assert!(!dir.join("tests/inputs").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_input_that_never_ends_is_saved_as_a_hang() {
    if !clang() {
        return;
    }
    let lib = "@test\nvoid spins(const u8[] data) {\n    if (data.len() > 0 && data[0] == 'H') {\n        u32 i = 0;\n        while (true) {\n            i = wrap(i + 1);\n        }\n    }\n}\n";
    let dir = package("hang", lib);
    let out = grizzly(&dir, &["test", ".", "--fuzz", "spins", "--seconds", "120"]);
    assert_eq!(out.status.code(), Some(1), "{}", shown(&out));
    assert!(stdout(&out).contains("hang: "), "{}", shown(&out));
    assert_eq!(
        std::fs::read(dir.join("tests/inputs/spins/001")).unwrap(),
        b"H"
    );
    // `grizzly test` gives the saved input its second, and goes on.
    let out = grizzly(&dir, &["test", "."]);
    assert_eq!(out.status.code(), Some(1), "{}", shown(&out));
    assert!(stdout(&out).contains("hang: "));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_the_search_cannot_do_is_a_usage_error() {
    let dir = package("usage", &packet(true));
    for args in [
        &["test", ".", "--fuzz", "nothing"][..],
        &["test", ".", "--seconds", "5"],
        &[
            "test",
            ".",
            "--fuzz",
            "sum_survives_anything",
            "--max-len",
            "0",
        ],
        &["build", ".", "--fuzz", "sum_survives_anything"],
    ] {
        let out = grizzly(&dir, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", shown(&out));
    }
    // GCC has no coverage guards; where `gcc` is really GCC, it is refused.
    let gcc = Command::new("gcc").arg("--version").output();
    if gcc
        .is_ok_and(|o| o.status.success() && !String::from_utf8_lossy(&o.stdout).contains("clang"))
    {
        let out = Command::new(bin())
            .args(["test", ".", "--fuzz", "sum_survives_anything"])
            .current_dir(&dir)
            .env("CC", "gcc")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{}", shown(&out));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
