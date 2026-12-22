//! `grizzly help <code>` (FEAT-084, SC-002): every code the compiler can give
//! has an explanation, its failing example gives that code and nothing else,
//! and the fixed one compiles. The examples live in `tests/explain/<code>/`;
//! `docs/tools/explain.py` turns them into the texts the compiler embeds.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every `"Ennnn"` and `"Wnnnn"` written in the compiler's sources.
fn emitted_codes() -> BTreeSet<String> {
    let mut codes = BTreeSet::new();
    let mut stack = vec![root().join("src")];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p.extension().is_none_or(|x| x != "rs") || p.ends_with("explain.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap();
            let b = text.as_bytes();
            for i in 0..b.len().saturating_sub(6) {
                if b[i] == b'"'
                    && (b[i + 1] == b'E' || b[i + 1] == b'W')
                    && b[i + 2..i + 6].iter().all(u8::is_ascii_digit)
                    && b[i + 6] == b'"'
                {
                    codes.insert(text[i + 1..i + 6].to_string());
                }
            }
        }
    }
    codes
}

fn target(side: &Path) -> PathBuf {
    if side.join("app").is_dir() {
        side.join("app")
    } else {
        side.to_path_buf()
    }
}

fn codes_of(stderr: &str) -> BTreeSet<String> {
    stderr
        .lines()
        .filter_map(|l| {
            l.strip_prefix("error[")
                .or_else(|| l.strip_prefix("warning["))
        })
        .filter_map(|l| l.split(']').next())
        .map(str::to_string)
        .collect()
}

#[test]
fn every_code_has_an_explanation_with_examples_that_hold() {
    let mut problems = Vec::new();
    for code in emitted_codes() {
        let dir = root().join("tests/explain").join(&code);
        let help = Command::new(bin()).args(["help", &code]).output().unwrap();
        let text = String::from_utf8_lossy(&help.stdout);
        if !help.status.success() || !text.starts_with(&format!("{code}: ")) {
            problems.push(format!("{code}: no explanation"));
            continue;
        }
        if !dir.join("fail").is_dir() || !dir.join("pass").is_dir() {
            problems.push(format!("{code}: no examples in tests/explain"));
            continue;
        }
        if dir.join("NOT_RUN").is_file() {
            continue;
        }
        // A warning is found by the option that asks for it.
        let extra: &[&str] = if code == "W0001" { &["--docs"] } else { &[] };
        let fail = Command::new(bin())
            .arg("check")
            .arg(target(&dir.join("fail")))
            .args(extra)
            .output()
            .unwrap();
        let got = codes_of(&String::from_utf8_lossy(&fail.stderr));
        if got != BTreeSet::from([code.clone()]) {
            problems.push(format!("{code}: the failing example gives {got:?}"));
        }
        let pass = Command::new(bin())
            .arg("check")
            .arg(target(&dir.join("pass")))
            .args(extra)
            .output()
            .unwrap();
        if !pass.status.success() || !codes_of(&String::from_utf8_lossy(&pass.stderr)).is_empty() {
            problems.push(format!(
                "{code}: the fixed example does not compile:\n{}",
                String::from_utf8_lossy(&pass.stderr)
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn help_names_a_command_and_refuses_what_does_not_exist() {
    let out = Command::new(bin()).args(["help", "test"]).output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("--list"));
    for bad in ["E9999", "frobnicate"] {
        let out = Command::new(bin()).args(["help", bad]).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{bad}");
    }
}
