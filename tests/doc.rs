//! `grizzly doc` and `grizzly check --docs` (FEAT-027, research.md R4): the
//! listing of Chapter 33, the pages in `build/doc` and the warning `W0001`.
//! The examples of the documentation run as tests in the suite
//! (`tests/etapa-5/test/`).

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> PathBuf {
    std::env::var_os("GRIZZLY_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_grizzly")))
}

fn wire() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/etapa-5/test/t02_the_examples_of_the_documentation_are_tests/wire")
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            copy(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

#[test]
fn the_list_is_the_book_s() {
    let out = Command::new(bin())
        .arg("doc")
        .arg(wire())
        .arg("--list")
        .output()
        .unwrap();
    assert!(out.status.success());
    // Chapter 33, "A interface pública".
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"),
        "wire
  enum Error { Full }
  struct Queue<T, usize N> : Zero where N > 0
    void!Error push(ref Self, T)
    T? pop(ref Self)
    usize len(const ref Self)
    bool contains(const ref Self, T) where T: Eq
"
    );
}

/// A public pool, and under each function the pools it changes (Chapter 24).
#[test]
fn the_list_says_what_a_function_changes() {
    let dir = std::env::temp_dir().join(format!("grizzly-doc-pool-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    std::fs::write(&main, POOLS).unwrap();
    let out = Command::new(bin())
        .args(["doc", "--list"])
        .arg(&main)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"),
        "main
  pool Tasks : Task[16]
  struct Report
    pool Lines : u32[] in mem.heap
  ref struct Task
    str name
    bool done
    void end(Tasks.Id)
      changes Later
      edits Tasks
  void!list.Error clear_done()
    changes Tasks
  usize count()
"
    );
}

/// Under each function the locks it takes, and whether it may wait
/// (Chapter 26).
#[test]
fn the_list_says_what_a_function_locks() {
    let dir = std::env::temp_dir().join(format!("grizzly-doc-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.grz");
    std::fs::write(&main, LOCKS).unwrap();
    let out = Command::new(bin())
        .args(["doc", "--list"])
        .arg(&main)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"),
        "main
  Atomic<u32> count
  struct Account
    void add(const ref Self, u32)
      locks Account.balance, total
      may wait
  u32 own()
    may wait
  void rest()
    may wait
  u32 plain()
"
    );
}

const LOCKS: &str = r#"import std.sync: Atomic, Mutex;
import std.task;
import std.time;

/// How many there were.
pub Atomic<u32> count = {};
Mutex<u32> total = {};

/// Whose money it is.
pub struct Account {
    Mutex<u32> balance;

    /// More money.
    pub void add(const ref Self account, u32 amount) {
        account.balance.lock(b => {
            b += amount;
        });
        sum(total, amount);
    }
}

void sum(const ref Mutex<u32> any, u32 amount) {
    any.lock(t => {
        t += amount;
    });
}

/// With a lock that nobody else sees.
pub u32 own() {
    Mutex<u32> mine = sync.mutex(3);
    return mine.lock(m => m);
}

/// A moment.
pub void rest() {
    task.sleep(time.ms(1));
}

/// Nothing of this.
pub u32 plain() {
    return count.get();
}

void main() {
}
"#;

const POOLS: &str = r#"import std.io;
import std.list: List;
import std.mem;

/// The tasks of a test.
pub pool Tasks : Task[16];

pool Later : u32[4];

/// What was found.
pub struct Report {
    /// One number for each task.
    pub pool Lines : u32[] in mem.heap;
    pool Seen : u32[2];
}

/// One task.
pub ref struct Task {
    /// Its name.
    pub str name;
    pub bool done;

    /// Ends the task.
    pub void end(Tasks.Id id) {
        Tasks[id].done = true;
        Later.clear();
    }
}

/// Takes out the tasks that ended.
pub void!list.Error clear_done() {
    List<Tasks.Id, 16> done = {};
    try done.add_all(Tasks.ids().filter(id => Tasks[id].done));
    for (id in done) {
        _ = Tasks.remove(id);
    }
}

/// How many.
pub usize count() {
    return Tasks.len();
}

void main() {
    io.println("{}", count());
}
"#;

#[test]
fn the_pages_are_written_in_build_doc() {
    let dir = std::env::temp_dir().join(format!("grizzly-doc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy(&wire(), &dir);
    let out = Command::new(bin()).arg("doc").arg(&dir).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let index = std::fs::read_to_string(dir.join("build/doc/index.html")).unwrap();
    let page = std::fs::read_to_string(dir.join("build/doc/wire.html")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(index.contains("<a href=\"wire.html\">"));
    // Each public item, its signature and its text; no script.
    assert!(page.contains("<h3 id=\"Queue.push\"><code>void!Error push(ref Self, T)</code></h3>"));
    assert!(page.contains("<p>Puts a value at the end of the queue.</p>"));
    assert!(page.contains("<pre><code>Queue&lt;u8, 4&gt; bytes = {};"));
    assert!(!page.contains("<script"));
}

/// Chapter 30: what the package and its dependencies forbid to themselves, and
/// the functions that never trap.
#[test]
fn what_a_package_forbids_is_listed() {
    let dir = std::env::temp_dir().join(format!("grizzly-doc-forbid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for d in ["app/src", "dep/src"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    write(
        "app/grizzly.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nforbid = [\"recursion\", \"trap\"]\n\n[dependencies]\ndep = { path = \"../dep\" }\n",
    );
    write(
        "app/src/lib.grz",
        "import dep;\n\n@no_traps\npub u8 two() {\n    return dep.one();\n}\n",
    );
    write(
        "dep/grizzly.toml",
        "[package]\nname = \"dep\"\nversion = \"0.1.0\"\nforbid = [\"float\"]\n",
    );
    write("dep/src/lib.grz", "pub u8 one() {\n    return 1;\n}\n");
    let out = Command::new(bin())
        .args(["doc", "--list"])
        .arg(dir.join("app"))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).replace('\r', "");
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        text, "app forbids recursion, trap\ndep forbids float\napp\n  @no_traps u8 two()\n",
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The places of the warnings of `check --docs`, by code and line.
fn warnings(extra: &[&str]) -> (Option<i32>, Vec<(String, usize)>) {
    let out = Command::new(bin())
        .arg("check")
        .arg(wire())
        .arg("--docs")
        .args(extra)
        .args(["--format", "json"])
        .output()
        .unwrap();
    let mut found = Vec::new();
    for line in String::from_utf8_lossy(&out.stderr).lines() {
        let v = grizzly::json::Json::parse(line).unwrap();
        if v.get("kind").and_then(|k| k.as_str()) == Some("diagnostic") {
            assert_eq!(v.get("severity").and_then(|s| s.as_str()), Some("warning"));
            found.push((
                v.get("code").and_then(|c| c.as_str()).unwrap().to_string(),
                v.get("line").and_then(|l| l.as_usize()).unwrap(),
            ));
        }
    }
    (out.status.code(), found)
}

#[test]
fn a_public_item_without_documentation_is_a_warning() {
    let want = vec![("W0001".to_string(), 8), ("W0001".to_string(), 57)];
    assert_eq!(warnings(&[]), (Some(0), want.clone()));
    assert_eq!(warnings(&["--deny-warnings"]), (Some(1), want));
}
