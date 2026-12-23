//! How long the language server takes on a long file. It is a file of its own
//! because `cargo test` runs the files one after the other: beside the tests
//! of `tests/editor.rs`, which use every core, it measured them and not the
//! server (BUG-039).

use std::time::{Duration, Instant};

use grizzly::json::Json;

mod lsp_client;
use lsp_client::{at, uri_of, Client};

/// A file of thousands of lines is answered while the person writes.
#[test]
fn a_long_file_is_answered_in_time() {
    let dir = std::env::temp_dir().join(format!("grizzly-editor-time-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut text = String::from("import std.io;\n\nstruct P { u32 x; }\n");
    for i in 0..1000 {
        text += &format!(
            "u32 f{i}(u32 a) {{\n    P p = {{ .x = a }};\n    io.println(\"{{a}}\");\n    return p.x;\n}}\n"
        );
    }
    text += "void main() {\n    P last = {};\n    last.x = 1;\n}\n";
    let path = dir.join("long.grz");
    std::fs::write(&path, &text).unwrap();
    let uri = uri_of(&path);
    let line = text.lines().position(|l| l == "    last.x = 1;").unwrap();
    let place = at(&uri, line, "    last.".len());
    let mut client = Client::start();
    client.open(&uri, &text);
    let mut times: Vec<Duration> = Vec::new();
    for _ in 0..5 {
        client.change(&uri, &text);
        let start = Instant::now();
        let got = client.request("textDocument/completion", place.clone());
        let list = got.get("result").and_then(Json::as_array).unwrap();
        let label = |x: &Json| x.get("label").and_then(Json::as_str).map(str::to_string);
        assert!(list.iter().any(|x| label(x).as_deref() == Some("x")));
        client.request("textDocument/hover", place.clone());
        times.push(start.elapsed());
    }
    client.stop();
    let _ = std::fs::remove_dir_all(&dir);
    times.sort();
    // Without optimization; the server people run answers in less than a
    // tenth of this.
    assert!(times[2] < Duration::from_secs(2), "{times:?}");
}
