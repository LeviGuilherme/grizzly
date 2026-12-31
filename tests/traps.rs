//! `grizzly check --traps` (FEAT-091): the places a program can still trap,
//! as Chapter 12 shows them. SC-003: for every program of `bench/programs`
//! the count of each kind equals what `bench/evaluate.py` finds in the C.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use grizzly::json::Json;

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn python() -> Option<&'static str> {
    let names: &[&str] = if cfg!(windows) {
        &["python", "python3"]
    } else {
        &["python3", "python"]
    };
    names.iter().copied().find(|p| {
        Command::new(p)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    })
}

fn program(dir: &Path) -> PathBuf {
    let name = dir.file_name().unwrap().to_string_lossy().to_string();
    let file = dir.join(format!("{name}.grz"));
    if file.is_file() {
        file
    } else {
        dir.to_path_buf()
    }
}

/// What `--traps --format json` lists, per kind in the names of the evaluation.
fn listed(p: &Path) -> BTreeMap<String, usize> {
    let out = Command::new(bin())
        .args(["check", "--traps", "--format", "json"])
        .arg(p)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut counts = BTreeMap::new();
    for line in String::from_utf8_lossy(&out.stderr).lines() {
        let v = Json::parse(line).unwrap();
        if v.get("kind").and_then(Json::as_str) != Some("trap_site") {
            continue;
        }
        let kind = match v.get("trap").and_then(Json::as_str).unwrap() {
            "div" => "division",
            "panic" => continue,
            k => k,
        };
        *counts.entry(kind.to_string()).or_insert(0) += 1;
    }
    counts
}

/// What `bench/evaluate.py` counts in the C of `grizzly emit-c`.
fn evaluated(py: &str, p: &Path) -> BTreeMap<String, usize> {
    let c = Command::new(bin()).arg("emit-c").arg(p).output().unwrap();
    assert!(c.status.success());
    let script = "import sys, json\nsys.path.insert(0, 'bench')\nimport evaluate\n\
                  print(json.dumps(evaluate.count_checks(evaluate.program_code(sys.stdin.read()))))";
    let mut child = Command::new(py)
        .args(["-c", script])
        .current_dir(root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child.stdin.take().unwrap().write_all(&c.stdout).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let v = Json::parse(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
    let Json::Obj(members) = v else { panic!() };
    members
        .into_iter()
        .filter_map(|(k, n)| n.as_usize().filter(|n| *n > 0).map(|n| (k, n)))
        .collect()
}

#[test]
fn the_counts_equal_those_of_the_evaluation() {
    let Some(py) = python() else {
        panic!("Python 3 is needed to run bench/evaluate.py");
    };
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root().join("bench/programs"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    assert!(dirs.len() > 5);
    let clang = grizzly::toolchain::find_clang().is_some();
    for d in dirs {
        // Only Clang reads a header of C.
        if !clang && d.join("foreign").is_dir() {
            continue;
        }
        let p = program(&d);
        assert_eq!(listed(&p), evaluated(py, &p), "{}", p.display());
    }
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    p
}

#[test]
fn each_place_has_its_kind_and_line_and_a_proven_program_has_none() {
    let dir = std::env::temp_dir().join(format!("grizzly-traps-{}", std::process::id()));
    let p = write(
        &dir,
        "places.grz",
        "u8 at(const u8[] xs, usize i) {\n    return xs[i];\n}\n\n\
         u32 grow(u32 a) {\n    return a * 10;\n}\n\n\
         void main() {\n    u8[4] xs = {};\n    _ = at(xs, 2);\n    _ = grow(3);\n    panic(\"stop\");\n}\n",
    );
    let out = Command::new(bin())
        .args(["check", "--traps"])
        .arg(&p)
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let rows: Vec<(usize, String)> = text
        .lines()
        .filter(|l| l.contains("places.grz:"))
        .map(|l| {
            let mut parts = l.split_whitespace();
            let place = parts.next().unwrap();
            let line = place.rsplit(':').next().unwrap().parse().unwrap();
            (line, parts.next().unwrap().to_string())
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            (2, "bounds".to_string()),
            (6, "overflow".to_string()),
            (13, "panic".to_string())
        ],
        "{text}"
    );
    assert!(text.contains("3 places can trap"), "{text}");

    let q = write(
        &dir,
        "proven.grz",
        "void main() {\n    u8[4] xs = {};\n    for (i in 0..4) {\n        xs[i] = 1;\n    }\n}\n",
    );
    let out = Command::new(bin())
        .args(["check", "--traps"])
        .arg(&q)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(text.starts_with("0 places can trap, "), "{text}");
    assert!(!text.contains(", 0 were proven"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Runs `check --traps` in `dir`: the exit code, standard output and
/// standard error.
fn traps_in(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(bin())
        .current_dir(dir)
        .args(["check", "--traps"])
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

const READER: &str = "pub u32 grow(u32 a) {\n    return a * 10;\n}\n\n\
     void main() {\n    _ = grow(3);\n}\n";

#[test]
fn a_file_the_program_does_not_import_is_named() {
    let dir = std::env::temp_dir().join(format!("grizzly-left-out-{}", std::process::id()));
    write(&dir, "config-reader.grz", READER);
    write(&dir, "main.grz", "void main() {\n}\n");
    // Other programs, and what a build leaves, are not files of this one.
    for other in ["other", "build", ".cache"] {
        std::fs::create_dir_all(dir.join(other)).unwrap();
    }
    write(&dir.join("other"), "main.grz", "void main() {\n}\n");
    write(&dir.join("other"), "part.grz", READER);
    write(&dir.join("build"), "made.grz", READER);
    write(&dir.join(".cache"), "kept.grz", READER);

    for args in [&["."][..], &[]] {
        let (code, list, warning) = traps_in(&dir, args);
        assert_eq!(code, Some(0));
        assert!(list.starts_with("0 places can trap, "), "{list}");
        assert!(warning.contains("`config-reader.grz`"), "{warning}");
        for name in ["main.grz", "part.grz", "made.grz", "kept.grz"] {
            assert!(!warning.contains(name), "{warning}");
        }
    }

    // The JSON form has it as a message, and the lines stay JSON.
    let (_, _, json) = traps_in(&dir, &[".", "--format", "json"]);
    let named = json.lines().map(|l| Json::parse(l).unwrap()).any(|j| {
        j.get("severity").and_then(Json::as_str) == Some("warning")
            && j.get("message")
                .and_then(Json::as_str)
                .is_some_and(|m| m.contains("config-reader.grz"))
    });
    assert!(named, "{json}");

    // One file was asked for, so nothing was left out.
    let (_, list, warning) = traps_in(&dir, &["config-reader.grz"]);
    assert!(list.contains("1 place can trap"), "{list}");
    assert_eq!(warning, "");

    // Imported, its places are in the list.
    write(
        &dir,
        "main.grz",
        "import config_reader;\n\nvoid main() {\n    _ = config_reader.grow(3);\n}\n",
    );
    let (_, list, warning) = traps_in(&dir, &["."]);
    assert!(list.contains("1 place can trap"), "{list}");
    assert_eq!(warning, "");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_without_a_main_points_to_its_file() {
    let dir = std::env::temp_dir().join(format!("grizzly-no-main-{}", std::process::id()));
    write(&dir, "config-reader.grz", READER);
    let (code, list, error) = traps_in(&dir, &["."]);
    assert_eq!(code, Some(1));
    assert_eq!(list, "");
    assert!(error.contains("`main.grz`"), "{error}");
    assert!(error.contains("config-reader.grz`"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}
