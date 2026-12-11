//! SC-004: a `gdb` breakpoint on a line of the Grizzly source stops on that
//! line, with the parameters and the locals of the function visible. Skipped
//! when `gdb` is not installed. On Windows the program is built with GCC.

use std::path::Path;
use std::process::Command;

fn has_gdb() -> bool {
    Command::new("gdb").arg("--version").output().is_ok()
}

#[test]
fn breakpoint_on_a_grizzly_line() {
    if !has_gdb() {
        eprintln!("gdb is not installed; skipping");
        return;
    }
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/debugger/stop_in_function.grz");
    let exe = std::env::temp_dir().join(format!(
        "grizzly-debugger-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    let mut build = Command::new(env!("CARGO_BIN_EXE_grizzly"));
    if cfg!(windows) {
        // Clang on Windows writes CodeView debug information, which gdb does
        // not read; gdb is checked there with MinGW GCC.
        if Command::new("gcc").arg("--version").output().is_err() {
            eprintln!("gcc is not installed; skipping");
            return;
        }
        build.env("CC", "gcc");
    }
    let out = build
        .arg("build")
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "build failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // The commands go in a file: some Windows builds of gdb split a quoted
    // `-ex` argument at its spaces.
    let script = exe.with_extension("gdb");
    std::fs::write(
        &script,
        "break stop_in_function.grz:5\nrun\ninfo args\nprint c\nbt\n",
    )
    .unwrap();
    let gdb = Command::new("gdb")
        .args(["-q", "-batch", "-nx", "-x"])
        .arg(&script)
        .arg(&exe)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&exe);
    let _ = std::fs::remove_file(&script);
    let text =
        String::from_utf8_lossy(&gdb.stdout).to_string() + &String::from_utf8_lossy(&gdb.stderr);
    if text.contains("ptrace") && text.contains("not permitted") {
        eprintln!("the system does not allow gdb to run programs; skipping");
        return;
    }
    assert!(
        text.contains("stop_in_function.grz:5"),
        "did not stop on line 5:\n{text}"
    );
    assert!(text.contains("a = 2") && text.contains("b = 3"), "{text}");
    assert!(text.contains("$1 = 5"), "local `c` is not 5:\n{text}");
    assert!(
        text.contains("stop_in_function.grz:9"),
        "the caller is not on line 9:\n{text}"
    );
}
