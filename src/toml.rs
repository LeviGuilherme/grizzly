//! The part of TOML that project files and locks are written in
//! (`specs/019-packages/research.md` R1): tables, keys, strings, integers,
//! booleans, arrays and inline tables, each value with the place it was
//! written. Any other form is an error `E0306` at its place.

use crate::diag::{Diagnostic, Diags};
use crate::span::{FileId, Span};

/// A value and where it was written.
#[derive(Debug, Clone, PartialEq)]
pub struct Value {
    pub kind: Kind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Str(String),
    Int(i64),
    Bool(bool),
    Array(Vec<Value>),
    Table(Vec<Entry>),
}

/// `key = value`.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub key: String,
    pub key_span: Span,
    pub value: Value,
}

/// `[name]` and the entries under it.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// The dotted name, one segment per part: `lock.ansi` is two.
    pub name: Vec<String>,
    pub span: Span,
    pub entries: Vec<Entry>,
}

/// A whole file: the entries before the first table, then the tables.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Doc {
    pub root: Vec<Entry>,
    pub tables: Vec<Table>,
}

impl Doc {
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|t| t.name.join(".") == name)
    }
}

impl Kind {
    /// The name of the kind, for messages.
    pub fn what(&self) -> &'static str {
        match self {
            Kind::Str(_) => "a string",
            Kind::Int(_) => "an integer",
            Kind::Bool(_) => "a boolean",
            Kind::Array(_) => "an array",
            Kind::Table(_) => "a table",
        }
    }
}

/// Reads `text`, the file `file`. Every error is pushed to `diags`; the
/// entries read before it are kept.
pub fn parse(file: FileId, text: &str, diags: &mut Diags) -> Doc {
    let mut p = Reader {
        file,
        src: text.as_bytes(),
        text,
        pos: 0,
        inside: 0,
        diags,
    };
    p.doc()
}

struct Reader<'a> {
    file: FileId,
    src: &'a [u8],
    text: &'a str,
    pos: usize,
    /// How many values are around the one being read.
    inside: usize,
    diags: &'a mut Diags,
}

/// Stops the line being read; the reader goes on at the next one.
struct Stop;

/// How many values may be inside one another.
const NESTED: usize = 20;

impl Reader<'_> {
    fn span(&self, lo: usize, hi: usize) -> Span {
        Span::new(
            self.file,
            lo,
            hi.max(lo + 1).min(self.src.len().max(lo + 1)),
        )
    }

    fn error(&mut self, lo: usize, hi: usize, msg: impl Into<String>) -> Stop {
        let span = self.span(lo, hi);
        self.diags.push(Diagnostic::new("E0306", span, msg));
        Stop
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    /// Spaces and tabs.
    fn blanks(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.pos += 1;
        }
    }

    /// Spaces, tabs, line ends and comments, inside an array.
    fn blanks_and_lines(&mut self) {
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\n' | b'\r') => self.pos += 1,
                Some(b'#') => self.skip_line(),
                _ => return,
            }
        }
    }

    fn skip_line(&mut self) {
        while let Some(c) = self.peek() {
            self.pos += 1;
            if c == b'\n' {
                return;
            }
        }
    }

    /// After a value or a header: only a comment may follow on the line.
    fn end_of_line(&mut self) -> Result<(), Stop> {
        self.blanks();
        match self.peek() {
            None => Ok(()),
            Some(b'\n') => {
                self.pos += 1;
                Ok(())
            }
            Some(b'\r') if self.src.get(self.pos + 1) == Some(&b'\n') => {
                self.pos += 2;
                Ok(())
            }
            Some(b'#') => {
                self.skip_line();
                Ok(())
            }
            Some(_) => {
                let lo = self.pos;
                Err(self.error(lo, lo + 1, "expected the end of the line"))
            }
        }
    }

    fn doc(&mut self) -> Doc {
        let mut doc = Doc::default();
        loop {
            self.blanks_and_lines();
            let Some(c) = self.peek() else { break };
            let line = self.pos;
            let r = if c == b'[' {
                self.header().map(|t| {
                    if doc.tables.iter().any(|o| o.name == t.name) {
                        let (lo, hi) = (t.span.lo as usize, t.span.hi as usize);
                        let name = t.name.join(".");
                        self.error(lo, hi, format!("the table `[{name}]` is written twice"));
                    } else {
                        doc.tables.push(t);
                    }
                })
            } else {
                self.entry().map(|e| {
                    let entries = match doc.tables.last_mut() {
                        Some(t) => &mut t.entries,
                        None => &mut doc.root,
                    };
                    if entries.iter().any(|o| o.key == e.key) {
                        let (lo, hi) = (e.key_span.lo as usize, e.key_span.hi as usize);
                        self.error(lo, hi, format!("the key `{}` is written twice", e.key));
                    } else {
                        entries.push(e);
                    }
                })
            };
            if r.is_err() {
                // Go on at the next line, so one mistake is one error.
                if self.pos == line {
                    self.pos += 1;
                }
                if self.src.get(self.pos.saturating_sub(1)) != Some(&b'\n') {
                    self.skip_line();
                }
            }
        }
        doc
    }

    fn header(&mut self) -> Result<Table, Stop> {
        let lo = self.pos;
        self.pos += 1;
        if self.peek() == Some(b'[') {
            return Err(self.error(
                lo,
                lo + 2,
                "arrays of tables are not part of a project file",
            ));
        }
        let mut name = Vec::new();
        loop {
            self.blanks();
            let (seg, _) = self.key()?;
            name.push(seg);
            self.blanks();
            match self.peek() {
                Some(b'.') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    let at = self.pos;
                    return Err(self.error(at, at + 1, "expected `]`"));
                }
            }
        }
        let span = self.span(lo, self.pos);
        self.end_of_line()?;
        Ok(Table {
            name,
            span,
            entries: Vec::new(),
        })
    }

    /// A bare key (letters, digits, `_` and `-`) or a quoted one.
    fn key(&mut self) -> Result<(String, Span), Stop> {
        let lo = self.pos;
        if matches!(self.peek(), Some(b'"' | b'\'')) {
            let v = if self.peek() == Some(b'"') {
                self.string()?
            } else {
                self.literal()?
            };
            let Kind::Str(s) = v.kind else { unreachable!() };
            return Ok((s, v.span));
        }
        while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        {
            self.pos += 1;
        }
        if self.pos == lo {
            return Err(self.error(lo, lo + 1, "expected a key"));
        }
        Ok((self.text[lo..self.pos].to_string(), self.span(lo, self.pos)))
    }

    fn entry(&mut self) -> Result<Entry, Stop> {
        let e = self.pair()?;
        self.end_of_line()?;
        Ok(e)
    }

    /// `key = value`, without the end of the line.
    fn pair(&mut self) -> Result<Entry, Stop> {
        let (key, key_span) = self.key()?;
        self.blanks();
        if self.peek() == Some(b'.') {
            let at = self.pos;
            return Err(self.error(at, at + 1, "dotted keys are not part of a project file"));
        }
        if self.peek() != Some(b'=') {
            let at = self.pos;
            return Err(self.error(at, at + 1, "expected `=`"));
        }
        self.pos += 1;
        self.blanks();
        let value = self.value()?;
        Ok(Entry {
            key,
            key_span,
            value,
        })
    }

    /// A value. One inside another is counted: a dependency's file is read
    /// before anything else of it is known.
    fn value(&mut self) -> Result<Value, Stop> {
        if self.inside == NESTED {
            let at = self.pos;
            let msg = format!("more than {NESTED} values, one inside the other");
            return Err(self.error(at, at + 1, &msg));
        }
        self.inside += 1;
        let value = self.value_inside();
        self.inside -= 1;
        value
    }

    fn value_inside(&mut self) -> Result<Value, Stop> {
        let lo = self.pos;
        match self.peek() {
            Some(b'"') => {
                if self.src[self.pos..].starts_with(b"\"\"\"") {
                    return Err(self.error(
                        lo,
                        lo + 3,
                        "multi-line strings are not part of a project file",
                    ));
                }
                self.string()
            }
            Some(b'\'') => self.literal(),
            Some(b'[') => self.array(),
            Some(b'{') => self.inline(),
            Some(b't') if self.src[self.pos..].starts_with(b"true") => {
                self.pos += 4;
                Ok(Value {
                    kind: Kind::Bool(true),
                    span: self.span(lo, self.pos),
                })
            }
            Some(b'f') if self.src[self.pos..].starts_with(b"false") => {
                self.pos += 5;
                Ok(Value {
                    kind: Kind::Bool(false),
                    span: self.span(lo, self.pos),
                })
            }
            Some(c) if c.is_ascii_digit() || c == b'-' || c == b'+' => self.integer(),
            _ => Err(self.error(lo, lo + 1, "expected a value")),
        }
    }

    fn integer(&mut self) -> Result<Value, Stop> {
        let lo = self.pos;
        if matches!(self.peek(), Some(b'-' | b'+')) {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b':')
        {
            self.pos += 1;
        }
        let digits: String = self.text[lo..self.pos]
            .chars()
            .filter(|c| *c != '_')
            .collect();
        match digits.parse::<i64>() {
            Ok(n) => Ok(Value {
                kind: Kind::Int(n),
                span: self.span(lo, self.pos),
            }),
            Err(_) => {
                let hi = self.pos;
                Err(self.error(
                    lo,
                    hi,
                    "expected an integer; floats and dates are not part of a project file",
                ))
            }
        }
    }

    fn string(&mut self) -> Result<Value, Stop> {
        let lo = self.pos;
        self.pos += 1;
        let mut out = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(self.error(lo, self.pos, "the string is not closed"));
            };
            match c {
                b'"' => {
                    self.pos += 1;
                    break;
                }
                b'\n' => return Err(self.error(lo, self.pos, "the string is not closed")),
                b'\\' => {
                    let at = self.pos;
                    self.pos += 1;
                    match self.peek() {
                        Some(b'\\') => out.push('\\'),
                        Some(b'"') => out.push('"'),
                        Some(b'n') => out.push('\n'),
                        Some(b't') => out.push('\t'),
                        Some(b'r') => out.push('\r'),
                        Some(b'u') => {
                            let hex = self.text.get(self.pos + 1..self.pos + 5).unwrap_or("");
                            match u32::from_str_radix(hex, 16).ok().and_then(char::from_u32) {
                                Some(ch) if hex.len() == 4 => {
                                    out.push(ch);
                                    self.pos += 4;
                                }
                                _ => {
                                    return Err(self.error(
                                        at,
                                        at + 2,
                                        "a `\\u` escape takes four hexadecimal digits",
                                    ))
                                }
                            }
                        }
                        _ => return Err(self.error(at, at + 2, "an escape that is not known")),
                    }
                    self.pos += 1;
                }
                _ => {
                    // Whole characters, so the text stays valid UTF-8.
                    let ch = self.text[self.pos..].chars().next().unwrap_or('\0');
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        Ok(Value {
            kind: Kind::Str(out),
            span: self.span(lo, self.pos),
        })
    }

    /// `'text'`: no escapes.
    fn literal(&mut self) -> Result<Value, Stop> {
        let lo = self.pos;
        self.pos += 1;
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c == b'\'' {
                let s = self.text[start..self.pos].to_string();
                self.pos += 1;
                return Ok(Value {
                    kind: Kind::Str(s),
                    span: self.span(lo, self.pos),
                });
            }
            if c == b'\n' {
                break;
            }
            self.pos += 1;
        }
        Err(self.error(lo, self.pos, "the string is not closed"))
    }

    fn array(&mut self) -> Result<Value, Stop> {
        let lo = self.pos;
        self.pos += 1;
        let mut items = Vec::new();
        loop {
            self.blanks_and_lines();
            if self.peek() == Some(b']') {
                self.pos += 1;
                break;
            }
            items.push(self.value()?);
            self.blanks_and_lines();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    let at = self.pos;
                    return Err(self.error(at, at + 1, "expected `,` or `]`"));
                }
            }
        }
        Ok(Value {
            kind: Kind::Array(items),
            span: self.span(lo, self.pos),
        })
    }

    /// `{ k = v, ... }`, on one line.
    fn inline(&mut self) -> Result<Value, Stop> {
        let lo = self.pos;
        self.pos += 1;
        let mut entries: Vec<Entry> = Vec::new();
        self.blanks();
        if self.peek() == Some(b'}') {
            self.pos += 1;
        } else {
            loop {
                self.blanks();
                let e = self.pair()?;
                if entries.iter().any(|o| o.key == e.key) {
                    let (l, h) = (e.key_span.lo as usize, e.key_span.hi as usize);
                    return Err(self.error(l, h, format!("the key `{}` is written twice", e.key)));
                }
                entries.push(e);
                self.blanks();
                match self.peek() {
                    Some(b',') => self.pos += 1,
                    Some(b'}') => {
                        self.pos += 1;
                        break;
                    }
                    _ => {
                        let at = self.pos;
                        return Err(self.error(at, at + 1, "expected `,` or `}`"));
                    }
                }
            }
        }
        Ok(Value {
            kind: Kind::Table(entries),
            span: self.span(lo, self.pos),
        })
    }
}

/// A string as a basic TOML string, with its quotes.
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out += "\\\\",
            '"' => out += "\\\"",
            '\n' => out += "\\n",
            '\t' => out += "\\t",
            '\r' => out += "\\r",
            c if (c as u32) < 0x20 => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::span::SourceMap;

    fn read(text: &str) -> (Doc, Vec<(usize, &'static str)>, SourceMap) {
        let mut sources = SourceMap::default();
        let file = sources.add("grizzly.toml".into(), text.into());
        let mut diags = Diags::default();
        let doc = parse(file, text, &mut diags);
        let lines = diags
            .list
            .iter()
            .map(|d| (sources.line_col(d.span.file, d.span.lo).0, d.code))
            .collect();
        (doc, lines, sources)
    }

    fn str_of(v: &Value) -> &str {
        match &v.kind {
            Kind::Str(s) => s,
            k => panic!("not a string: {k:?}"),
        }
    }

    #[test]
    fn values_inside_one_another_have_a_limit() {
        let arrays = |n: usize| format!("a = {}1{}\n", "[".repeat(n), "]".repeat(n));
        assert!(read(&arrays(19)).1.is_empty());
        for n in [20, 100_000] {
            assert_eq!(read(&arrays(n)).1, [(1, "E0306")]);
        }
    }

    #[test]
    fn the_forms_of_the_book() {
        let (doc, errs, _) = read(
            "# a comment\n[package]\nname = \"probe\"   # the name\nversion = \"0.1.0\"\n\n[dependencies]\nansi = { path = \"../ansi\" }\nwire = { git = \"https://example.com/voce/wire.git\", version = \"1.2\", options = { stats = true } }\n\n[build]\ntargets = [\"host\", \"esp32s3\"]\nconst_steps = 1_000_000\n\n[lock.ansi]\n'quoted key' = 'C:\\path'\n",
        );
        assert_eq!(errs, vec![]);
        let pkg = doc.table("package").unwrap();
        assert_eq!(str_of(&pkg.entries[0].value), "probe");
        let deps = doc.table("dependencies").unwrap();
        let Kind::Table(wire) = &deps.entries[1].value.kind else {
            panic!()
        };
        assert_eq!(wire[2].key, "options");
        let build = doc.table("build").unwrap();
        assert_eq!(build.entries[1].value.kind, Kind::Int(1_000_000));
        let lock = doc.table("lock.ansi").unwrap();
        assert_eq!(lock.entries[0].key, "quoted key");
        assert_eq!(str_of(&lock.entries[0].value), "C:\\path");
    }

    #[test]
    fn strings_keep_their_escapes() {
        let (doc, errs, _) = read("a = \"tab\\there \\\"q\\\" \\u00e7 ação\"\n");
        assert_eq!(errs, vec![]);
        assert_eq!(str_of(&doc.root[0].value), "tab\there \"q\" ç ação");
        assert_eq!(quote("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }

    #[test]
    fn a_value_knows_its_line() {
        let (doc, _, sources) = read("[package]\n\nname = \"x\"\n");
        let e = &doc.tables[0].entries[0];
        assert_eq!(sources.line_col(e.value.span.file, e.value.span.lo), (3, 8));
    }

    #[test]
    fn every_malformed_line_is_one_error_at_its_line() {
        let (_, errs, _) = read(concat!(
            "[package]\n",
            "name = \"x\n",           // 2: not closed
            "version = 1.5\n",        // 3: a float
            "a.b = 1\n",              // 4: dotted key
            "c = \"\"\"long\"\"\"\n", // 5: multi-line
            "[[bin]]\n",              // 6: array of tables
            "d = 1 2\n",              // 7: more after the value
            "e = { f = 1\n",          // 8: inline table not closed
            "g\n",                    // 9: no `=`
            "h = 1979-05-27\n",       // 10: a date
            "h2 = 1\n",
            "h2 = 2\n",      // 12: twice
            "[package]\n",   // 13: table twice
            "i = \"\\q\"\n", // 14: unknown escape
        ));
        let lines: Vec<usize> = errs.iter().map(|(l, _)| *l).collect();
        assert_eq!(lines, vec![2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 13, 14]);
        assert!(errs.iter().all(|(_, c)| *c == "E0306"));
    }

    #[test]
    fn windows_line_ends() {
        let (doc, errs, _) = read("[package]\r\nname = \"x\"\r\nversion = \"0.1.0\"\r\n");
        assert_eq!(errs, vec![]);
        assert_eq!(doc.tables[0].entries.len(), 2);
    }
}
