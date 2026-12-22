//! `grizzly check --watch` (FEAT-029, research.md R3): the command runs once,
//! and again after a file of the program is written.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

#[test]
fn a_write_runs_the_check_again() {
    let dir = std::env::temp_dir().join(format!("grizzly-watch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    std::fs::write(&main, "void main() {\n}\n").unwrap();
    let mut child = Command::new(bin())
        .arg("check")
        .arg(&dir)
        .arg("--watch")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (tx, rx) = mpsc::channel();
    let stderr = child.stderr.take().unwrap();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let wait_for = |what: &str| -> Result<(), String> {
        loop {
            match rx.recv_timeout(Duration::from_secs(30)) {
                Ok(line) if line.contains(what) => return Ok(()),
                Ok(_) => {}
                Err(_) => return Err(format!("no line with `{what}`")),
            }
        }
    };
    let first = wait_for("watching");
    // A change of size is seen even where file times are coarse.
    std::fs::write(&main, "void main() {\n    u32 x = 1\n}\n").unwrap();
    let second = first.and_then(|()| wait_for("error[E0002]"));
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
    second.unwrap();
}

#[test]
fn watch_goes_with_check_run_and_test() {
    let out = Command::new(bin())
        .args(["build", "x.grz", "--watch"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}
