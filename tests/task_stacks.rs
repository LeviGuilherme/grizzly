//! The addresses of several stacks are asked from the system at once
//! (IMP-126). After a burst of tasks the program gives back their memory and
//! their addresses; it runs where the system refuses a row of stacks, with
//! one stack at a time; and a task that goes past the end of its stack, with
//! the stacks of other tasks beside it, gets the trap `stack` at its line.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

/// Each test builds into a folder of its own: two of them use one program.
fn build(name: &str, test: &str) -> (PathBuf, PathBuf) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("task_stacks")
        .join(format!("{name}.grz"));
    let dir =
        std::env::temp_dir().join(format!("grizzly-task-stacks-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join(if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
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
    (dir, exe)
}

#[cfg(target_os = "linux")]
fn kib(status: &str, field: &str) -> u64 {
    status
        .lines()
        .find_map(|l| l.strip_prefix(field))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or_else(|| panic!("{field} of the program"))
}

#[test]
fn a_burst_of_tasks_gives_back_what_it_took() {
    let (dir, exe) = build("burst", "burst");
    let mut child = Command::new(&exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"3000\n").unwrap();
    stdin.flush().unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line.trim(), "3000");

    // The program waits for a line, with every task ended.
    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string(format!("/proc/{}/status", child.id())).unwrap();
        let (most, now, memory) = (
            kib(&status, "VmPeak:"),
            kib(&status, "VmSize:"),
            kib(&status, "VmRSS:"),
        );
        // 3000 stacks at once are 6 GiB of addresses. The stacks that are
        // kept and one row are about 700 MiB, and the memory about 5 MiB.
        assert!(most > 5 << 20, "the most addresses were {most} KiB");
        assert!(now < 2 << 20, "the addresses are {now} KiB after the burst");
        assert!(
            memory < 16 << 10,
            "the memory is {memory} KiB after the burst"
        );
    }
    stdin.write_all(b"\n").unwrap();
    drop(stdin);
    assert!(child.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Whether the program, with that many tasks asleep at once, runs to its end
/// with no more than `limit` KiB of addresses.
#[cfg(target_os = "linux")]
fn runs_within(exe: &Path, tasks: u32, limit: u64) -> bool {
    let out = Command::new("sh")
        .arg("-c")
        .arg(format!(
            "ulimit -v {limit} && printf '{tasks}\\n\\n' | \"$0\"",
        ))
        .arg(exe)
        .env("MALLOC_ARENA_MAX", "1")
        .stderr(Stdio::null())
        .output()
        .unwrap();
    out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == tasks.to_string()
}

/// The least limit of addresses, in KiB, the program runs within, to 4 MiB.
#[cfg(target_os = "linux")]
fn least(exe: &Path, tasks: u32) -> u64 {
    let (mut no, mut yes) = (0u64, 4 << 20);
    assert!(runs_within(exe, tasks, yes), "{tasks} tasks within 4 GiB");
    while yes - no > 4 << 10 {
        let middle = (no + yes) / 2;
        if runs_within(exe, tasks, middle) {
            yes = middle;
        } else {
            no = middle;
        }
    }
    yes
}

#[cfg(target_os = "linux")]
#[test]
fn a_row_that_is_refused_is_asked_stack_by_stack() {
    let (dir, exe) = build("burst", "refused");
    // The rows of 4, 8, 16, 32 and 64 stacks hold 124 tasks, and the next
    // row would be 128 MiB of addresses for the one task left. Asked alone,
    // its stack is 2 MiB: 125 tasks fit in about 250 MiB over what one task
    // needs, and not in less than 376 MiB if only whole rows were asked.
    let one = least(&exe, 1);
    let many = least(&exe, 125);
    assert!(
        many - one < 313 << 10,
        "125 tasks need {} KiB of addresses over one task",
        many - one
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_end_of_a_stack_beside_others() {
    let (dir, exe) = build("deep", "deep");
    let out = Command::new(&exe).output().unwrap();
    assert_eq!(out.status.code(), Some(101));
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(
        message.contains("trap: stack") && message.contains("deep.grz:24"),
        "{message}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
