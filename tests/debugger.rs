//! SC-004: a breakpoint on a line of the Grizzly source stops on that line,
//! with the parameters and the locals of the function visible. The debugger
//! is `gdb`, or `lldb` on macOS when `gdb` is not installed. On Windows the
//! program is built with GCC for `gdb`. Skipped when no debugger is installed,
//! unless GRIZZLY_DEBUGGER_REQUIRED is set (the candidate workflow), and
//! GRIZZLY_BIN tests an installed compiler instead of the one Cargo built.

use std::path::{Path, PathBuf};
use std::process::Command;

const LINE_OF_RETURN: u32 = 5;
const LINE_OF_CALL: u32 = 9;

#[derive(Clone, Copy, PartialEq)]
enum Debugger {
    Gdb,
    Lldb,
}

fn installed(program: &str) -> bool {
    Command::new(program).arg("--version").output().is_ok()
}

fn debugger() -> Option<Debugger> {
    if installed("gdb") {
        Some(Debugger::Gdb)
    } else if cfg!(target_os = "macos") && installed("lldb") {
        Some(Debugger::Lldb)
    } else {
        None
    }
}

/// Skips the test with a reason, or fails it when a debugger is required.
fn skip(reason: &str) {
    if std::env::var_os("GRIZZLY_DEBUGGER_REQUIRED").is_some() {
        panic!("{reason}, and GRIZZLY_DEBUGGER_REQUIRED is set");
    }
    eprintln!("{reason}; skipping");
}

fn compiler() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

fn script(debugger: Debugger) -> String {
    match debugger {
        Debugger::Gdb => {
            format!("break stop_in_function.grz:{LINE_OF_RETURN}\nrun\ninfo args\nprint c\nbt\n")
        }
        Debugger::Lldb => format!(
            "breakpoint set --file stop_in_function.grz --line {LINE_OF_RETURN}\nrun\nframe variable\nbt\nkill\nquit\n"
        ),
    }
}

fn run_debugger(debugger: Debugger, script: &Path, exe: &Path) -> String {
    let out = match debugger {
        Debugger::Gdb => Command::new("gdb")
            .args(["-q", "-batch", "-nx", "-x"])
            .arg(script)
            .arg(exe)
            .output(),
        Debugger::Lldb => Command::new("lldb")
            .args(["--batch", "--no-lldbinit", "--source"])
            .arg(script)
            .arg(exe)
            .output(),
    }
    .unwrap();
    String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr)
}

#[test]
fn breakpoint_on_a_grizzly_line() {
    let Some(debugger) = debugger() else {
        skip("neither gdb nor lldb is installed");
        return;
    };
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/debugger/stop_in_function.grz");
    let exe = std::env::temp_dir().join(format!(
        "grizzly-debugger-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    let mut build = Command::new(compiler());
    if cfg!(windows) {
        // Clang on Windows writes CodeView debug information, which gdb does
        // not read; gdb is checked there with MinGW GCC.
        if Command::new("gcc").arg("--version").output().is_err() {
            skip("gcc is not installed");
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
    let commands = exe.with_extension("dbg");
    std::fs::write(&commands, script(debugger)).unwrap();
    let text = run_debugger(debugger, &commands, &exe);
    let _ = std::fs::remove_file(&exe);
    let _ = std::fs::remove_dir_all(exe.with_extension("dSYM"));
    let _ = std::fs::remove_file(&commands);
    if text.contains("ptrace") && text.contains("not permitted") {
        skip("the system does not allow gdb to run programs");
        return;
    }
    assert!(
        text.contains(&format!("stop_in_function.grz:{LINE_OF_RETURN}")),
        "did not stop on line {LINE_OF_RETURN}:\n{text}"
    );
    assert!(text.contains("a = 2") && text.contains("b = 3"), "{text}");
    let local = match debugger {
        Debugger::Gdb => "$1 = 5",
        Debugger::Lldb => "c = 5",
    };
    assert!(text.contains(local), "local `c` is not 5:\n{text}");
    assert!(
        text.contains(&format!("stop_in_function.grz:{LINE_OF_CALL}")),
        "the caller is not on line {LINE_OF_CALL}:\n{text}"
    );
}
