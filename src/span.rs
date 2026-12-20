//! Source files and positions in them.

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

/// Every source file of a compilation.
#[derive(Default)]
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

    /// The text of a one-based line, without the line ending.
    pub fn line_text(&self, file: FileId, line: usize) -> &str {
        let f = self.file(file);
        let start = f.line_starts[line - 1];
        let end = f.line_starts.get(line).copied().unwrap_or(f.text.len());
        f.text[start..end].trim_end_matches(['\n', '\r'])
    }
}
