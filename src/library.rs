//! The text of the standard library, for the editor to open: go to
//! definition on `List` or `io.println` shows where it is declared
//! (BUG-035). The modules written in Grizzly are shown as they are; what the
//! compiler gives itself is declared in `src/std/decl/`, only to be read.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::lexer::Tok;
use crate::modules::{CHIPS, STD_MODULES};
use crate::span::FileId;

/// What the compiler gives itself: `std.io`, `std.fs` and the language.
const DECLARED: &[(&str, &str)] = &[
    ("io", include_str!("std/decl/io.grz")),
    ("fs", include_str!("std/decl/fs.grz")),
    ("language", include_str!("std/decl/language.grz")),
];

/// The names of the files that are only declarations, and their texts.
pub fn declared() -> &'static [(&'static str, &'static str)] {
    DECLARED
}

/// Where the files are written, beside the cache of the dependencies.
fn dir() -> PathBuf {
    crate::git::cache_dir()
        .with_file_name("std")
        .join(env!("CARGO_PKG_VERSION"))
}

/// The path of the text of `std.<name>`, or of the language.
pub fn path(name: &str) -> PathBuf {
    dir().join(format!("{name}.grz"))
}

/// Whether the file is one this module writes. It is read, not checked.
pub fn is_ours(file: &Path) -> bool {
    let dir = dir();
    file.starts_with(&dir) || std::fs::canonicalize(&dir).is_ok_and(|d| file.starts_with(d))
}

/// Writes the file at `path`, one of [`path`], unless it is there already.
/// The servers of two editors may write it at the same time (BUG-038): each
/// one prepares a file of its own and puts it in place whole.
pub fn write(path: &Path) -> std::io::Result<()> {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("");
    let mut all = STD_MODULES.iter().chain(CHIPS).chain(DECLARED);
    let (Some((_, text)), Some(dir)) = (all.find(|(n, _)| *n == name), path.parent()) else {
        return Ok(());
    };
    let ready = || std::fs::read_to_string(path).is_ok_and(|t| t == *text);
    if ready() {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let own = dir.join(format!(".{name}.{}.{n}", std::process::id()));
    std::fs::write(&own, text)?;
    read_only(&own, true)?;
    // Windows does not write over a read-only file, the one of another server
    // or of another build of this version, nor over one that is being read.
    let mut placed = std::fs::rename(&own, path);
    for _ in 0..20 {
        if placed.is_ok() {
            return Ok(());
        }
        if ready() {
            break;
        }
        let _ = read_only(path, false);
        placed = std::fs::rename(&own, path);
        if placed.is_err() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    if placed.is_ok() {
        return Ok(());
    }
    let _ = read_only(&own, false);
    let _ = std::fs::remove_file(&own);
    if ready() {
        return read_only(path, true);
    }
    placed
}

/// Puts the read-only mark on a file this module wrote, or takes it off.
fn read_only(file: &Path, on: bool) -> std::io::Result<()> {
    let mut rights = std::fs::metadata(file)?.permissions();
    rights.set_readonly(on);
    std::fs::set_permissions(file, rights)
}

/// Where `name` is declared in one of the texts of [`declared`]: the first
/// time, or the last for what a value or a type has (`u8.wrap`, not `wrap`).
pub fn find(text: &str, name: &str, last: bool) -> Option<(usize, usize)> {
    let toks = crate::lexer::lex(FileId(0), text, &mut crate::diag::Diags::default());
    let declares = |i: usize| {
        let before = i.checked_sub(1).map(|p| &toks[p].tok);
        let after = toks.get(i + 1).map(|t| &t.tok);
        matches!(
            before,
            Some(Tok::At | Tok::Struct | Tok::Enum | Tok::Interface)
        ) || matches!(after, Some(Tok::LParen | Tok::Semi | Tok::Comma))
            && !matches!(before, Some(Tok::LParen))
    };
    let mut found = toks
        .iter()
        .enumerate()
        .filter(|(i, t)| matches!(&t.tok, Tok::Ident(n) if n == name) && declares(*i))
        .map(|(_, t)| (t.span.lo as usize, t.span.hi as usize));
    if last {
        found.next_back()
    } else {
        found.next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Many editors open the same file for the first time: each one finds it
    /// whole.
    #[test]
    fn a_file_written_by_many_at_once_is_whole() {
        let base = std::env::temp_dir().join(format!("grizzly-library-{}", std::process::id()));
        let text = DECLARED[0].1;
        for round in 0..40 {
            let dir = base.join(round.to_string());
            let file = dir.join("io.grz");
            if round % 2 == 1 {
                // Another build of the same version left another text.
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(&file, "old").unwrap();
                let mut rights = std::fs::metadata(&file).unwrap().permissions();
                rights.set_readonly(true);
                std::fs::set_permissions(&file, rights).unwrap();
            }
            let start = std::sync::Barrier::new(8);
            std::thread::scope(|s| {
                for _ in 0..8 {
                    s.spawn(|| {
                        start.wait();
                        write(&file).unwrap();
                        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
                    });
                }
            });
            assert!(std::fs::metadata(&file).unwrap().permissions().readonly());
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
