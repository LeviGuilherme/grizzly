//! `grizzly lsp` (FEAT-028, research.md R5): each request the book names,
//! on a program written to a temporary folder, through the protocol's own
//! framing on standard input and output.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use grizzly::json::Json;

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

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

struct Client {
    child: Child,
    input: ChildStdin,
    rx: mpsc::Receiver<Json>,
    next: usize,
    /// Notifications that came while waiting for an answer.
    pending: std::collections::VecDeque<Json>,
}

impl Client {
    fn start() -> Client {
        let mut child = Command::new(bin())
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let out = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut r = BufReader::new(out);
            loop {
                let mut len = 0;
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 {
                        return;
                    }
                    let line = line.trim_end();
                    if line.is_empty() {
                        break;
                    }
                    if let Some(v) = line.strip_prefix("Content-Length:") {
                        len = v.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; len];
                if r.read_exact(&mut body).is_err() {
                    return;
                }
                let v = Json::parse(&String::from_utf8_lossy(&body)).unwrap();
                if tx.send(v).is_err() {
                    return;
                }
            }
        });
        Client {
            child,
            input,
            rx,
            next: 0,
            pending: Default::default(),
        }
    }

    fn send(&mut self, v: Json) {
        let body = v.text();
        write!(self.input, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        self.input.flush().unwrap();
    }

    fn notify(&mut self, method: &str, params: Json) {
        self.send(Json::obj([
            ("jsonrpc", Json::str("2.0")),
            ("method", Json::str(method)),
            ("params", params),
        ]));
    }

    /// Sends a request and waits for its answer, setting aside the
    /// notifications that come before it.
    fn request(&mut self, method: &str, params: Json) -> Json {
        self.next += 1;
        let id = self.next;
        self.send(Json::obj([
            ("jsonrpc", Json::str("2.0")),
            ("id", Json::int(id)),
            ("method", Json::str(method)),
            ("params", params),
        ]));
        loop {
            let v = self
                .rx
                .recv_timeout(Duration::from_secs(30))
                .expect("an answer");
            if v.get("id").and_then(Json::as_usize) == Some(id) {
                return v;
            }
            self.pending.push_back(v);
        }
    }

    /// The next diagnostics published for `uri`.
    fn diagnostics(&mut self, uri: &str) -> Vec<(String, usize)> {
        loop {
            let v = match self.pending.pop_front() {
                Some(v) => v,
                None => self
                    .rx
                    .recv_timeout(Duration::from_secs(30))
                    .expect("diagnostics"),
            };
            if v.get("method").and_then(Json::as_str) != Some("textDocument/publishDiagnostics") {
                continue;
            }
            let p = v.get("params").unwrap();
            if p.get("uri").and_then(Json::as_str) != Some(uri) {
                continue;
            }
            return p
                .get("diagnostics")
                .and_then(Json::as_array)
                .unwrap()
                .iter()
                .map(|d| {
                    (
                        d.get("code").and_then(Json::as_str).unwrap().to_string(),
                        d.get("range")
                            .and_then(|r| r.get("start"))
                            .and_then(|s| s.get("line"))
                            .and_then(Json::as_usize)
                            .unwrap(),
                    )
                })
                .collect();
        }
    }

    fn open(&mut self, uri: &str, text: &str) {
        self.notify(
            "textDocument/didOpen",
            Json::obj([(
                "textDocument",
                Json::obj([
                    ("uri", Json::str(uri)),
                    ("languageId", Json::str("grizzly")),
                    ("version", Json::int(1)),
                    ("text", Json::str(text)),
                ]),
            )]),
        );
    }

    fn change(&mut self, uri: &str, text: &str) {
        self.notify(
            "textDocument/didChange",
            Json::obj([
                (
                    "textDocument",
                    Json::obj([("uri", Json::str(uri)), ("version", Json::int(2))]),
                ),
                (
                    "contentChanges",
                    Json::Arr(vec![Json::obj([("text", Json::str(text))])]),
                ),
            ]),
        );
    }

    fn stop(mut self) {
        let r = self.request("shutdown", Json::Null);
        assert_eq!(r.get("result"), Some(&Json::Null));
        self.notify("exit", Json::Null);
        let status = self.child.wait().unwrap();
        assert!(status.success());
    }
}

fn at(uri: &str, line: usize, character: usize) -> Json {
    Json::obj([
        ("textDocument", Json::obj([("uri", Json::str(uri))])),
        (
            "position",
            Json::obj([
                ("line", Json::int(line)),
                ("character", Json::int(character)),
            ]),
        ),
    ])
}

fn uri_of(p: &Path) -> String {
    let p = std::fs::canonicalize(p).unwrap();
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.strip_prefix("//?/").unwrap_or(&s).replace(' ', "%20");
    if s.starts_with('/') {
        format!("file://{s}")
    } else {
        format!("file:///{s}")
    }
}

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
