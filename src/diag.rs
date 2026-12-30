//! Diagnostics: an error code, a position in the source and a message,
//! rendered in the format the book shows.

use crate::json::Json;
use crate::span::{SourceMap, Span};

/// A change a tool can apply to fix a diagnostic: the text of `span`
/// becomes `text` (an empty span inserts it).
#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub span: Span,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub code: &'static str,
    pub span: Span,
    pub message: String,
    /// Text written after the marks under the source excerpt.
    pub label: Option<String>,
    pub notes: Vec<String>,
    pub helps: Vec<String>,
    /// The one fix that keeps what the program does, when there is one.
    pub edits: Vec<Edit>,
}

impl Diagnostic {
    pub fn new(code: &'static str, span: Span, message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            code,
            span,
            message: message.into(),
            label: None,
            notes: Vec::new(),
            helps: Vec::new(),
            edits: Vec::new(),
        }
    }

    /// The fix: the text of `span` becomes `text`.
    pub fn edit(mut self, span: Span, text: impl Into<String>) -> Diagnostic {
        self.edits.push(Edit {
            span,
            text: text.into(),
        });
        self
    }

    /// Whether this is a warning, which does not stop a build.
    pub fn is_warning(&self) -> bool {
        self.code.starts_with('W')
    }

    /// The diagnostic as JSON (`specs/020-diagnostics-and-tools/contracts/json.md`).
    pub fn json(&self, sources: &SourceMap) -> Json {
        let place = |span: Span| {
            let (line, column) = sources.line_col(span.file, span.lo);
            let (end_line, end_column) = sources.line_col(span.file, span.hi);
            [
                (
                    "file",
                    Json::str(sources.file(span.file).display.to_string()),
                ),
                ("line", Json::int(line)),
                ("column", Json::int(column)),
                ("end_line", Json::int(end_line)),
                ("end_column", Json::int(end_column)),
            ]
        };
        let texts = |v: &[String]| Json::Arr(v.iter().map(|s| Json::str(s.clone())).collect());
        let mut members = vec![
            ("kind".to_string(), Json::str("diagnostic")),
            (
                "severity".to_string(),
                Json::str(if self.is_warning() {
                    "warning"
                } else {
                    "error"
                }),
            ),
            ("code".to_string(), Json::str(self.code)),
        ];
        members.extend(place(self.span).map(|(k, v)| (k.to_string(), v)));
        members.push(("message".to_string(), Json::str(self.message.clone())));
        members.push((
            "label".to_string(),
            self.label.clone().map_or(Json::Null, Json::Str),
        ));
        members.push(("notes".to_string(), texts(&self.notes)));
        members.push(("helps".to_string(), texts(&self.helps)));
        let fixes = self
            .edits
            .iter()
            .map(|e| {
                let mut m: Vec<(String, Json)> =
                    place(e.span).map(|(k, v)| (k.to_string(), v)).into();
                m.push(("text".to_string(), Json::str(e.text.clone())));
                Json::Obj(m)
            })
            .collect();
        members.push(("fixes".to_string(), Json::Arr(fixes)));
        Json::Obj(members)
    }

    pub fn label(mut self, text: impl Into<String>) -> Diagnostic {
        self.label = Some(text.into());
        self
    }

    pub fn note(mut self, text: impl Into<String>) -> Diagnostic {
        self.notes.push(text.into());
        self
    }

    pub fn help(mut self, text: impl Into<String>) -> Diagnostic {
        self.helps.push(text.into());
        self
    }

    /// The diagnostic as the book prints it.
    pub fn render(&self, sources: &SourceMap) -> String {
        let (line, col) = sources.line_col(self.span.file, self.span.lo);
        let (end_line, end_col) = sources.line_col(self.span.file, self.span.hi);
        let text = sources.line_text(self.span.file, line);
        let gutter = line.to_string().len();
        let pad = " ".repeat(gutter);
        let width = if end_line == line && end_col > col {
            end_col - col
        } else {
            1
        };
        let kind = if self.is_warning() {
            "warning"
        } else {
            "error"
        };
        let mut out = format!("{kind}[{}]: {}\n", self.code, self.message);
        out += &format!(
            " --> {}:{line}:{col}\n",
            sources.file(self.span.file).display
        );
        out += &format!("{pad} |\n");
        out += &format!("{line} | {text}\n");
        let prefix: String = text
            .chars()
            .take(col - 1)
            .map(|c| if c == '\t' { '\t' } else { ' ' })
            .collect();
        let mut marks = format!("{pad} | {prefix}{}", "^".repeat(width));
        if let Some(label) = &self.label {
            marks += " ";
            marks += label;
        }
        out += &marks;
        out += "\n";
        for n in &self.notes {
            out += &format!("  note: {n}\n");
        }
        for h in &self.helps {
            out += &format!("  help: {h}\n");
        }
        out
    }
}

/// The diagnostics collected by a phase. A phase never stops at the first one.
#[derive(Default, Debug)]
pub struct Diags {
    pub list: Vec<Diagnostic>,
}

impl Diags {
    pub fn push(&mut self, d: Diagnostic) {
        self.list.push(d);
    }

    pub fn error(&mut self, code: &'static str, span: Span, message: impl Into<String>) {
        self.push(Diagnostic::new(code, span, message));
    }

    /// The list without a second report of the same code at the same place,
    /// as when a template and one of its instances find the same error.
    pub fn dedup(self) -> Diags {
        let mut seen: std::collections::HashSet<(&'static str, Span)> = Default::default();
        let mut list = Vec::new();
        for d in self.list {
            if seen.insert((d.code, d.span)) {
                list.push(d);
            }
        }
        Diags { list }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn extend(&mut self, other: Diags) {
        self.list.extend(other.list);
    }

    /// The diagnostics in source order.
    pub fn sorted(&self) -> Vec<&Diagnostic> {
        let mut list: Vec<&Diagnostic> = self.list.iter().collect();
        list.sort_by_key(|d| (d.span.file.0, d.span.lo));
        list
    }

    /// Diagnostics in source order, rendered one after the other.
    pub fn render(&self, sources: &SourceMap) -> String {
        let mut list: Vec<&Diagnostic> = self.list.iter().collect();
        list.sort_by_key(|d| (d.span.file.0, d.span.lo));
        let mut out = String::new();
        for d in list {
            out += &d.render(sources);
            out += "\n";
        }
        out
    }
}

/// The name among `names` closest to `name`, when it is close enough to be
/// a likely typo.
pub fn closest<'n>(name: &str, names: impl Iterator<Item = &'n str>) -> Option<&'n str> {
    let mut best: Option<(usize, &str)> = None;
    for n in names {
        let d = distance(name, n);
        if d <= name.len().max(n.len()) / 3 + 1 && best.is_none_or(|(b, _)| d < b) {
            best = Some((d, n));
        }
    }
    best.map(|(_, n)| n)
}

/// Edit distance between two names.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = if ca == *cb {
                prev
            } else {
                1 + prev.min(row[j]).min(cur)
            };
            prev = cur;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::span::{SourceMap, Span};

    /// The layout of a message is the one the book prints (Chapter 6).
    #[test]
    fn renders_as_the_book_shows() {
        let mut sources = SourceMap::default();
        let text = format!("{}    fs.write(&log, \"depois\\n\");\n", "\n".repeat(9));
        let file = sources.add("exemplo.grz".to_string(), text);
        let lo = 9 + 14;
        let d = Diagnostic::new(
            "E0503",
            Span::new(file, lo, lo + 3),
            "`log` was moved and can no longer be used",
        )
        .label("used here, after the move")
        .note("`log` was moved into `finish` on line 9");
        assert_eq!(
            d.render(&sources),
            "error[E0503]: `log` was moved and can no longer be used\n \
             --> exemplo.grz:10:15\n   |\n10 |     fs.write(&log, \"depois\\n\");\n   \
             |               ^^^ used here, after the move\n  note: `log` was moved into `finish` on line 9\n"
        );
    }
}
