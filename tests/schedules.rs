//! `grizzly test --schedules` and `--seed` (Chapter 26, rules 11 to 14 of
//! `specs/031-failures-and-orders`): the order that makes a test fail is
//! found, shown and repeated, and no time is waited for.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

fn program(name: &str) -> PathBuf {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    tests.join("schedules").join(name)
}

fn grizzly(dir: &Path, args: &[&str]) -> Output {
    let mut cmd = Command::new(bin());
    cmd.args(args).current_dir(dir).output().unwrap()
}

/// `grizzly test orders.grz` with these arguments: what it writes.
fn orders(args: &[&str]) -> String {
    let file = program("orders.grz");
    let mut all = vec!["test", file.to_str().unwrap()];
    all.extend(args);
    let out = grizzly(&std::env::temp_dir(), &all);
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

/// The tests that an order makes fail do, and the others never.
#[test]
fn the_order_that_fails_is_found_and_repeated() {
    let start = Instant::now();
    let out = orders(&["--schedules", "300"]);
    // The waits of the tests alone are a minute and a half for each order.
    assert!(start.elapsed() < Duration::from_secs(80), "{out}");
    let fails = [
        "loses_a_reading",
        "forgets_what_changed_between_two_locks",
        "waits_for_itself_in_some_order",
        "a_part_that_is_stuck",
        "shows_the_order",
    ];
    assert!(out.contains("\n6 passed, 5 failed\n"), "{out}");
    for name in fails {
        let failed = format!("orders.{name} ... FAILED\n");
        assert!(out.contains(&failed), "{name}\n{out}");
    }
    let at = out.find("loses_a_reading ... FAILED").unwrap();
    let shown = out[at..].lines().nth(2).unwrap().trim();
    let (order, seed) = shown.split_once(" of 300, seed ").expect(shown);
    assert!(order.starts_with("schedule "), "{shown}");
    for _ in 0..3 {
        let again = orders(&["loses_a_reading", "--seed", seed]);
        assert!(again.contains("\n0 passed, 1 failed\n"), "{again}");
        assert!(again.contains(&format!("\n    seed {seed}\n")), "{again}");
    }
}

/// A seed gives the same steps in every system, compiler and build.
#[test]
fn a_seed_is_one_order() {
    for (seed, order) in [
        ("1", "babbcccacbaa"),
        ("2", "abcbaaabcbcc"),
        ("4821", "baabbacaccbc"),
    ] {
        let out = orders(&["shows_the_order", "--seed", seed]);
        assert!(out.contains(&format!(": {order}\n")), "{seed}\n{out}");
    }
}

#[test]
fn a_test_without_tasks_runs_once() {
    let dir = std::env::temp_dir().join(format!("grizzly-schedules-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = program("once.grz");
    let out = grizzly(&dir, &["test", file.to_str().unwrap(), "--schedules", "20"]);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn what_does_not_go_together_is_refused() {
    let file = program("orders.grz");
    let file = file.to_str().unwrap();
    for args in [
        &["test", file, "--schedules", "3", "--seed", "3"][..],
        &["test", file, "--schedules", "0"],
        &["test", file, "--schedules"],
        &["test", file, "--seed", "x"],
        &["test", file, "--schedules", "3", "--list"],
        &["test", file, "--seed", "3", "--fuzz", "shows_the_order"],
        &["check", file, "--schedules", "3"],
    ] {
        let out = grizzly(&std::env::temp_dir(), args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
}
