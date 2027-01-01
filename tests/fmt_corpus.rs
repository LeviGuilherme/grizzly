//! The style of `grizzly fmt` is the style of the book's code (research.md
//! R8): every `.grz` file of the acceptance suite that parses, and every
//! program extracted from the book and its translations, is already in style.
//! The one exception is the messy program of Chapter 2, which `fmt` turns
//! into the first program of that chapter.

use std::path::{Path, PathBuf};

use grizzly::fmt::{format, line_at};
use grizzly::span::FileId;

/// The program of Chapter 2 written out of style on purpose.
const MESSY: &str = "ch02-02.grz";
const TIDY: &str = "ch02-01.grz";

fn grz_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(|e| e.ok()) {
        let p = e.path();
        if p.is_dir() {
            grz_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "grz") {
            out.push(p);
        }
    }
}

/// The text without the header of an extracted case, which names its source.
fn program(text: &str) -> String {
    text.lines()
        .skip_while(|l| l.starts_with("//") || l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_program_of_the_suite_and_the_book_is_in_style() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut files = Vec::new();
    for e in std::fs::read_dir(&root).unwrap().filter_map(|e| e.ok()) {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with("etapa-") || name == "book" || name.starts_with("book-") {
            grz_files(&e.path(), &mut files);
        }
    }
    files.sort();
    let mut checked = 0;
    let mut out_of_style = Vec::new();
    let mut messy = 0;
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        // A `fail/` case that does not parse has nothing to format.
        let Ok(styled) = format(FileId(0), &text) else {
            continue;
        };
        checked += 1;
        if f.file_name().is_some_and(|n| n == MESSY) {
            let tidy = std::fs::read_to_string(f.with_file_name(TIDY)).unwrap();
            assert_eq!(program(&styled), program(&tidy), "{}", f.display());
            messy += 1;
        } else if styled != text {
            out_of_style.push(f.display().to_string());
        }
        assert_eq!(
            format(FileId(0), &styled).ok().as_deref(),
            Some(styled.as_str()),
            "formatting `{}` twice changes it",
            f.display()
        );
    }
    assert!(checked > 300, "only {checked} files were checked");
    assert_eq!(
        messy, 4,
        "the messy program of Chapter 2, in four languages"
    );
    assert!(
        out_of_style.is_empty(),
        "out of the style of `grizzly fmt`:\n{}",
        out_of_style.join("\n")
    );
}

/// Enter puts the cursor where the style has the next line: each line of
/// each program, with what comes after it written and not written yet
/// (IMP-128).
#[test]
fn enter_goes_where_the_style_has_the_line() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in ["tests", "bench"] {
        grz_files(&root.join(dir), &mut files);
    }
    files.sort();
    let (mut checked, mut wrong) = (0, Vec::new());
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        let Ok(text) = format(FileId(0), &text) else {
            continue;
        };
        let mut start = 0;
        for (n, line) in text.split('\n').enumerate() {
            let at = start;
            start += line.len() + 1;
            let code = line.trim();
            // `from(...)` continues the signature above it, which only its
            // first word says.
            if n == 0 || code.is_empty() || code.starts_with("from(") {
                continue;
            }
            for written in [&text[..], &text[..at]] {
                let Some(style) = line_at(written, at) else {
                    continue;
                };
                let want = match code.starts_with(['}', ')', ']']) {
                    true => style.closing,
                    false => style.inside,
                };
                checked += 1;
                if line.len() - line.trim_start().len() != want {
                    wrong.push(format!("{}:{}: {want}: {line}", f.display(), n + 1));
                }
            }
        }
    }
    assert!(checked > 10_000, "{checked} lines");
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}
