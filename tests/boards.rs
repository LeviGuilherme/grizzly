//! Programs for the two chips (`specs/037-boards`): what a case of the suite
//! cannot hold, and the parts of their runtime that run on the computer too.

use std::path::Path;
use std::process::Command;

/// A chip has no C library: its texts of numbers are the ones of the
/// computer, and the numbers of its texts too.
#[test]
fn numbers_and_texts_are_the_ones_of_the_computer() {
    if !cfg!(target_os = "linux") {
        // The C library of Windows and the one of macOS write some numbers
        // in another way.
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let program = std::env::temp_dir().join(format!("grizzly-decimal-{}", std::process::id()));
    let cc = grizzly::toolchain::find().expect("a C compiler");
    let built = Command::new(&cc.cmd[0])
        .args(&cc.cmd[1..])
        .args(["-std=gnu11", "-O2", "-Wall", "-I"])
        .arg(root.join("src/rt"))
        .arg(root.join("tests/boards/decimal/decimal.c"))
        .arg("-o")
        .arg(&program)
        .output()
        .expect("the C compiler runs");
    assert!(built.status.success(), "{built:?}");
    let ran = Command::new(&program).output().expect("the program runs");
    let _ = std::fs::remove_file(&program);
    assert!(ran.status.success(), "{ran:?}");
}

fn grizzly(args: &[&str]) -> (i32, String, String) {
    let ran = Command::new(env!("CARGO_BIN_EXE_grizzly"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .expect("grizzly runs");
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n");
    (
        ran.status.code().unwrap_or(-1),
        text(&ran.stdout),
        text(&ran.stderr),
    )
}

const LISTED: &str = "tests/etapa-8/pass/r11-listing/app";

/// `grizzly check --unsafe` (Chapter 30): each `unsafe` with its place, the
/// ones of a dependency under its name, and none of the library.
#[test]
fn every_unsafe_is_listed() {
    let (code, out, _) = grizzly(&["check", "--unsafe", LISTED]);
    assert_eq!(code, 0);
    let want = "\
main.grz:10   unsafe wire.half(8)

wire
lib.grz:6     unsafe u32 half
lib.grz:12    unsafe half(n / 2)

2 unsafe expressions in 2 packages
";
    assert_eq!(out, want);
}

#[test]
fn every_unsafe_is_listed_in_json() {
    let (code, _, out) = grizzly(&["check", "--unsafe", "--format", "json", LISTED]);
    assert_eq!(code, 0);
    let lines: Vec<&str> = out.lines().filter(|l| l.contains("\"unsafe\"")).collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(lines[1].contains("wire/src/lib.grz"), "{out}");
    assert!(lines[1].contains("\"line\":6"), "{out}");
}

#[test]
fn a_program_with_errors_is_not_listed() {
    let case = "tests/etapa-8/fail/r07-call-not-marked.grz";
    let (code, out, err) = grizzly(&["check", "--unsafe", case]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("E0801"), "{err}");
}

/// `--target` names what the program is for, and wins over the project file.
#[test]
fn the_options_of_a_target() {
    let program = "tests/etapa-8/pass/r14-at.grz";
    let (code, _, err) = grizzly(&["check", "--target", "z80", program]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("esp32s3"), "{err}");
    let (code, _, _) = grizzly(&["test", "--target", "esp32s3", program]);
    assert_eq!(code, 2);
    let (code, _, _) = grizzly(&["check", "--port", "COM3", program]);
    assert_eq!(code, 2);
    let (code, _, _) = grizzly(&["build", "--unsafe", program]);
    assert_eq!(code, 2);
    // The program uses `std.io`, which only the computer has.
    let (code, _, err) = grizzly(&["check", "--target", "esp32s3", program]);
    assert_eq!(code, 1);
    assert!(err.contains("E0305"), "{err}");
    let (code, _, _) = grizzly(&["check", "--target", "host", program]);
    assert_eq!(code, 0);
}
