//! BUG-024: a program in a real Windows console shows its accented text as
//! written, reads accented answers typed into the console, and leaves the
//! console with its own code page. `tests/console/console.ps1` runs the
//! program of `tests/console/ask.grz` in a console of its own and types into
//! it. Only on Windows: elsewhere a terminal takes the bytes as they are.
//! GRIZZLY_BIN tests an installed compiler instead of the one Cargo built.

use std::path::{Path, PathBuf};
use std::process::Command;

fn compiler() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

#[test]
fn accented_text_in_the_windows_console() {
    if !cfg!(windows) {
        eprintln!("not Windows; skipping");
        return;
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/console");
    let work = std::env::temp_dir().join(format!("grizzly-console-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    for release in [false, true] {
        let program = work.join(if release {
            "ask-release.exe"
        } else {
            "ask.exe"
        });
        let mut build = Command::new(compiler());
        build
            .arg("build")
            .arg(here.join("ask.grz"))
            .arg("-o")
            .arg(&program);
        if release {
            build.arg("--release");
        }
        let built = build.output().unwrap();
        assert!(
            built.status.success(),
            "build failed:\n{}",
            String::from_utf8_lossy(&built.stderr)
        );
        let run = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(here.join("console.ps1"))
            .arg("-Program")
            .arg(&program)
            .arg("-Work")
            .arg(work.join(if release { "release" } else { "development" }))
            .output()
            .unwrap();
        let out = String::from_utf8_lossy(&run.stdout);
        let err = String::from_utf8_lossy(&run.stderr);
        println!("{out}");
        assert!(
            run.status.success(),
            "the console check failed (release: {release}):\n{out}\n{err}"
        );
    }
    let _ = std::fs::remove_dir_all(&work);
}
