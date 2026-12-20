//! The JSON form of diagnostics and traps (IMP-046,
//! `specs/020-diagnostics-and-tools/contracts/json.md`): every `fail/` case
//! of the suite gives through `--format json` the codes, files and lines of
//! the text form (SC-001), every line is a JSON object of the contract, and a
//! trap of a running program becomes an object.

use std::path::{Path, PathBuf};
use std::process::Command;

use grizzly::json::Json;

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

/// What to check for a case: the file, or the package of a folder (the one
/// whose entry starts with the case's directives, in a folder of packages).
fn target(case: &Path) -> PathBuf {
    if case.is_file() || case.join("grizzly.toml").is_file() {
        return case.to_path_buf();
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(case)
        .map(|r| r.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    dirs.sort();
    for d in dirs {
        if !d.join("grizzly.toml").is_file() {
            continue;
        }
        for entry in ["src/main.grz", "src/lib.grz"] {
            let text = std::fs::read_to_string(d.join(entry)).unwrap_or_default();
            if text.starts_with("// expect-") {
                return d;
            }
        }
    }
    case.to_path_buf()
}

fn cases() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut out = Vec::new();
    let mut stages: Vec<PathBuf> = std::fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    stages.sort();
    for stage in stages {
        let fail = stage.join("fail");
        let Ok(entries) = std::fs::read_dir(&fail) else {
            continue;
        };
        let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        entries.sort();
        for e in entries {
            if e.is_dir() || e.extension().is_some_and(|x| x == "grz") {
                out.push(e);
            }
        }
    }
    out
}

/// The (code, file, line) of each diagnostic of the text form.
fn text_errors(stderr: &str) -> Vec<(String, String, usize)> {
    let mut out = Vec::new();
    let mut code = None;
    for line in stderr.lines() {
        if let Some(rest) = line.strip_prefix("error[") {
            code = rest.split(']').next().map(str::to_string);
        } else if let Some(rest) = line.trim_start().strip_prefix("--> ") {
            let mut parts = rest.rsplitn(3, ':');
            let _col = parts.next();
            let line: usize = parts.next().and_then(|l| l.parse().ok()).unwrap_or(0);
            let file = parts.next().unwrap_or("").to_string();
            if let Some(c) = code.take() {
                out.push((c, file, line));
            }
        }
    }
    out
}

const DIAGNOSTIC_FIELDS: [&str; 13] = [
    "kind",
    "severity",
    "code",
    "file",
    "line",
    "column",
    "end_line",
    "end_column",
    "message",
    "label",
    "notes",
    "helps",
    "fixes",
];

fn json_lines(stderr: &str) -> Vec<Json> {
    stderr
        .lines()
        .map(|l| Json::parse(l).unwrap_or_else(|e| panic!("not JSON: {e}: {l}")))
        .collect()
}

#[test]
fn every_failing_case_gives_the_same_codes_and_lines_in_json() {
    let mut checked = 0;
    let mut differ = Vec::new();
    for case in cases() {
        let what = target(&case);
        let text = Command::new(bin())
            .arg("check")
            .arg(&what)
            .output()
            .unwrap();
        let json = Command::new(bin())
            .args(["check", "--format", "json"])
            .arg(&what)
            .output()
            .unwrap();
        assert_eq!(text.status.code(), json.status.code(), "{}", case.display());
        let want = text_errors(&String::from_utf8_lossy(&text.stderr));
        let lines = json_lines(&String::from_utf8_lossy(&json.stderr));
        assert_eq!(
            lines
                .first()
                .and_then(|v| v.get("kind"))
                .and_then(Json::as_str),
            Some("start"),
            "{}",
            case.display()
        );
        assert_eq!(
            lines
                .last()
                .and_then(|v| v.get("kind"))
                .and_then(Json::as_str),
            Some("end"),
            "{}",
            case.display()
        );
        let mut got = Vec::new();
        for v in &lines {
            if v.get("kind").and_then(Json::as_str) != Some("diagnostic") {
                continue;
            }
            for field in DIAGNOSTIC_FIELDS {
                assert!(v.get(field).is_some(), "{}: no `{field}`", case.display());
            }
            got.push((
                v.get("code").and_then(Json::as_str).unwrap().to_string(),
                v.get("file").and_then(Json::as_str).unwrap().to_string(),
                v.get("line").and_then(Json::as_usize).unwrap(),
            ));
        }
        if got != want {
            differ.push(format!("{}: text {want:?}, json {got:?}", case.display()));
        }
        checked += 1;
    }
    assert!(checked > 100, "only {checked} cases found");
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

#[test]
fn a_trap_of_a_running_program_is_an_object() {
    let dir = std::env::temp_dir().join(format!("grizzly-json-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("trap.grz");
    std::fs::write(
        &src,
        "void main() {\n    u8 a = 200;\n    u8 b = 100;\n    u8 c = a + b;\n}\n",
    )
    .unwrap();
    let out = Command::new(bin())
        .args(["run", "--format", "json"])
        .arg(&src)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(101));
    let lines = json_lines(&String::from_utf8_lossy(&out.stderr));
    let trap = lines
        .iter()
        .find(|v| v.get("kind").and_then(Json::as_str) == Some("trap"))
        .expect("no trap object");
    assert_eq!(trap.get("trap").and_then(Json::as_str), Some("overflow"));
    assert_eq!(trap.get("line").and_then(Json::as_usize), Some(4));
    assert!(trap
        .get("file")
        .and_then(Json::as_str)
        .is_some_and(|f| f.ends_with("trap.grz")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn without_format_the_text_does_not_change() {
    let case = cases().into_iter().next().unwrap();
    let a = Command::new(bin())
        .arg("check")
        .arg(&case)
        .output()
        .unwrap();
    let b = Command::new(bin())
        .args(["check", "--format", "text"])
        .arg(&case)
        .output()
        .unwrap();
    assert_eq!(a.stderr, b.stderr);
    assert!(String::from_utf8_lossy(&a.stderr).contains("error["));
}
