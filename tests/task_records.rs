//! The record of a task that ended serves the next one (IMP-121): a program
//! that starts and joins a thousand tasks many times, with records of two
//! sizes, gives the right sum, and on Linux its peak of memory does not grow
//! with the number of threads that ran the owner of the groups.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

#[test]
fn the_records_of_one_round_serve_the_next() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("task_records")
        .join("records.grz");
    let dir = std::env::temp_dir().join(format!("grizzly-task-records-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join(if cfg!(windows) {
        "records.exe"
    } else {
        "records"
    });
    let built = Command::new(bin())
        .args([
            "build",
            source.to_str().unwrap(),
            "-o",
            exe.to_str().unwrap(),
            "--release",
        ])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );

    let mut child = Command::new(&exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"400\n").unwrap();
    stdin.flush().unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    // 200 rounds of a thousand tasks that add 1 and 200 that add 6.
    assert_eq!(line.trim(), "1400000");

    // The program waits for a line: its peak is the one of the rounds.
    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string(format!("/proc/{}/status", child.id())).unwrap();
        let peak: u64 = status
            .lines()
            .find_map(|l| l.strip_prefix("VmHWM:"))
            .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
            .expect("the peak of memory of the program");
        // On four threads it stays near 3100 KiB; with every record asked
        // from the C library and freed again it passes 6000.
        assert!(peak < 4500, "the peak of memory is {peak} KiB");
    }
    stdin.write_all(b"\n").unwrap();
    drop(stdin);
    assert!(child.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(&dir);
}
