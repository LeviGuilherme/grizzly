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
