//! The starting value `E0209` suggests (BUG-025): the line it shows, written
//! in the place of the one with the error, compiles for the variable's type,
//! and a type with no simple starting value gets no line. The same for the
//! value `E0201` and `E0205` suggest in the place of one of another type.

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

const SHAPES: &str = "\
pub struct Closed { u32 a; }
pub struct Ready : Zero { u32 a; }
";

const HEADER: &str = "\
import shapes: Closed, Ready;
import std.fs;
import std.list: List;
import std.text: Text;

type Month = u8 in 1..13;
type Below = i32 in -9..-2;
type Percent = u8 in 0..101;
const u32 SIZE = 4;
struct Point { i32 x; f32 y; }
struct Dated { Month month; }
struct Holder { fs.File file; }
enum Color { Red, Green }
enum Event { Tick(u32 n), Stop }
enum When { In(Month m), Never }
void take_text(str s) { _ = s; }
void take_flag(bool b) { _ = b; }
";

/// Declarations whose suggestion must compile.
const WITH: &[&str] = &[
    "u8 x;",
    "i64 x;",
    "const u32 x;",
    "f32 x;",
    "f64 x;",
    "bool x;",
    "str x;",
    "const u8[] x;",
    "u8[] x;",
    "const u32[] x;",
    "u32[4] x;",
    "u8[SIZE] x;",
    "const  u8[SIZE]\n        x;",
    "bool[2][3] x;",
    "Point x;",
    "Point[2] x;",
    "Ready x;",
    "Color x;",
    "Event x;",
    "u32? x;",
    "str? x;",
    "fs.File? x;",
    "ref? Point x;",
    "const ref? Point x;",
    "Month x;",
    "Below x;",
    "Percent x;",
    "Month? x;",
    "Text<8> x;",
    "List<u32, 4> x;",
];

/// Declarations with no value to suggest.
const WITHOUT: &[&str] = &[
    "auto x;",
    "fs.File x;",
    "fs.File[2] x;",
    "Month[3] x;",
    "Dated x;",
    "Holder x;",
    "When x;",
    "Closed x;",
    "Closed[2] x;",
    "ref Point x;",
    "Missing x;",
];

/// Statements with a constant of another type, `@`, and what is written there.
const MISTYPED: &[(&str, &str)] = &[
    ("str x = @;", "0"),
    ("str x = @;", "-1"),
    ("str x = @;", "true"),
    ("bool x = @;", "1"),
    ("i32 x = @;", "\"a\""),
    ("i32 x = @;", "1.5"),
    ("f32 x = @;", "true"),
    ("Month x = @;", "\"a\""),
    ("u32? x = @;", "\"a\""),
    ("Text<8> x = @;", "0"),
    ("Point x = @;", "0"),
    ("Color x = @;", "0"),
    ("u8[4] x = @;", "0"),
    ("str x = \"a\"; x = @;", "0"),
    ("take_text(@);", "5"),
    ("take_flag(@);", "5"),
];

/// Checks a program whose `main` holds `line`, and returns the standard error.
fn check(dir: &Path, line: &str) -> String {
    std::fs::write(
        dir.join("main.grz"),
        format!("{HEADER}\nvoid main() {{\n    {line}\n}}\n"),
    )
    .unwrap();
    let out = Command::new(bin())
        .arg("check")
        .arg(dir.join("main.grz"))
        .output()
        .unwrap();
    String::from_utf8(out.stderr).unwrap()
}

/// The line of code the label of `E0209` shows, the only one with an `=`.
fn suggestion(stderr: &str) -> Option<String> {
    let error = stderr
        .split("\n\n")
        .find(|e| e.starts_with("error[E0209]"))
        .unwrap_or_else(|| panic!("no E0209 in:\n{stderr}"));
    let label = error.lines().find(|l| l.contains('^'))?;
    label
        .split('`')
        .find(|code| code.contains(" = "))
        .map(str::to_string)
}

#[test]
fn the_suggested_initial_value_fits_the_type() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("initial_value");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("shapes.grz"), SHAPES).unwrap();
    let mut problems = Vec::new();
    for line in WITH {
        match suggestion(&check(&dir, line)) {
            None => problems.push(format!("`{line}`: nothing suggested")),
            Some(fixed) => {
                let stderr = check(&dir, &fixed);
                if stderr.contains("error") {
                    problems.push(format!("`{line}`: `{fixed}` does not compile:\n{stderr}"));
                }
            }
        }
    }
    for line in WITHOUT {
        if let Some(s) = suggestion(&check(&dir, line)) {
            problems.push(format!("`{line}`: `{s}` suggested"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_suggested_value_of_the_right_type_compiles() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("mistyped_value");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("shapes.grz"), SHAPES).unwrap();
    let mut problems = Vec::new();
    for (line, wrong) in MISTYPED {
        let stderr = check(&dir, &line.replace('@', wrong));
        // The last code of the label is the value; the first is the type.
        let label = stderr.lines().find(|l| l.contains('^')).unwrap_or("");
        let codes: Vec<&str> = label.split('`').skip(1).step_by(2).collect();
        let [_, value] = codes[..] else {
            problems.push(format!("`{line}` with `{wrong}`: no value in:\n{stderr}"));
            continue;
        };
        let stderr = check(&dir, &line.replace('@', value));
        if stderr.contains("error") {
            problems.push(format!("`{line}` with `{value}`:\n{stderr}"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
