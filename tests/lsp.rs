//! `grizzly lsp` (FEAT-028, research.md R5): each request the book names,
//! on a program written to a temporary folder, through the protocol's own
//! framing on standard input and output.

use std::time::{Duration, Instant};

use grizzly::json::Json;

mod lsp_client;
use lsp_client::{at, uri_of, Client};

const PROGRAM: &str = "import std.io;

/// A point of the plane.
struct Point { u32 x; u32 y; }

u32 sum(Point p) {
    return p.x + p.y;
}

void main() {
    Point origin = { .x = 1, .y = 2 };
    u32 total = sum(origin);
    io.println(\"{total}\");
}
";

fn start_line(v: &Json) -> usize {
    v.get("range")
        .and_then(|r| r.get("start"))
        .and_then(|s| s.get("line"))
        .and_then(Json::as_usize)
        .unwrap()
}

#[test]
fn every_request_the_book_names() {
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    std::fs::write(&main, PROGRAM).unwrap();
    let uri = uri_of(&main);

    let mut c = Client::start();
    let init = c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    let caps = init
        .get("result")
        .and_then(|r| r.get("capabilities"))
        .unwrap();
    for cap in [
        "completionProvider",
        "definitionProvider",
        "hoverProvider",
        "renameProvider",
        "codeActionProvider",
        "documentFormattingProvider",
    ] {
        assert!(caps.get(cap).is_some(), "{cap}");
    }
    c.notify("initialized", Json::obj([]));

    // Diagnostics after the quiet time: none for a program that checks.
    let opened = Instant::now();
    c.open(&uri, PROGRAM);
    assert!(c.diagnostics(&uri).is_empty());
    // SC-004: the answer comes within the quiet time and one check.
    assert!(
        opened.elapsed() < Duration::from_secs(2),
        "{:?}",
        opened.elapsed()
    );

    // `origin` on line 12 (zero-based 11) goes to its declaration on line 11.
    let def = c.request("textDocument/definition", at(&uri, 11, 20));
    let def = def.get("result").unwrap();
    assert_eq!(def.get("uri").and_then(Json::as_str), Some(uri.as_str()));
    assert_eq!(start_line(def), 10);

    // `sum` names the function, with its signature.
    let hover = c.request("textDocument/hover", at(&uri, 11, 17));
    let text = hover
        .get("result")
        .and_then(|r| r.get("contents"))
        .and_then(|c| c.get("value"))
        .and_then(Json::as_str)
        .unwrap()
        .to_string();
    assert!(text.contains("u32 sum(Point p)"), "{text}");
    // The type of a struct, with its documentation.
    let hover = c.request("textDocument/hover", at(&uri, 10, 5));
    let text = hover
        .get("result")
        .and_then(|r| r.get("contents"))
        .and_then(|c| c.get("value"))
        .and_then(Json::as_str)
        .unwrap()
        .to_string();
    assert!(
        text.contains("struct Point") && text.contains("A point of the plane."),
        "{text}"
    );

    // After `p.` the fields of `Point`.
    let mut with_dot = PROGRAM.replace("return p.x + p.y;", "return p.x + p.;");
    c.change(&uri, &with_dot);
    let comp = c.request("textDocument/completion", at(&uri, 6, 19));
    let labels: Vec<String> = comp
        .get("result")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .map(|i| i.get("label").and_then(Json::as_str).unwrap().to_string())
        .collect();
    assert!(
        labels.contains(&"x".to_string()) && labels.contains(&"y".to_string()),
        "{labels:?}"
    );
    // A file that does not parse still gets its diagnostics.
    assert!(c.diagnostics(&uri).contains(&("E0002".to_string(), 6)));
    with_dot = PROGRAM.to_string();
    c.change(&uri, &with_dot);
    assert!(c.diagnostics(&uri).is_empty());

    // Renaming `total` changes its declaration and its use in the format.
    let mut params = at(&uri, 11, 9);
    if let Json::Obj(m) = &mut params {
        m.push(("newName".into(), Json::str("count")));
    }
    let edit = c.request("textDocument/rename", params);
    let edits = edit
        .get("result")
        .and_then(|r| r.get("changes"))
        .and_then(|c| c.get(&uri))
        .and_then(Json::as_array)
        .unwrap()
        .len();
    assert_eq!(edits, 2);

    // A fix of the compiler is a code action.
    let unused = PROGRAM.replace(
        "u32 total = sum(origin);",
        "sum(origin);\n    u32 total = 0;",
    );
    c.change(&uri, &unused);
    assert_eq!(c.diagnostics(&uri), vec![("E0210".to_string(), 11)]);
    let range = Json::obj([
        (
            "start",
            Json::obj([("line", Json::int(11)), ("character", Json::int(0))]),
        ),
        (
            "end",
            Json::obj([("line", Json::int(11)), ("character", Json::int(10))]),
        ),
    ]);
    let actions = c.request(
        "textDocument/codeAction",
        Json::obj([
            (
                "textDocument",
                Json::obj([("uri", Json::str(uri.as_str()))]),
            ),
            ("range", range),
            ("context", Json::obj([("diagnostics", Json::Arr(vec![]))])),
        ]),
    );
    let first = &actions.get("result").and_then(Json::as_array).unwrap()[0];
    let new_text = first
        .get("edit")
        .and_then(|e| e.get("changes"))
        .and_then(|c| c.get(&uri))
        .and_then(Json::as_array)
        .unwrap()[0]
        .get("newText")
        .and_then(Json::as_str)
        .unwrap()
        .to_string();
    assert_eq!(new_text, "_ = ");

    // Formatting gives the text in the one style.
    c.change(
        &uri,
        &PROGRAM.replace("return p.x + p.y;", "return   p.x+p.y;"),
    );
    let f = c.request(
        "textDocument/formatting",
        Json::obj([
            (
                "textDocument",
                Json::obj([("uri", Json::str(uri.as_str()))]),
            ),
            ("options", Json::obj([])),
        ]),
    );
    let new = f.get("result").and_then(Json::as_array).unwrap()[0]
        .get("newText")
        .and_then(Json::as_str)
        .unwrap()
        .to_string();
    assert_eq!(new, PROGRAM);

    c.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

/// After `io.` the functions of `std.io`, and after `fs.` those of `std.fs`,
/// even while the file does not parse (BUG-023).
#[test]
fn completion_after_a_module_of_the_language() {
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-std-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    let program = "import std.io;\nimport std.fs;\n\nvoid main() {\n    io.println(\"hi\");\n}\n";
    std::fs::write(&main, program).unwrap();
    let uri = uri_of(&main);

    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&uri, program);
    assert!(c.diagnostics(&uri).is_empty());

    let labels = |c: &mut Client, line: usize, character: usize| -> Vec<String> {
        let comp = c.request("textDocument/completion", at(&uri, line, character));
        comp.get("result")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .map(|i| i.get("label").and_then(Json::as_str).unwrap().to_string())
            .collect()
    };
    let with_io = program.replace("io.println(\"hi\");", "io.println(\"hi\")\n    io.");
    c.change(&uri, &with_io);
    let io = labels(&mut c, 5, 7);
    for f in ["print", "println", "read_line", "ask_str", "ask_u32"] {
        assert!(io.contains(&f.to_string()), "{f} in {io:?}");
    }
    let with_fs = program.replace("io.println(\"hi\");", "fs.");
    c.change(&uri, &with_fs);
    let fs = labels(&mut c, 4, 7);
    for f in ["open", "create", "write", "read_line"] {
        assert!(fs.contains(&f.to_string()), "{f} in {fs:?}");
    }

    c.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

/// A program with one thing of each kind that a `.` can follow. `/*1*/`
/// marks the end of `main`, and `/*2*/` a line inside its `for`.
const KINDS: &str = "import std.io;
import std.list;

type Month = u8 in 1..13;

enum Color : u8 { Red = 1, Green = 2, void paint(Color c) { io.println(\"{c}\"); } }

interface Sensor { u32 read(Self s); }

struct Probe : Sensor { u32 last; u32 read(Self s) { return s.last; } }

struct Ring {
    u8[8] data;
    usize count;
    Probe probe;

    bool push(ref Self ring, u8 byte) {
        /*3*/
        ring.data[0] = byte;
        return true;
    }

    Probe first(Self ring) { return ring.probe; }

    Ring make() { return {}; }
}

struct Box<T> { T item; bool open(Self b) { return true; } }

u32 poll<S: Sensor>(S device) {
    /*4*/
    return device.read();
}

Probe probe_of(Ring r) {
    return r.probe;
}

u32? find(u32 key) {
    if (key == 0) { return none; }
    return key;
}

void main() {
    Ring ring = {};
    Ring[2] rings = {};
    Box<Probe> box = {};
    list.List<u32, 4> numbers = {};
    str text = \"abc\";
    u32 total = 0;
    Color color = Color.Red;
    for (round in 0..3) {
        u8 inner = 1;
        _ = ring.push(inner);
        total += u32(round);
        /*2*/
    }
    /*1*/
    io.println(\"{total} {text} {color}\");
    io.println(\"{} {} {}\", rings[0].count, box.item.last, numbers.len());
}
";

/// Opens a program, then changes it to `edited`, where `|` is the cursor, as
/// an editor does, and gives the labels of the completion there.
fn complete(c: &mut Client, uri: &str, base: &str, edited: &str) -> Vec<String> {
    c.change(uri, base);
    let _ = c.request("textDocument/hover", at(uri, 0, 0));
    let cursor = edited.find('|').expect("a cursor");
    let line = edited[..cursor].matches('\n').count();
    let start = edited[..cursor].rfind('\n').map_or(0, |i| i + 1);
    let column = edited[start..cursor].encode_utf16().count();
    c.change(uri, &edited.replacen('|', "", 1));
    let answer = c.request("textDocument/completion", at(uri, line, column));
    answer
        .get("result")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .map(|i| i.get("label").and_then(Json::as_str).unwrap().to_string())
        .collect()
}

/// Completion in every place a name can be written, in a file that does not
/// parse at that moment (BUG-031). Each case is the mark it replaces, the
/// text typed there, what the list must have and what it must not.
#[test]
fn completion_in_every_place() {
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-all-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    std::fs::write(&main, KINDS).unwrap();
    let uri = uri_of(&main);

    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&uri, KINDS);
    assert_eq!(c.diagnostics(&uri), vec![], "the program checks");

    let ring = "data count probe push first";
    let int = "bit with_bit field with_field rotl rotr";
    let cases: &[(&str, &str, &str, &str)] = &[
        // Values, at the end of `main` and inside the `for`.
        ("/*1*/", "ring.|", ring, "make main total"),
        ("/*2*/", "ring.|", ring, "make main total"),
        ("/*2*/", "ring.pu|", ring, "main"),
        ("/*2*/", "ring.|\n        total = 5;", ring, "main"),
        ("/*2*/", "ring.|\n        ring.count = 1;", ring, "main"),
        ("/*2*/", "ring.pu|(1);", ring, "main"),
        ("/*3*/", "ring.|", ring, "main"),
        ("/*1*/", "ring.\n    |", ring, "main"),
        // Text, slices and arrays.
        ("/*1*/", "text.|", "len", "main"),
        ("/*2*/", "text.|", "len", "main"),
        ("/*1*/", "\"some text\".|", "len", "main"),
        // What a text and a letter are asked (Chapters 16 and 22).
        (
            "/*1*/",
            "text.|",
            "find find_last contains starts_with ends_with strip_prefix strip_suffix trim \
             trim_start trim_end eq_nocase_ascii words split lines runes hash",
            "replace lower_ascii is_letter main",
        ),
        (
            "/*2*/",
            "inner.|",
            "is_letter_ascii is_upper_ascii is_lower_ascii is_digit_ascii is_space_ascii",
            "is_letter is_digit is_space main",
        ),
        (
            "/*1*/",
            "for (r in text.runes()) {\n        r.|\n    }",
            "len is_letter is_upper is_lower is_digit is_space is_letter_ascii is_digit_ascii",
            "main",
        ),
        // A closure still being written, before a line that goes on.
        (
            "/*1*/",
            "for (y in text.runes()\n        .filter(big => b|\n        .map<u32>(z => {\n            return z.len();\n        })) {\n        total = 1;\n    }",
            "big",
            "len",
        ),
        (
            "/*1*/",
            "for (y in text.runes()\n        .filter(big => big.|\n        .map<u32>(z => {\n            return z.len();\n        })) {\n        total = 1;\n    }",
            "is_letter",
            "main",
        ),
        ("/*1*/", "ring.data.|", "len", "main"),
        ("/*1*/", "ring.data[0..2].|", "len", "main"),
        // Numbers and types.
        ("/*1*/", "total.|", int, "main"),
        (
            "/*1*/",
            "u32.|",
            "min max parse parse_base wrap sat",
            "main",
        ),
        ("/*1*/", "f64.|", "min max parse", "wrap sat"),
        ("/*1*/", "bool.|", "parse", "min wrap"),
        ("/*1*/", "Month.|", "parse wrap sat", "main"),
        // A type gives its functions, a value its methods.
        ("/*1*/", "Ring.|", "make", "data push"),
        ("/*1*/", "Color.|", "Red Green from", "paint main"),
        ("/*1*/", "color.|", "paint", "Red Green from"),
        // Expressions.
        ("/*1*/", "rings[0].|", ring, "main"),
        ("/*1*/", "ring.probe.|", "last read", "main"),
        ("/*1*/", "probe_of(ring).|", "last read", "main"),
        ("/*1*/", "(ring).|", ring, "main"),
        ("/*1*/", "box.|", "item open", "main"),
        ("/*1*/", "ring.first().|", "last read", "main"),
        ("/*1*/", "numbers.|", "push len", "count data main"),
        ("/*1*/", "list.|", "List Error", "main"),
        ("/*1*/", "io.|", "println ask_u32", "main"),
        // Statements that are not finished.
        ("/*2*/", "if (ring.|", ring, "main"),
        ("/*2*/", "if (ring.|) {\n        }", ring, "main"),
        ("/*2*/", "while (ring.|) {}", ring, "main"),
        ("/*2*/", "usize n = ring.|", ring, "main"),
        ("/*2*/", "total += ring.|", ring, "main"),
        ("/*2*/", "io.println(\"{}\", ring.|)", ring, "main"),
        ("/*2*/", "io.println(\"{}\", ring.|", ring, "main"),
        (
            "/*2*/",
            "io.println(\"{ring.|}\")",
            "data count",
            "main push",
        ),
        (
            "/*2*/",
            "io.println(\"{ring.|\")",
            "data count",
            "main push",
        ),
        ("/*2*/", "io.println(\"{ri|\")", "ring round", "main while"),
        (
            "/*2*/",
            "io.println(\"{ring.|}\");",
            "data count probe",
            "main push",
        ),
        ("/*2*/", "probe_of(ring).last.|", int, "main"),
        ("/*2*/", "for (x in ring.|", ring, "main"),
        ("/*2*/", "for (x in 0..ring.|) {}", ring, "main"),
        ("/*2*/", "switch (ring.|", ring, "main"),
        (
            "/*2*/",
            "switch (color) {\n case Color.|",
            "Red Green",
            "main from",
        ),
        ("/*1*/", "return ring.|", ring, "main"),
        ("/*1*/", "Ring other = ring;\n    other.|", ring, "main"),
        ("/*1*/", "if (find(1) is some n && n.|", int, "main"),
        ("/*4*/", "device.|", "read", "main last"),
        // The fields of a literal and the names of arguments.
        ("/*1*/", "Probe p = { .|", "last", "read main"),
        ("/*1*/", "Probe p = { .| };", "last", "read main"),
        ("/*1*/", "_ = find(.|)", "key", "main"),
        ("/*1*/", "_ = find(probe_of(&ring.|", ring, "main"),
        ("/*2*/", "if (total > 1 && (ring.|", ring, "main"),
        (
            "/*2*/",
            "if (total > 1) { } else if (ring.|) { }",
            ring,
            "main",
        ),
        ("/*2*/", "if (color is Color.|", "Red Green", "main from"),
        ("/*2*/", "switch (color) {\n case |", "Color", "main total"),
        ("/*2*/", "defer ring.|", ring, "main"),
        ("/*2*/", "u32 n = total + ring.| + 1;", ring, "main"),
        ("/*2*/", "ring.data[ring.|] = 1;", ring, "main"),
        (
            "/*2*/",
            "// ação\n        str s = \"é\"; ring.|",
            ring,
            "main",
        ),
        ("/*1*/", "Color.|(3);", "Red Green from", "main"),
        // A block that is not closed, which hides what comes after it.
        ("/*2*/", "if (total > 1) {\n ring.|", ring, "main"),
        ("/*2*/", "while (true) {\n text.|", "len", "main"),
        // The word before a `.`, when the rest is already written.
        ("/*1*/", "ri|.push(1);", "ring rings", "inner"),
        ("/*1*/", "total = u32(ri|.count);", "ring rings", "inner"),
        // Types, where no value goes.
        (
            "Probe probe;",
            "Probe probe;\n    |",
            "u32 Probe list",
            "ring total",
        ),
        ("Probe probe;", "Probe probe;\n    list.|", "List", "main"),
        (
            "u32? find(u32 key)",
            "u32? find(|",
            "u32 Probe",
            "ring total",
        ),
        ("u32? find(u32 key)", "u32 lo|", "", "main u32"),
        ("/*1*/", "u32 ri|", "", "ring main"),
        ("/*1*/", "for (|", "", "ring main"),
        // Not a name: a number, a comment and a text.
        ("/*1*/", "u32 n = 1.|", "", "main total"),
        ("/*1*/", "// ring.|", "", "data"),
        ("/*1*/", "io.println(\"ring.|\");", "", "data"),
        ("/*1*/", "io.println(\"ri|\");", "", "ring main"),
        ("/*1*/", "// ri|", "", "ring main"),
        ("/*1*/", "nothing.|", "", "main total"),
        // Names, by what is in scope.
        (
            "/*2*/",
            "|",
            "ring inner round total main Ring io while u32 assert",
            "round_ key",
        ),
        ("/*1*/", "in|", "ring total main", "inner round"),
        ("/*1*/", "u32 later = to|", "total", "later inner"),
        (
            "/*1*/",
            "io.println(\"{to|}\");",
            "ring total",
            "inner main while",
        ),
        ("/*3*/", "ri|", "ring byte Self", "total rings"),
        ("/*1*/", "find(to|)", "total find", "inner"),
        (
            "import std.list;",
            "import std.|",
            "io fs list map mem text",
            "main",
        ),
        (
            "type Month",
            "|\n\ntype Month",
            "struct enum import Ring",
            "ring total",
        ),
    ];
    let mut failed = Vec::new();
    for (mark, typed, has, hasnt) in cases {
        let edited = KINDS.replacen(mark, typed, 1);
        let got = complete(&mut c, &uri, KINDS, &edited);
        let missing: Vec<&str> = has
            .split_whitespace()
            .filter(|w| !got.iter().any(|g| g == w))
            .collect();
        let extra: Vec<&str> = hasnt
            .split_whitespace()
            .filter(|w| got.iter().any(|g| g == w))
            .collect();
        if !missing.is_empty() || !extra.is_empty() {
            failed.push(format!(
                "{mark} {typed:?}: missing {missing:?}, should not have {extra:?}, got {} items",
                got.len()
            ));
        }
    }
    c.stop();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        failed.is_empty(),
        "{} of {} places:\n{}",
        failed.len(),
        cases.len(),
        failed.join("\n")
    );
}

/// The hover on a function the language gives a text or a letter says what it
/// takes, what it gives and what it is for.
#[test]
fn hover_on_the_functions_of_a_text() {
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-text-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    let program = "import std.io;
import std.text: Text;

void main() {
    Text<16> t = \"a = b\";
    if (t.find(\"=\") is some at) {
        io.println(\"{at}\");
    }
    for (r in t.trim().runes()) {
        io.println(\"{}\", r.is_letter());
    }
    t.lower_ascii();
    io.println(\"{} {}\", t.words().count(), t[0].is_digit_ascii());
}
";
    std::fs::write(&main, program).unwrap();
    let uri = uri_of(&main);
    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&uri, program);
    assert_eq!(c.diagnostics(&uri), vec![], "the program checks");
    for (name, sig, doc) in [
        ("find(", "usize? find(str what)", "The position"),
        ("trim(", "str trim()", "without the spaces"),
        ("runes(", "Iterator<rune> runes()", "The letters"),
        ("is_letter(", "bool is_letter()", "in any language"),
        (
            "lower_ascii(",
            "void lower_ascii(ref Text<16> text)",
            "nothing else changes",
        ),
        ("words(", "Iterator<str> words()", "The words"),
        ("is_digit_ascii(", "bool is_digit_ascii()", "`0` to `9`"),
    ] {
        let (line, column) = program
            .lines()
            .enumerate()
            .find_map(|(l, text)| text.find(name).map(|at| (l, at)))
            .unwrap();
        let hover = c.request("textDocument/hover", at(&uri, line, column + 1));
        let text = format!("{hover:?}");
        assert!(text.contains(sig) && text.contains(doc), "{name}: {text}");
    }
    c.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Completion with more than one file: only what is `pub` in the others,
/// the names of an import, and a file that nothing imports yet (BUG-031).
#[test]
fn completion_across_modules() {
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-mods-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let base = "import std.io;
import std.list: List;
import shape_kit;

void main() {
    shape_kit.Square s = shape_kit.square(2);
    List<u32, 4> sizes = {};
    io.println(\"{} {}\", s.side, sizes.len());
    /*1*/
}
";
    let shape = "/// A square.
pub struct Square {
    pub u32 side;
    u32 secret;

    pub u32 area(Self s) { return s.side * s.side; }

    u32 hidden(Self s) { return s.secret; }
}

pub Square square(u32 side) { return { .side = side, .secret = 0 }; }

void helper() { }
";
    let alone = "import std.io;

struct Local { u32 only; }

void show(Local item) {
    |
}
";
    let main = dir.join("main.grz");
    std::fs::write(&main, base).unwrap();
    std::fs::write(dir.join("shape-kit.grz"), shape).unwrap();
    let other = dir.join("alone.grz");
    std::fs::write(&other, "").unwrap();
    let uri = uri_of(&main);

    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&uri, base);
    assert_eq!(c.diagnostics(&uri), vec![], "the program checks");

    let has = |got: &[String], names: &str| {
        for n in names.split_whitespace() {
            assert!(got.iter().any(|g| g == n), "{n} in {got:?}");
        }
    };
    let hasnt = |got: &[String], names: &str| {
        for n in names.split_whitespace() {
            assert!(!got.iter().any(|g| g == n), "no {n} in {got:?}");
        }
    };
    let got = complete(&mut c, &uri, base, &base.replace("/*1*/", "s.|"));
    has(&got, "side area");
    hasnt(&got, "secret hidden");
    let got = complete(&mut c, &uri, base, &base.replace("/*1*/", "shape_kit.|"));
    has(&got, "Square square");
    hasnt(&got, "helper");
    let got = complete(&mut c, &uri, base, &base.replace("/*1*/", "|"));
    has(&got, "s sizes List shape_kit io");
    // A type with two forms is one name.
    assert_eq!(got.iter().filter(|g| g.starts_with("List")).count(), 1);
    let got = complete(&mut c, &uri, base, &base.replace("list: List;", "list: |;"));
    has(&got, "List Error");
    let got = complete(
        &mut c,
        &uri,
        base,
        &base.replace("import shape_kit", "import |"),
    );
    has(&got, "std shape_kit alone");
    hasnt(&got, "main");

    let other = uri_of(&other);
    c.open(&other, "");
    let got = complete(&mut c, &other, "", &alone.replace('|', "item.|"));
    assert_eq!(got, ["only", "hash"]);
    let got = complete(&mut c, &other, "", &alone.replace('|', "io.|"));
    has(&got, "println");

    c.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Places where the server ended instead of answering: a missing `;` before
/// an accent, and the functions of an interface behind `dyn` (BUG-033).
#[test]
fn the_server_keeps_answering() {
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-alive-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    let base = "import std.io;

interface Sensor { u32 read(const ref Self s); bool same(const ref Self s, u32 other); }

void log(const ref dyn Sensor sensor) {
    /*1*/
}

void main() { io.println(\"a\"); }
";
    std::fs::write(&main, base).unwrap();
    let uri = uri_of(&main);
    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&uri, base);
    let got = complete(&mut c, &uri, base, &base.replace("/*1*/", "sensor.|"));
    assert_eq!(got, ["read", "same"]);

    c.change(&uri, &base.replace("/*1*/", "u32 a = 1\u{e7}\u{e3}o"));
    let hover = c.request("textDocument/hover", at(&uri, 0, 0));
    assert!(hover.get("result").is_some(), "{hover:?}");
    c.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file nothing imports, one of a folder below the program's and one of
/// `tests/` are answered as the others.
#[test]
fn a_file_the_program_does_not_import_is_answered() {
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-apart-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let write = |path: &str, text: &str| {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        uri_of(&p)
    };
    // Without a package: `util.words` imports its neighbour by the path from
    // the folder of `main.grz`.
    write(
        "plain/main.grz",
        "import util.words;\n\nvoid main() { words.show(); }\n",
    );
    write("plain/util/lines.grz", "pub u32 total() { return 1; }\n");
    let words =
        "import util.lines;\n\npub void show() {\n    u32 n = lines.total();\n    _ = n;\n}\n";
    let words_uri = write("plain/util/words.grz", words);
    // A package.
    write(
        "tool/grizzly.toml",
        "[package]\nname = \"tool\"\nversion = \"0.1.0\"\n",
    );
    write("tool/src/main.grz", "void main() { }\n");
    let apart = "pub u32 twice(u32 n) {\n    return n * 2;\n}\n";
    let apart_uri = write("tool/src/apart.grz", apart);
    let test =
        "import tool.apart;\n\n@test\nvoid doubles() {\n    assert(apart.twice(2) == 4);\n}\n";
    let test_uri = write("tool/tests/usage.grz", test);

    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&words_uri, words);
    assert_eq!(c.diagnostics(&words_uri), vec![]);
    let got = c.request("textDocument/definition", at(&words_uri, 3, 19));
    let to = got.get("result").and_then(|r| r.get("uri"));
    assert!(to.and_then(Json::as_str).unwrap().ends_with("lines.grz"));
    let got = complete(&mut c, &words_uri, words, &words.replace("total()", "|"));
    assert_eq!(got, ["total"]);

    c.open(&apart_uri, apart);
    assert_eq!(c.diagnostics(&apart_uri), vec![]);
    let got = c.request("textDocument/hover", at(&apart_uri, 1, 11));
    assert!(got.text().contains("u32 n"), "{}", got.text());
    c.change(&apart_uri, &apart.replace("n * 2", "m * 2"));
    assert_eq!(c.diagnostics(&apart_uri), vec![("E0101".to_string(), 1)]);
    c.change(&apart_uri, apart);

    // The new name reaches the test, which is not open.
    let mut rename = at(&apart_uri, 0, 9);
    if let Json::Obj(list) = &mut rename {
        list.push(("newName".into(), Json::str("double")));
    }
    let got = c.request("textDocument/rename", rename).text();
    assert!(
        got.contains("apart.grz") && got.contains("usage.grz"),
        "{got}"
    );

    c.open(&test_uri, test);
    assert_eq!(c.diagnostics(&test_uri), vec![]);
    let got = complete(&mut c, &test_uri, test, &test.replace("twice(2)", "|"));
    assert_eq!(got, ["twice"]);
    let got = complete(&mut c, &test_uri, test, &test.replace("tool.apart", "|"));
    assert!(got.contains(&"tool".to_string()) && !got.contains(&"apart".to_string()));
    let got = complete(
        &mut c,
        &test_uri,
        test,
        &test.replace("tool.apart", "tool.|"),
    );
    assert_eq!(got, ["apart"]);
    c.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

/// A name in the braces of a text with escapes is renamed where it is written:
/// an escape is two letters in the source and one in the text.
#[test]
fn a_header_finds_the_one_beside_it() {
    if grizzly::toolchain::find_clang().is_none() {
        eprintln!("no Clang: a header of C is not read");
        return;
    }
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-beside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // A package, whose folder the server finds by itself.
    let src = dir.join("src");
    std::fs::create_dir_all(&src).unwrap();
    let project = "[package]\nname = \"beside\"\nversion = \"0.1.0\"\nunsafe = true\n";
    std::fs::write(dir.join("grizzly.toml"), project).unwrap();
    std::fs::write(src.join("unit.h"), "typedef int unit;\n").unwrap();
    let scale = "#include \"unit.h\"\nstatic inline unit twice(unit u) { return u * 2; }\n";
    std::fs::write(src.join("scale.h"), scale).unwrap();
    let text = "import std.io;\nimport c \"scale.h\" as scale;\n\nvoid main() {\n    \
                // SAFETY: it only calculates.\n    io.println(\"{}\", unsafe scale.twice(2));\n}\n";
    let main = src.join("main.grz");
    std::fs::write(&main, text).unwrap();
    let uri = uri_of(&main);

    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&uri, text);
    let found = c.diagnostics(&uri);
    assert!(found.is_empty(), "{found:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rename_in_a_text_with_escapes() {
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-escape-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    let program = "import std.io;

void main() {
    u32 total = 1;
    io.println(\"\\\"{total}\\\\r {{ã}} {total}\");
}
";
    std::fs::write(&main, program).unwrap();
    let uri = uri_of(&main);
    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&uri, program);
    assert!(c.diagnostics(&uri).is_empty());
    let mut params = at(&uri, 3, 9);
    if let Json::Obj(m) = &mut params {
        m.push(("newName".into(), Json::str("count")));
    }
    let edit = c.request("textDocument/rename", params);
    let edits = edit
        .get("result")
        .and_then(|r| r.get("changes"))
        .and_then(|c| c.get(&uri))
        .and_then(Json::as_array)
        .unwrap()
        .len();
    assert_eq!(edits, 3);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the editor says of a pool and of a function that changes one
/// A pool of a struct: hover, what goes after its name and after a value, and
/// a new name for it in all the types that have it.
#[test]
fn a_pool_of_a_struct_in_the_editor() {
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-inner-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    let program = "import std.io;
import std.mem;

struct Doc {
    const ref dyn mem.Allocator memory;
    /// The nodes of the tree.
    pool Nodes : u32[] in memory;
    Nodes.Id? root;

    void!Nodes.Error plant(ref Self doc, u32 n) {
        doc.root = try doc.Nodes.add(n);
    }
}

bool full(Doc.Nodes.Error e) {
    return e == Doc.Nodes.Error.OutOfMemory;
}

void main() {
    Doc doc = { .memory = mem.heap };
    _ = doc.plant(3);
    if (doc.root is some id) {
        io.println(\"{}\", doc.Nodes[id]);
    }
    /*1*/
}
";
    std::fs::write(&main, program).unwrap();
    let uri = uri_of(&main);
    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&uri, program);
    assert_eq!(c.diagnostics(&uri), vec![], "the program checks");
    let place = |name: &str| {
        program
            .lines()
            .enumerate()
            .find_map(|(l, text)| text.find(name).map(|at| (l, at)))
            .unwrap()
    };
    let (line, column) = place("Nodes[id]");
    let hover = c.request("textDocument/hover", at(&uri, line, column + 1));
    let text = format!("{hover:?}");
    assert!(
        text.contains("pool Nodes : u32[]\\n```\\n\\nThe nodes"),
        "{text}"
    );
    for (after, has, not) in [
        ("doc.|", "Nodes", "Id"),
        ("doc.Nodes.|", "add", "Id"),
        ("Doc.|", "Nodes", "root"),
        ("Doc.Nodes.|", "Id", "add"),
        ("Doc other = { .|", "memory", "Nodes"),
    ] {
        let edited = program.replace("/*1*/", after);
        let list = complete(&mut c, &uri, program, &edited);
        assert!(list.iter().any(|x| x == has), "{after}: {list:?}");
        assert!(
            !list.iter().any(|x| x == not || x.contains('#')),
            "{after}: {list:?}"
        );
    }
    c.change(&uri, program);
    for (name, new) in [("Nodes[id]", "Parts"), ("memory;", "source")] {
        let (line, column) = place(name);
        let mut params = at(&uri, line, column + 1);
        if let Json::Obj(m) = &mut params {
            m.push(("newName".into(), Json::str(new)));
        }
        let answer = c.request("textDocument/rename", params);
        let edits = answer
            .get("result")
            .and_then(|r| r.get("changes"))
            .and_then(|c| c.get(&uri))
            .and_then(Json::as_array)
            .map(|e| e.len());
        let old: String = name.chars().take_while(|c| c.is_alphabetic()).collect();
        let written = program.matches(&old).count();
        assert_eq!(edits, Some(written), "{name}: {answer:?}");
    }
    c.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

/// (Chapter 24), and a rename of the pool.
#[test]
fn a_pool_in_the_editor() {
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-pool-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    let program = "import std.io;

struct Task {
    u32 n;
}

/// What is left to do.
pool Tasks : Task[4];

/// Takes the small ones out.
void sweep(u32 low) {
    if (first() is some id && Tasks[id].n < low) {
        _ = Tasks.remove(id);
    }
}

void raise(Tasks.Id id) {
    Tasks[id].n += 1;
}

Tasks.Id? first() {
    for (id in Tasks.ids()) {
        return id;
    }
    return none;
}

void main() {
    sweep(3);
    if (first() is some id) {
        raise(id);
        io.println(\"{}\", Tasks.has(id));
    }
    /*1*/
}
";
    std::fs::write(&main, program).unwrap();
    let uri = uri_of(&main);
    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&uri, program);
    assert_eq!(c.diagnostics(&uri), vec![], "the program checks");
    let place = |name: &str| {
        program
            .lines()
            .enumerate()
            .find_map(|(l, text)| text.find(name).map(|at| (l, at)))
            .unwrap()
    };
    for (name, says, not) in [
        ("sweep(3", "void sweep(u32 low)\\n  changes Tasks", "edits"),
        ("raise(id", "raise(Tasks.Id id)\\n  edits Tasks", "changes"),
        ("first() is", "Tasks.Id? first()", "changes"),
        (
            "Tasks.remove",
            "pool Tasks : Task[4]\\n```\\n\\nWhat is left",
            "struct",
        ),
        ("Task[4]", "struct Task", "pool"),
    ] {
        let (line, column) = place(name);
        let hover = c.request("textDocument/hover", at(&uri, line, column + 1));
        let text = format!("{hover:?}");
        assert!(text.contains(says) && !text.contains(not), "{name}: {text}");
    }
    let edited = program.replace("/*1*/", "Tasks.|");
    let list = complete(&mut c, &uri, program, &edited);
    for name in [
        "Id", "Error", "add", "has", "find", "edit", "remove", "ids", "len", "cap", "clear",
    ] {
        assert!(list.iter().any(|x| x == name), "{name}: {list:?}");
    }
    assert!(!list.iter().any(|x| x.starts_with('#')), "{list:?}");
    let edited = program.replace("/*1*/", "Tas|");
    let list = complete(&mut c, &uri, program, &edited);
    assert!(list.iter().any(|x| x == "Tasks"), "{list:?}");
    assert!(!list.iter().any(|x| x.contains('.')), "{list:?}");
    c.change(&uri, program);
    let (line, column) = place("Tasks.remove");
    let mut params = at(&uri, line, column + 1);
    if let Json::Obj(m) = &mut params {
        m.push(("newName".into(), Json::str("Jobs")));
    }
    let answer = c.request("textDocument/rename", params);
    let edits = answer
        .get("result")
        .and_then(|r| r.get("changes"))
        .and_then(|c| c.get(&uri))
        .and_then(Json::as_array)
        .map(|e| e.len());
    let written = program.matches("Tasks").count();
    assert_eq!(edits, Some(written), "{answer:?}");
    c.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

/// `if` and Tab write the whole structure: the completion gives it as a
/// snippet where it starts, once, and as the plain word elsewhere or to an
/// editor that writes no snippets (IMP-128).
#[test]
fn a_structure_is_written_with_tab() {
    const PROGRAM: &str =
        "import std.io;\n\nvoid main() {\n    u32 n = 1;\n    /*1*/\n}\n\n/*2*/\n";
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-tab-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    std::fs::write(&main, PROGRAM).unwrap();
    let uri = uri_of(&main);

    let support = Json::obj([("snippetSupport", Json::Bool(true))]);
    let writes = ["completionItem", "completion", "textDocument"]
        .into_iter()
        .fold(support, |inner, key| Json::obj([(key, inner)]));
    for (capabilities, snippets) in [(writes, true), (Json::obj([]), false)] {
        let mut c = Client::start();
        c.request(
            "initialize",
            Json::obj([("processId", Json::Null), ("capabilities", capabilities)]),
        );
        c.notify("initialized", Json::obj([]));
        c.open(&uri, PROGRAM);
        // The mark, what is typed there, the word, and what it writes.
        for (mark, typed, word, want) in [
            ("/*1*/", "i|", "if", Some("if (${1:condition}) {\n\t$0\n}")),
            ("/*1*/", "if|", "if", Some("if (${1:condition}) {\n\t$0\n}")),
            (
                "/*1*/",
                "f|",
                "for",
                Some("for (${1:i} in ${2:0..n}) {\n\t$0\n}"),
            ),
            (
                "/*1*/",
                "if (n > 0) {\n    }\n    e|",
                "else",
                Some("else {\n\t$0\n}"),
            ),
            (
                "/*1*/",
                "switch (n) {\n        c|\n    }",
                "case",
                Some("case ${1:pattern}: $0"),
            ),
            ("/*2*/", "s|", "struct", Some("struct ${1:Name} {\n\t$0\n}")),
            ("/*1*/", "n = i|", "if", None),
            ("/*1*/", "i| (n > 0) {\n    }", "if", None),
            ("/*1*/", "s|", "struct", None),
            ("/*2*/", "w|", "while", None),
        ] {
            let text = PROGRAM.replacen(mark, typed, 1);
            let cursor = text.find('|').unwrap();
            let line = text[..cursor].matches('\n').count();
            let column = cursor - text[..cursor].rfind('\n').unwrap() - 1;
            c.change(&uri, &text.replacen('|', "", 1));
            let answer = c.request("textDocument/completion", at(&uri, line, column));
            let list = answer.get("result").and_then(Json::as_array).unwrap();
            let found: Vec<&Json> = list
                .iter()
                .filter(|x| x.get("label").and_then(Json::as_str) == Some(word))
                .collect();
            assert_eq!(found.len(), 1, "{typed}: `{word}` once");
            let want = want.filter(|_| snippets);
            let got = found[0].get("insertText").and_then(Json::as_str);
            assert_eq!(got, want, "{typed}");
            let format = found[0].get("insertTextFormat").and_then(Json::as_usize);
            assert_eq!(format, want.map(|_| 2), "{typed}");
        }
        c.stop();
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// In a `switch` over an enum, one completion writes a `case` for each
/// variant that no other `case` handles (IMP-128).
#[test]
fn the_cases_of_an_enum_are_written_with_tab() {
    const SHAPES: &str = "pub enum Shape {\n    Dot,\n    Line(u32 from, u32 to),\n}\n";
    const PROGRAM: &str = "import shapes;
import std.fs;

enum Event {
    Tick,
    Key(u32 code),
    Move(i32 dx, i32 dy),
}

void each(Event event, shapes.Shape shape, fs.Error error, u32 n) {
    /*1*/
}

void main() {
}
";
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-cases-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("shapes.grz"), SHAPES).unwrap();
    let main = dir.join("main.grz");
    std::fs::write(&main, PROGRAM).unwrap();
    let uri = uri_of(&main);

    let support = Json::obj([("snippetSupport", Json::Bool(true))]);
    let writes = ["completionItem", "completion", "textDocument"]
        .into_iter()
        .fold(support, |inner, key| Json::obj([(key, inner)]));
    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", writes)]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&uri, PROGRAM);
    for (typed, want) in [
        (
            "switch (event) {\n        c|\n    }",
            Some("case Event.Tick: $1\ncase Event.Key(code): $2\ncase Event.Move(dx, dy): $0"),
        ),
        // Before, between and after the cases already written.
        (
            "switch (event) {\n        case Event.Key(c): each(event, shape, error, c);\n        c|\n    }",
            Some("case Event.Tick: $1\ncase Event.Move(dx, dy): $0"),
        ),
        (
            "switch (event) {\n        c|\n        case Event.Tick, Event.Move(_, _): { }\n    }",
            Some("case Event.Key(code): $0"),
        ),
        // A `case` for one number leaves the others of the variant.
        (
            "switch (event) {\n        case Event.Tick, Event.Key(3): { }\n        c|\n    }",
            Some("case Event.Key(code): $1\ncase Event.Move(dx, dy): $0"),
        ),
        // The enum of another module, and the one of the language.
        (
            "switch (shape) {\n        c|\n    }",
            Some("case shapes.Shape.Dot: $1\ncase shapes.Shape.Line(from, to): $0"),
        ),
        (
            "switch (error) {\n        case fs.Error.NotFound, fs.Error.Denied: { }\n        c|\n    }",
            Some("case fs.Error.NotText: $1\ncase fs.Error.Other: $0"),
        ),
        // Nothing is left, or the value is not an enum.
        (
            "switch (event) {\n        default: { }\n        c|\n    }",
            None,
        ),
        ("switch (n) {\n        c|\n    }", None),
        ("c|", None),
    ] {
        let text = PROGRAM.replacen("/*1*/", typed, 1);
        let cursor = text.find('|').unwrap();
        let line = text[..cursor].matches('\n').count();
        let column = cursor - text[..cursor].rfind('\n').unwrap() - 1;
        c.change(&uri, &text.replacen('|', "", 1));
        let answer = c.request("textDocument/completion", at(&uri, line, column));
        let list = answer.get("result").and_then(Json::as_array).unwrap();
        let found = list
            .iter()
            .filter(|x| x.get("filterText").and_then(Json::as_str) == Some("case"))
            .filter_map(|x| x.get("insertText").and_then(Json::as_str))
            .find(|t| *t != "case ${1:pattern}: $0");
        assert_eq!(found, want, "{typed}");
    }
    c.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

/// After Enter the cursor is where `grizzly fmt` has the line, and so is the
/// bracket the editor moved to the line after it (IMP-128). `|` is the
/// cursor, where the editor left it.
#[test]
fn enter_puts_the_cursor_in_its_place() {
    let dir = std::env::temp_dir().join(format!("grizzly-lsp-enter-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    std::fs::write(&main, "").unwrap();
    let uri = uri_of(&main);
    let mut c = Client::start();
    c.request(
        "initialize",
        Json::obj([("processId", Json::Null), ("capabilities", Json::obj([]))]),
    );
    c.notify("initialized", Json::obj([]));
    c.open(&uri, "");
    for (before, after) in [
        ("void f() {\n|\n}", "void f() {\n    |\n}"),
        ("void f() {\n    g();\n|", "void f() {\n    g();\n    |"),
        // The rest of the arguments, before the `)` the editor wrote.
        (
            "void f() {\n    g(a,\n    |)",
            "void f() {\n    g(a,\n        |)",
        ),
        (
            "void f() {\n    g(\n    |\n    )",
            "void f() {\n    g(\n        |\n    )",
        ),
        // A line that closes what the one before it opened.
        (
            "void f() {\n    if (a &&\n        b) {\n            |\n        }\n}",
            "void f() {\n    if (a &&\n        b) {\n        |\n    }\n}",
        ),
        (
            "void f() {\n    g(a,\n        b);\n        |\n}",
            "void f() {\n    g(a,\n        b);\n    |\n}",
        ),
        (
            "void f() {\n    g(() => {\n    |\n    });\n}",
            "void f() {\n    g(() => {\n        |\n    });\n}",
        ),
        // Already right, with tabs, and inside a comment.
        (
            "void f() {\n    g(\"{\");\n    |\n}",
            "void f() {\n    g(\"{\");\n    |\n}",
        ),
        ("void f() {\n\t|\n}", "void f() {\n    |\n}"),
        ("/* a {\n   |\n*/", "/* a {\n   |\n*/"),
    ] {
        let cursor = before.find('|').unwrap();
        let line = before[..cursor].matches('\n').count();
        let column = cursor - before[..cursor].rfind('\n').unwrap() - 1;
        c.change(&uri, &before.replacen('|', "", 1));
        let mut params = match at(&uri, line, column) {
            Json::Obj(fields) => fields,
            _ => unreachable!(),
        };
        params.push(("ch".into(), Json::str("\n")));
        let answer = c.request("textDocument/onTypeFormatting", Json::Obj(params));
        let mut lines: Vec<String> = before.split('\n').map(String::from).collect();
        for e in answer.get("result").and_then(Json::as_array).unwrap() {
            let end = |k: &str| {
                let p = e.get("range").unwrap().get(k).unwrap();
                let of = |f: &str| p.get(f).and_then(Json::as_usize).unwrap();
                (of("line"), of("character"))
            };
            let ((l, from), (_, to)) = (end("start"), end("end"));
            let new = e.get("newText").and_then(Json::as_str).unwrap();
            lines[l].replace_range(from..to, new);
        }
        assert_eq!(lines.join("\n"), after, "{before}");
    }
    c.stop();
    let _ = std::fs::remove_dir_all(&dir);
}
