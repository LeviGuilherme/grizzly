//! A client of `grizzly lsp` for the tests: the framing of the protocol over
//! the server's standard input and output.

// Each test uses a part of it.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use grizzly::json::Json;

pub fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

pub struct Client {
    child: Child,
    input: ChildStdin,
    rx: mpsc::Receiver<Json>,
    next: usize,
    /// Notifications that came while waiting for an answer.
    pub pending: std::collections::VecDeque<Json>,
}

impl Client {
    pub fn start() -> Client {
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

    pub fn send(&mut self, v: Json) {
        let body = v.text();
        write!(self.input, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        self.input.flush().unwrap();
    }

    pub fn notify(&mut self, method: &str, params: Json) {
        self.send(Json::obj([
            ("jsonrpc", Json::str("2.0")),
            ("method", Json::str(method)),
            ("params", params),
        ]));
    }

    /// Sends a request and waits for its answer, setting aside the
    /// notifications that come before it.
    pub fn request(&mut self, method: &str, params: Json) -> Json {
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
    pub fn diagnostics(&mut self, uri: &str) -> Vec<(String, usize)> {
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

    pub fn open(&mut self, uri: &str, text: &str) {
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

    pub fn change(&mut self, uri: &str, text: &str) {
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

    pub fn stop(mut self) {
        let r = self.request("shutdown", Json::Null);
        assert_eq!(r.get("result"), Some(&Json::Null));
        self.notify("exit", Json::Null);
        let status = self.child.wait().unwrap();
        assert!(status.success());
    }
}

pub fn at(uri: &str, line: usize, character: usize) -> Json {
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

pub fn uri_of(p: &Path) -> String {
    let p = std::fs::canonicalize(p).unwrap();
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.strip_prefix("//?/").unwrap_or(&s).replace(' ', "%20");
    if s.starts_with('/') {
        format!("file://{s}")
    } else {
        format!("file:///{s}")
    }
}
