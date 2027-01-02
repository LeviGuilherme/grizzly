//! Source files and positions in them.

use std::collections::HashMap;
use std::path::Path;

/// Index of a file in the [`SourceMap`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct FileId(pub u32);

/// A byte range in one source file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Span {
    pub file: FileId,
    pub lo: u32,
    pub hi: u32,
}

impl Span {
    pub fn new(file: FileId, lo: usize, hi: usize) -> Span {
        Span {
            file,
            lo: lo as u32,
            hi: hi as u32,
        }
    }

    /// The smallest span that covers both.
    pub fn to(self, other: Span) -> Span {
        Span {
            file: self.file,
            lo: self.lo.min(other.lo),
            hi: self.hi.max(other.hi),
        }
    }
}

/// The lines added after a file's own text and the lines messages about
/// them name: see [`SourceMap::add_mapped`].
pub type Added = (usize, Vec<(usize, isize)>);

/// One loaded source file.
#[derive(Debug, Clone)]
pub struct SourceFile {
    /// The path shown in diagnostics and traps.
    pub display: String,
    pub text: String,
    line_starts: Vec<usize>,
    /// For a text with code added after the file's own (the examples of
    /// its documentation, Chapter 33): the first added line, zero-based,
    /// and for each added line the line messages name and the columns to
    /// add.
    added: Option<Added>,
}

thread_local! {
    /// Texts that stand for files, by their full path: the files open in
    /// the editor of `grizzly lsp`, with what is not saved yet.
    static OPEN: std::cell::RefCell<HashMap<std::path::PathBuf, String>> =
        std::cell::RefCell::new(HashMap::new());
}

/// Gives the texts that stand for files (see [`read_source`]).
pub fn set_open_files(files: HashMap<std::path::PathBuf, String>) {
    OPEN.with(|o| *o.borrow_mut() = files);
}

/// The one name of a file, with no link in it. Windows gives it with `\\?\`
/// before it, and no `/` is a separator after that: a header that Clang finds
/// by such a name cannot include the one beside it (BUG-103).
pub fn full_path(path: &Path) -> std::path::PathBuf {
    std::fs::canonicalize(path)
        .map(plain)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf())
}

fn plain(path: std::path::PathBuf) -> std::path::PathBuf {
    let Some(text) = path.to_str() else {
        return path;
    };
    match text.strip_prefix(r"\\?\") {
        Some(rest) => match rest.strip_prefix(r"UNC\") {
            Some(shared) => format!(r"\\{shared}").into(),
            // Only the long form may have more than this.
            None if rest.len() < 260 => rest.into(),
            None => path,
        },
        None => path,
    }
}

/// The text of a source file: the one open in the editor, if any.
pub fn read_source(path: &Path) -> std::io::Result<String> {
    let full = full_path(path);
    if let Some(text) = OPEN.with(|o| o.borrow().get(&full).cloned()) {
        return Ok(text);
    }
    std::fs::read_to_string(path)
}

/// Every source file of a compilation.
#[derive(Debug, Clone, Default)]
pub struct SourceMap {
    files: Vec<SourceFile>,
}

impl SourceMap {
    pub fn add(&mut self, display: String, text: String) -> FileId {
        let mut line_starts = vec![0];
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(i + 1);
            }
        }
        self.files.push(SourceFile {
            display,
            text,
            line_starts,
            added: None,
        });
        FileId(self.files.len() as u32 - 1)
    }

    /// [`add`](Self::add) for a text whose lines from `from` (zero-based)
    /// on were added to the file: messages about the added line `i` name
    /// the line `map[i].0`, with `map[i].1` columns more.
    pub fn add_mapped(
        &mut self,
        display: String,
        text: String,
        from: usize,
        map: Vec<(usize, isize)>,
    ) -> FileId {
        let id = self.add(display, text);
        self.files[id.0 as usize].added = Some((from, map));
        id
    }

    /// The file shown as `display`.
    pub fn find(&self, display: &str) -> Option<FileId> {
        self.files
            .iter()
            .position(|f| f.display == display)
            .map(|i| FileId(i as u32))
    }

    /// How many files there are.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn file(&self, id: FileId) -> &SourceFile {
        &self.files[id.0 as usize]
    }

    /// One-based line and column (in characters) of a byte offset.
    pub fn line_col(&self, file: FileId, offset: u32) -> (usize, usize) {
        let f = self.file(file);
        let offset = offset as usize;
        let line = match f.line_starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        let start = f.line_starts[line];
        let end = offset.min(f.text.len());
        let col = f
            .text
            .get(start..end)
            .map_or(end - start, |s| s.chars().count());
        if let Some((from, map)) = &f.added {
            if let Some((l, shift)) = line.checked_sub(*from).and_then(|i| map.get(i)) {
                return (*l, (col as isize + 1 + shift).max(1) as usize);
            }
        }
        (line + 1, col + 1)
    }

    /// Where the text of a one-based line is, without the spaces around it.
    pub fn line_span(&self, file: FileId, line: usize) -> Span {
        let Some(start) = self.file(file).line_starts.get(line - 1) else {
            return Span::default();
        };
        let text = self.line_text(file, line);
        let lo = start + text.len() - text.trim_start().len();
        Span::new(file, lo, lo + text.trim().len())
    }

    /// The text of a one-based line, without the line ending.
    pub fn line_text(&self, file: FileId, line: usize) -> &str {
        let f = self.file(file);
        let start = f.line_starts[line - 1];
        let end = f.line_starts.get(line).copied().unwrap_or(f.text.len());
        f.text[start..end].trim_end_matches(['\n', '\r'])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_file_has_no_prefix_of_windows() {
        let same = |a: &str, b: &str| assert_eq!(plain(a.into()), Path::new(b));
        same(r"\\?\C:\a\b.h", r"C:\a\b.h");
        same(r"\\?\UNC\host\a\b.h", r"\\host\a\b.h");
        same("/a/b.h", "/a/b.h");
        // One that only the long form can have.
        let long = format!(r"\\?\C:\{}", "a".repeat(300));
        same(&long, &long);
    }
}
