//! Code inside code, up to the limits of Chapter 4 and past them (`E0005`,
//! BUG-100): no program ends the compiler with a stack overflow, whatever
//! the stack the system gives it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use grizzly::json::Json;

mod lsp_client;
use lsp_client::{at, uri_of, Client};

/// A program whose depth is the number.
type Shape = fn(usize) -> String;

fn value(ty: &str, value: String) -> String {
    format!(
        "import std.io;\n\n{ty} one({ty} a) {{\n    return a;\n}}\n\n{ty} f({ty} a) {{\n    return {value};\n}}\n\nvoid main() {{\n    io.println(\"{{}}\", f({}));\n}}\n",
        if ty == "bool" { "true" } else { "1" }
    )
}

fn body(text: String) -> String {
    format!("import std.io;\n\nvoid main() {{\n    i32 a = 1;\n{text}\n    io.println(\"{{a}}\");\n}}\n")
}

fn around(open: &str, middle: &str, close: &str, n: usize) -> String {
    format!("{}{middle}{}", open.repeat(n), close.repeat(n))
}

/// What may have 256 levels.
const LEVELS: &[(&str, Shape)] = &[
    ("parentheses", |n| {
        value("i32", around("(", "a", " + 1)", n))
    }),
    ("calls", |n| value("i32", around("one(", "a", ")", n))),
    ("signs", |n| value("i32", around("-", "a", "", n))),
    ("not", |n| value("bool", around("!", "a", "", n))),
    ("positions", |n| {
        let text = around("t[", "1", "]", n);
        body(format!("    usize[2] t = {{0, 1}};\n    a = i32({text});"))
    }),
    ("blocks", |n| body(around("{", " a += 1; ", "}", n))),
    ("ifs", |n| {
        body(around("if (a > 0) {\n", "a += 1;\n", "}", n))
    }),
    ("loops", |n| {
        let open: String = (0..n).map(|i| format!("for (i{i} in 0..1) {{\n")).collect();
        body(format!("{open}a += 1;\n{}", "}".repeat(n)))
    }),
    ("else if", |n| {
        let more: String = (0..n)
            .map(|i| format!(" else if (a == {}) {{\n a = {i};\n}}", i + 5))
            .collect();
        body(format!("if (a == 0) {{\n a = 2;\n}}{more}"))
    }),
    ("arrays", |n| {
        body(format!("    i32{} x = {{}};\n    _ = x;", "[1]".repeat(n)))
    }),
];

/// What may have 10,000 operations.
const LONG: &[(&str, Shape)] = &[
    ("sum", |n| value("i32", format!("a{}", " + 1".repeat(n)))),
    ("and", |n| value("bool", format!("a{}", " && a".repeat(n)))),
];

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("grizzly-nesting-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs the compiler with a first thread whose stack is a quarter of the
/// usual one, where the system lets a program choose it.
fn with_a_small_stack(command: &str, file: &Path) -> Output {
    let exe = env!("CARGO_BIN_EXE_grizzly");
    let mut c = if cfg!(unix) {
        let mut c = Command::new("sh");
        c.args(["-c", "ulimit -s 2048 && exec \"$0\" \"$@\"", exe]);
        c
    } else {
        Command::new(exe)
    };
    c.arg(command).arg(file).output().unwrap()
}

fn errors(out: &Output) -> String {
    let text = String::from_utf8_lossy(&out.stderr).to_string();
    text.chars().take(600).collect()
}

/// The program runs at `runs`, is checked at `fits` and is `E0005` at each of
/// `past`. The C compiler has the usual stack.
fn holds(name: &str, shape: Shape, runs: usize, fits: usize, past: &[usize]) {
    let dir = scratch(&name.replace(' ', "-"));
    let file = dir.join("main.grz");
    std::fs::write(&file, shape(runs)).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_grizzly"))
        .arg("run")
        .arg(&file)
        .output()
        .unwrap();
    assert!(out.status.success(), "run {name}, {runs}: {}", errors(&out));
    std::fs::write(&file, shape(fits)).unwrap();
    let out = with_a_small_stack("check", &file);
    assert!(out.status.success(), "{name}, {fits}: {}", errors(&out));
    for n in past {
        std::fs::write(&file, shape(*n)).unwrap();
        for command in ["check", "fix", "doc"] {
            let out = with_a_small_stack(command, &file);
            let err = String::from_utf8_lossy(&out.stderr).to_string();
            assert_eq!(
                out.status.code(),
                Some(1),
                "{command} {name}, {n}: {}",
                errors(&out)
            );
            assert_eq!(
                err.matches("error[E0005]").count(),
                1,
                "{command} {name}, {n}: {}",
                errors(&out)
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn code_inside_code_has_a_limit() {
    std::thread::scope(|s| {
        for (name, shape) in LEVELS {
            s.spawn(move || holds(name, *shape, 250, 250, &[257, 20_000]));
        }
    });
}

#[test]
fn operations_in_a_row_have_a_limit() {
    std::thread::scope(|s| {
        for (name, shape) in LONG {
            s.spawn(move || holds(name, *shape, 1_000, 9_990, &[10_001, 50_000]));
        }
    });
}

/// The two limits together: a long sum in each level.
#[test]
fn a_long_sum_in_each_level_is_counted_whole() {
    let sums: Shape = |n| {
        value(
            "i32",
            around("(", "a", &format!("{})", " + 1".repeat(100)), n),
        )
    };
    holds("sums", sums, 20, 90, &[110, 250]);
}

#[test]
fn the_server_goes_on_after_code_past_the_limit() {
    let dir = scratch("server");
    let main = dir.join("main.grz");
    let good = value("i32", "a".into());
    std::fs::write(&main, &good).unwrap();
    let uri = uri_of(&main);
    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&uri, &good);
    assert!(c.diagnostics(&uri).is_empty());
    for (_, shape) in LEVELS.iter().chain(LONG) {
        c.change(&uri, &shape(20_000));
        let told = c.diagnostics(&uri);
        let has = |d: &(String, usize)| d.0 == "E0005";
        assert!(told.iter().any(has), "{} diagnostics", told.len());
    }
    c.change(&uri, &good);
    assert!(c.diagnostics(&uri).is_empty());
    let hover = c.request("textDocument/hover", at(&uri, 2, 5));
    assert!(hover.get("result").is_some(), "{hover:?}");
    c.stop();
    let _ = std::fs::remove_dir_all(&dir);
}
