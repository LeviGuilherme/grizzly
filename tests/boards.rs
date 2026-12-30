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
