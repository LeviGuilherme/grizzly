//! The functions of texts and letters against the ones of Rust (rules 1 to 22
//! of `specs/025-text-functions`): thousands of generated texts, of few letters
//! so that what is searched is there many times, and of many languages; every
//! letter of Unicode; and the texts made to be slow (SC-003).

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

/// Builds `text` with `--release` in a folder of its own.
fn build(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("grizzly-text-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.grz"), text).unwrap();
    let exe = dir.join(format!("p{}", std::env::consts::EXE_SUFFIX));
    let out = Command::new(bin())
        .args(["build", "--release", "p.grz", "-o"])
        .arg(&exe)
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    exe
}

/// What the program prints with `input`.
fn run(exe: &Path, input: String) -> String {
    let mut child = Command::new(exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let feed = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let out = child.wait_with_output().unwrap();
    feed.join().unwrap().unwrap();
    assert!(out.status.success(), "{:?}", out.status);
    String::from_utf8(out.stdout).unwrap().replace('\r', "")
}

/// Reads three texts in three lines, with `|` in the place of the end of a
/// line, and writes a line with what each function gives.
const PROGRAM: &str = r#"import std.io;
import std.mem;
import std.text;

void place(usize? at) {
    if (at is some n) {
        io.print(" {n}");
    } else {
        io.print(" -");
    }
}

void part(str? found) {
    if (found is some s) {
        io.print(" <{s}>");
    } else {
        io.print(" -");
    }
}

void parts<I: Iterator<str>>(I items) {
    io.print(" (");
    for (p in items) {
        io.print("<{p}>");
    }
    io.print(")");
}

// The next line, with the ends of line that `|` and `^` stand for.
str line(ref u8[] bytes) {
    u8[512] buffer = {};
    str read = io.read_line(&buffer);
    for (i in 0..read.len()) {
        bytes[i] = read[i];
        if (read[i] == '|') {
            bytes[i] = '\n';
        } else if (read[i] == '^') {
            bytes[i] = '\r';
        }
    }
    return str.utf8_prefix(bytes[0..read.len()]);
}

void changed(str s, str x, str y) {
    text.Text<64> fixed = {};
    try fixed.set(s) else {
        return;
    }
    if (fixed.replace(x, y) is err _) {
        io.print(" full");
    }
    io.print(" <{fixed}>");
    try fixed.set(s) else {
        return;
    }
    if (fixed.replace_first(x, y) is err _) {
        io.print(" full");
    }
    io.print(" <{fixed}>");
    text.Text grows = text.new(mem.heap);
    try grows.set(s) else {
        return;
    }
    try grows.replace(x, y) else {
        return;
    }
    io.print(" <{grows}>");
    try grows.set(s) else {
        return;
    }
    try grows.replace_first(x, y) else {
        return;
    }
    io.print(" <{grows}>");
    text.Text lower = try grows.to_lower_ascii() else {
        return;
    }
    text.Text upper = try grows.to_upper_ascii() else {
        return;
    }
    io.print(" <{lower}> <{upper}>");
}

void main() {
    u8[512] a = {};
    u8[512] b = {};
    u8[512] c = {};
    // `.` comes before each text, and an empty line is the end.
    while (true) {
        str s = line(&a);
        if (s.len() == 0) {
            break;
        }
        s = s[1..s.len()];
        str x = line(&b);
        str y = line(&c);
        io.print("{} {} {} {}", s == x, s < x, s <= x, s.eq_nocase_ascii(x));
        place(s.find(x));
        place(s.find_last(x));
        io.print(" {} {} {}", s.contains(x), s.starts_with(x), s.ends_with(x));
        part(s.strip_prefix(x));
        part(s.strip_suffix(x));
        io.print(" <{}> <{}> <{}>", s.trim(), s.trim_start(), s.trim_end());
        changed(s, x, y);
        parts(s.words());
        parts(s.lines());
        if (x.len() > 0) {
            parts(s.split(x));
        }
        io.println("");
    }
}
"#;

/// The same line, by Rust.
fn expected(s: &str, x: &str, y: &str) -> String {
    let mut o = String::new();
    let place = |at: Option<usize>| at.map_or(" -".into(), |n| format!(" {n}"));
    let part = |p: Option<&str>| p.map_or(" -".into(), |p| format!(" <{p}>"));
    let parts = |all: Vec<&str>| {
        let all: String = all.iter().map(|p| format!("<{p}>")).collect();
        format!(" ({all})")
    };
    let _ = write!(
        o,
        "{} {} {} {}",
        s == x,
        s < x,
        s <= x,
        s.eq_ignore_ascii_case(x)
    );
    o += &place(s.find(x));
    o += &place(s.rfind(x));
    let _ = write!(
        o,
        " {} {} {}",
        s.contains(x),
        s.starts_with(x),
        s.ends_with(x)
    );
    o += &part(s.strip_prefix(x));
    o += &part(s.strip_suffix(x));
    let _ = write!(
        o,
        " <{}> <{}> <{}>",
        s.trim(),
        s.trim_start(),
        s.trim_end()
    );
    // An empty text is in no place to change (rule 14).
    let (all, one) = match x {
        "" => (s.to_string(), s.to_string()),
        _ => (s.replace(x, y), s.replacen(x, y, 1)),
    };
    for new in [&all, &one] {
        if new.len() > 64 {
            let _ = write!(o, " full <{s}>");
        } else {
            let _ = write!(o, " <{new}>");
        }
    }
    let _ = write!(
        o,
        " <{all}> <{one}> <{}> <{}>",
        one.to_ascii_lowercase(),
        one.to_ascii_uppercase()
    );
    o += &parts(s.split_whitespace().collect());
    o += &parts(s.lines().collect());
    if !x.is_empty() {
        o += &parts(s.split(x).collect());
    }
    o
}

/// A generator of numbers that gives the same ones in every run.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }

    fn text(&mut self, letters: &[char], most: usize, bytes: usize) -> String {
        let mut s = String::new();
        for _ in 0..self.below(most + 1) {
            let c = letters[self.below(letters.len())];
            if s.len() + c.len_utf8() > bytes {
                break;
            }
            s.push(c);
        }
        s
    }
}

#[test]
fn every_function_gives_what_the_one_of_rust_gives() {
    // The second letters of the third group share their first bytes.
    let groups: [Vec<char>; 5] = [
        "ab".chars().collect(),
        "aAb \n\r".chars().collect(),
        "éèê€₭ a".chars().collect(),
        "熊🐻Жبã \u{3000}\u{85}\u{a0}\u{2003}\u{1680}\u{205f}z@`\n"
            .chars()
            .collect(),
        "abcdefghijklmnopqrstuvwxyzABCXYZ ,.\n".chars().collect(),
    ];
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut input = String::new();
    let mut lines = Vec::new();
    for round in 0..12_000 {
        let letters = &groups[round % groups.len()];
        let s = rng.text(letters, 60, 64);
        let x = match rng.below(3) {
            // A part of the text, from one letter to another.
            0 => {
                let cuts: Vec<usize> = s.char_indices().map(|(i, _)| i).chain([s.len()]).collect();
                let (a, b) = (rng.below(cuts.len()), rng.below(cuts.len()));
                s[cuts[a.min(b)]..cuts[a.max(b)]].to_string()
            }
            1 => rng.text(letters, 3, 12),
            _ => rng.text(letters, 40, 64),
        };
        let y = rng.text(letters, 5, 20);
        lines.push(expected(&s, &x, &y));
        input.push('.');
        for part in [&s, &x, &y] {
            input += &part.replace('\n', "|").replace('\r', "^");
            input.push('\n');
        }
    }
    let out = run(&build("rust", PROGRAM), input.clone());
    // `run` takes every `\r` away, which the line of Rust still has.
    let want = lines.join("\n").replace('\r', "") + "\n";
    if out != want {
        let (mut a, mut b, mut all) = (out.lines(), want.lines(), input.lines());
        loop {
            let (x, y) = (a.next(), b.next());
            assert_eq!(x, y, "after {:?}", all.clone().take(3).collect::<Vec<_>>());
            all.nth(1);
        }
    }
}

const LETTERS: &str = r#"import std.io;

void main() {
    u32 before = 0;
    for (n in 0..0x110000) {
        u32 now = 0;
        if (rune.from(u32(n)) is some r) {
            bool[10] all = {
                r.is_letter(), r.is_upper(), r.is_lower(), r.is_space(), r.is_digit(),
                r.is_letter_ascii(), r.is_upper_ascii(), r.is_lower_ascii(), r.is_space_ascii(),
                r.is_digit_ascii(),
            };
            for (i in 0..10) {
                if (all[i]) {
                    now |= u32(1) << u32(i);
                }
            }
        }
        if (now != before) {
            io.println("{n} {now}");
            before = now;
        }
    }
}
"#;

#[test]
fn every_letter_is_what_unicode_says() {
    let out = run(&build("letters", LETTERS), String::new());
    let mut is = vec![0u32; 0x110000];
    let runs: Vec<(usize, u32)> = out
        .lines()
        .map(|l| l.split_once(' ').unwrap())
        .map(|(n, v)| (n.parse().unwrap(), v.parse().unwrap()))
        .collect();
    for (k, (first, v)) in runs.iter().enumerate() {
        let end = runs.get(k + 1).map_or(is.len(), |r| r.0);
        is[*first..end].fill(*v);
    }
    let same = char::UNICODE_VERSION == (17, 0, 0);
    let mut digits = 0;
    for (n, got) in is.iter().enumerate() {
        let Some(c) = char::from_u32(n as u32) else {
            assert_eq!(*got, 0, "U+{n:04X} is not a letter");
            continue;
        };
        let b = |x: bool, at: u32| u32::from(x) << at;
        // The spaces and the letters of ASCII are the same in every version.
        let ascii = b(c.is_ascii_alphabetic(), 5)
            | b(c.is_ascii_uppercase(), 6)
            | b(c.is_ascii_lowercase(), 7)
            | b(c.is_ascii_whitespace() || c == '\u{b}', 8)
            | b(c.is_ascii_digit(), 9)
            | b(c.is_whitespace(), 3);
        assert_eq!(got & !0b10111, ascii, "U+{n:04X}");
        if same {
            let letter = b(c.is_alphabetic(), 0) | b(c.is_uppercase(), 1) | b(c.is_lowercase(), 2);
            assert_eq!(got & 0b111, letter, "U+{n:04X}");
        }
        if got & 16 != 0 {
            digits += 1;
            assert!(!same || c.is_numeric(), "U+{n:04X}");
        }
    }
    assert_eq!(digits, 770, "the digits of Unicode 17.0 (category Nd)");
}

/// Texts of a million equal letters, searched for half a million with one that
/// is not there, at the beginning, at the middle and at the end.
const SLOW: &str = r#"import std.io;
import std.mem;
import std.text;

const usize SIZE = 1 << 20;

text.Text!mem.Error letters(usize n) {
    text.Text t = text.new(mem.heap);
    for (i in 0..n) {
        try t.append("a");
    }
    return t;
}

void main() {
    text.Text long = try letters(SIZE) else {
        return;
    }
    usize[5] places = { 0, 1, SIZE / 4, SIZE / 2 - 2, SIZE / 2 - 1 };
    for (at in places) {
        text.Text what = try letters(SIZE / 2) else {
            return;
        }
        text.Text part = text.new(mem.heap);
        try part.append(what[0..at]) else {
            return;
        }
        try part.append("b") else {
            return;
        }
        try part.append(what[at + 1..what.len()]) else {
            return;
        }
        io.println("{} {}", long.find(part) is none, long.find_last(part) is none);
        try long.replace(part, "") else {
            return;
        }
        io.println("{} {}", long.len(), long.split(part).count());
    }
}
"#;

#[test]
fn no_text_makes_a_search_slow() {
    let exe = build("slow", SLOW);
    let start = Instant::now();
    let out = run(&exe, String::new());
    assert_eq!(out, "true true\n1048576 1\n".repeat(5));
    // Byte by byte, these searches compare some 5 million million bytes.
    let took = start.elapsed();
    assert!(took.as_secs() < 30, "{took:?}");
}
