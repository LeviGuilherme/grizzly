//! `--watch` (Chapter 34, research.md R3): the command runs again each time
//! a file of the package is written. The driver reads the modification
//! time and size of every file every 250 ms and waits for 100 ms without a
//! change, so that an editor's writes end before the build starts.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How often the files are read.
pub const POLL: Duration = Duration::from_millis(250);
/// How long the files must stay the same before the command runs again.
pub const QUIET: Duration = Duration::from_millis(100);

/// The modification time and size of every file.
pub type Stamps = BTreeMap<PathBuf, (Option<SystemTime>, u64)>;

/// The stamps of the files under `roots`, skipping `build/` and folders
/// whose name starts with `.`.
pub fn stamps(roots: &[PathBuf]) -> Stamps {
    let mut out = Stamps::new();
    for r in roots {
        walk(r, &mut out);
    }
    out
}

fn walk(path: &Path, out: &mut Stamps) {
    let Ok(meta) = std::fs::metadata(path) else {
        return;
    };
    if meta.is_file() {
        out.insert(path.to_path_buf(), (meta.modified().ok(), meta.len()));
        return;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return;
    };
    let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    children.sort();
    for c in children {
        let name = c.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if c.is_dir() && (name == "build" || name.starts_with('.')) {
            continue;
        }
        walk(&c, out);
    }
}

/// Waits for the stamps to change and then stay the same for [`QUIET`];
/// `read` gives the stamps and `sleep` waits (both replaced in the tests).
pub fn wait(
    last: &Stamps,
    mut read: impl FnMut() -> Stamps,
    mut sleep: impl FnMut(Duration),
) -> Stamps {
    let mut now = read();
    while now == *last {
        sleep(POLL);
        now = read();
    }
    loop {
        sleep(QUIET);
        let again = read();
        if again == now {
            return now;
        }
        now = again;
    }
}

/// Runs `command` once, then again after every change under `roots`, for
/// as long as the process lives.
pub fn run(roots: impl Fn() -> Vec<PathBuf>, mut command: impl FnMut() -> i32) -> i32 {
    loop {
        let before = stamps(&roots());
        command();
        eprintln!("watching for changes (Ctrl+C ends)");
        wait(&before, || stamps(&roots()), std::thread::sleep);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(n: u64) -> Stamps {
        let mut s = Stamps::new();
        s.insert(PathBuf::from("a.grz"), (None, n));
        s
    }

    #[test]
    fn waits_for_the_writes_to_end() {
        // The file changes twice in a row, then stays the same.
        let reads = [at(1), at(1), at(2), at(3), at(3)];
        let mut i = 0;
        let mut slept = Vec::new();
        let got = wait(
            &at(1),
            || {
                i += 1;
                reads[i - 1].clone()
            },
            |d| slept.push(d),
        );
        assert_eq!(got, at(3));
        assert_eq!(slept, vec![POLL, POLL, QUIET, QUIET]);
    }
}
