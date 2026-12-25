//! SC-004: a breakpoint on a line of the Grizzly source stops on that line,
//! with the parameters and the locals of the function visible; and FEAT-058:
//! the values are shown as Grizzly writes them, with the scripts of
//! `src/rt/debug/`. The debugger
//! is `gdb`, or `lldb` on macOS when `gdb` is not installed. On Windows the
//! program is built with GCC for `gdb`. Skipped when no debugger is installed,
//! unless GRIZZLY_DEBUGGER_REQUIRED is set (the candidate workflow), and
//! GRIZZLY_BIN tests an installed compiler instead of the one Cargo built,
//! with the scripts its installation brought in `share/grizzly/debug`.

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

/// The scripts of the installation when GRIZZLY_BIN names an installed
/// compiler, otherwise those of the source.
fn scripts() -> PathBuf {
    if let Some(bin) = std::env::var_os("GRIZZLY_BIN") {
        let bin = PathBuf::from(bin);
        let installed = bin
            .parent()
            .and_then(Path::parent)
            .map(|prefix| prefix.join("share/grizzly/debug"));
        if let Some(dir) = installed.filter(|dir| dir.is_dir()) {
            return dir;
        }
        if std::env::var_os("GRIZZLY_DEBUGGER_REQUIRED").is_some() {
            panic!(
                "the installation of {} has no share/grizzly/debug",
                bin.display()
            );
        }
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/rt/debug")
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
    let debug = scripts();
    let out = match debugger {
        // On Linux the program carries the GDB script itself; GDB runs it
        // from a folder in its safe path. Elsewhere it is loaded by hand.
        Debugger::Gdb if cfg!(target_os = "linux") => Command::new("gdb")
            .args([
                "-q",
                "-batch",
                "-nx",
                "-iex",
                "set auto-load safe-path /",
                "-x",
            ])
            .arg(script)
            .arg(exe)
            .output(),
        // The script is sourced from the commands file, with forward
        // slashes: Windows builds of gdb split a quoted argument at its
        // spaces and read backslashes as escapes.
        Debugger::Gdb => {
            let source = debug.join("grizzly_gdb.py").display().to_string();
            let commands = std::fs::read_to_string(script).unwrap();
            std::fs::write(
                script,
                format!("source {}\n{commands}", source.replace('\\', "/")),
            )
            .unwrap();
            Command::new("gdb")
                .args(["-q", "-batch", "-nx", "-x"])
                .arg(script)
                .arg(exe)
                .output()
        }
        Debugger::Lldb => Command::new("lldb")
            .args(["--batch", "--no-lldbinit", "-O"])
            .arg(format!(
                "command script import {}",
                debug.join("grizzly_lldb.py").display()
            ))
            .arg("--source")
            .arg(script)
            .arg(exe)
            .output(),
    }
    .unwrap();
    text_of(out.stdout) + &text_of(out.stderr)
}

/// What a debugger wrote. GDB on Windows writes in the code page of the
/// system, whose letters of Western Europe have the numbers of Unicode.
fn text_of(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|e| e.as_bytes().iter().map(|&b| char::from(b)).collect())
}

/// Builds a program of `tests/debugger` for the debugger, runs `commands`
/// in it and gives what the debugger wrote; `None` when the test is skipped.
fn debug(name: &str, commands: impl Fn(Debugger) -> String) -> Option<(Debugger, String)> {
    let Some(debugger) = debugger() else {
        skip("neither gdb nor lldb is installed");
        return None;
    };
    let src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/debugger")
        .join(format!("{name}.grz"));
    let exe = std::env::temp_dir().join(format!(
        "grizzly-debugger-{name}-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    let mut build = Command::new(compiler());
    if cfg!(windows) {
        // Clang on Windows writes CodeView debug information, which gdb does
        // not read; gdb is checked there with MinGW GCC.
        if Command::new("gcc").arg("--version").output().is_err() {
            skip("gcc is not installed");
            return None;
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
    let script_file = exe.with_extension("dbg");
    std::fs::write(&script_file, commands(debugger)).unwrap();
    let text = run_debugger(debugger, &script_file, &exe);
    let _ = std::fs::remove_file(&exe);
    let _ = std::fs::remove_dir_all(exe.with_extension("dSYM"));
    let _ = std::fs::remove_file(&script_file);
    if text.contains("ptrace") && text.contains("not permitted") {
        skip("the system does not allow gdb to run programs");
        return None;
    }
    Some((debugger, text))
}

#[test]
fn breakpoint_on_a_grizzly_line() {
    let Some((debugger, text)) = debug("stop_in_function", script) else {
        return;
    };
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

const LINE_OF_PRINT: u32 = 26;

#[test]
fn values_are_shown_as_grizzly() {
    let Some((debugger, text)) = debug("values", |d| {
        match d {
        Debugger::Gdb => format!("break values.grz:{LINE_OF_PRINT}\nrun\nbt full\n"),
        Debugger::Lldb => format!(
            "breakpoint set --file values.grz --line {LINE_OF_PRINT}\nrun\nframe variable\nkill\nquit\n"
        ),
    }
    }) else {
        return;
    };
    for want in [
        "small = 7",
        "neg = -3",
        "name = \"bear\"",
        "arr = [1, 2, 3]",
        "view = [1, 2, 3]",
        "got = 1",
        "nothing = none",
        "c = Color.Green",
        "s = Shape.Circle(3)",
        "h = 2",
        "bad = error(Err.Bad)",
    ] {
        assert!(text.contains(want), "no `{want}`:\n{text}");
    }
    // GDB leaves the temporaries of the C out of the locals.
    if debugger == Debugger::Gdb {
        assert!(!text.contains("grz_t1 ="), "a temporary is shown:\n{text}");
    }
}

const LINE_OF_CALLS: u32 = 13;

/// Letters, functions and closures (Chapter 22). GDB in the `C` locale does
/// not write the letters outside ASCII, and shows the number.
#[test]
fn functions_and_letters_are_shown_as_grizzly() {
    let Some((debugger, text)) = debug("functions", |d| {
        match d {
        Debugger::Gdb => format!("break functions.grz:{LINE_OF_CALLS}\nrun\nbt full\n"),
        Debugger::Lldb => format!(
            "breakpoint set --file functions.grz --line {LINE_OF_CALLS}\nrun\nframe variable\nkill\nquit\n"
        ),
    }
    }) else {
        return;
    };
    assert!(
        text.contains("letter = 'ã'") || text.contains("letter = rune 227"),
        "{text}"
    );
    for want in [
        "next = 'b'",
        "named = fn functions_twice",
        "lent = closure of main",
        "kept = closure of main",
    ] {
        assert!(text.contains(want), "no `{want}`:\n{text}");
    }
    if debugger == Debugger::Gdb {
        assert!(!text.contains("grz_env"), "a temporary is shown:\n{text}");
    }
}

const LINE_OF_REFERENCE: u32 = 11;

/// FEAT-089: a reference to one value is a C pointer, and the debugger
/// shows the value it points to.
#[test]
fn a_reference_shows_its_value() {
    let Some((_, text)) = debug("references", |d| {
        match d {
        Debugger::Gdb => format!("break references.grz:{LINE_OF_REFERENCE}\nrun\nprint *r\n"),
        Debugger::Lldb => format!(
            "breakpoint set --file references.grz --line {LINE_OF_REFERENCE}\nrun\nframe variable *r\nkill\nquit\n"
        ),
    }
    }) else {
        return;
    };
    assert!(text.contains("= 42"), "no `= 42`:\n{text}");
}
