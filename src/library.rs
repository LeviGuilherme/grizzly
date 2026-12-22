//! The text of the standard library, for the editor to open: go to
//! definition on `List` or `io.println` shows where it is declared
//! (BUG-035). The modules written in Grizzly are shown as they are; what the
//! compiler gives itself is declared in `src/std/decl/`, only to be read.

use std::path::{Path, PathBuf};

use crate::lexer::Tok;
use crate::modules::STD_MODULES;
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
pub fn write(path: &Path) -> std::io::Result<()> {
    let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("");
    let mut all = STD_MODULES.iter().chain(DECLARED);
    let Some((_, text)) = all.find(|(n, _)| *n == name) else {
        return Ok(());
    };
    if std::fs::read_to_string(path).is_ok_and(|t| t == *text) {
        return Ok(());
    }
    std::fs::create_dir_all(dir())?;
    // Another version of the compiler being built may have left one.
    let _ = std::fs::remove_file(path);
    std::fs::write(path, text)?;
    let mut rights = std::fs::metadata(path)?.permissions();
    rights.set_readonly(true);
    std::fs::set_permissions(path, rights)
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
