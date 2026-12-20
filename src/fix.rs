//! `grizzly fix` (Chapter 34, research.md R3): the edits the diagnostics
//! carry, applied to the text of a file from its end to its start, each
//! kept only when the file still parses.

use crate::diag::{Diagnostic, Diags};
use crate::span::{FileId, SourceMap};

/// One edit applied to a file, for the listing.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    /// The one-based line of the edit in the text before it.
    pub line: usize,
    pub code: &'static str,
    pub what: String,
}

/// The result of one round on one file.
#[derive(Debug, Default)]
pub struct Round {
    pub text: String,
    pub applied: Vec<Applied>,
    /// Diagnostics whose edit was dropped: the file would not parse.
    pub dropped: Vec<(usize, &'static str)>,
}

/// The files that the diagnostics of `diags` have edits for.
pub fn files(diags: &Diags) -> Vec<FileId> {
    let mut out: Vec<FileId> = Vec::new();
    for d in &diags.list {
        for e in &d.edits {
            if !out.contains(&e.span.file) {
                out.push(e.span.file);
            }
        }
    }
    out
}

/// Applies the edits of `diags` in `file`, from the last to the first. An
/// edit that overlaps one already applied waits for the next round; one
/// after which the file does not parse is dropped.
pub fn round(diags: &Diags, sources: &SourceMap, file: FileId) -> Round {
    let src = &sources.file(file).text;
    let mut edits: Vec<(&Diagnostic, usize, usize, &str)> = Vec::new();
    for d in &diags.list {
        // A diagnostic with more than one edit applies all or none; today
        // each carries one.
        if d.edits.len() != 1 || d.edits[0].span.file != file {
            continue;
        }
        let e = &d.edits[0];
        let (lo, hi) = widen(src, e.span.lo as usize, e.span.hi as usize, &e.text);
        edits.push((d, lo, hi, &e.text));
    }
    edits.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
    let mut out = Round {
        text: src.clone(),
        ..Round::default()
    };
    // The start of the last edit applied: an edit must end before it.
    let mut limit = usize::MAX;
    for (d, lo, hi, text) in edits {
        if hi > limit || (hi == limit && lo == hi && limit != usize::MAX) {
            continue;
        }
        let mut next = out.text.clone();
        next.replace_range(lo..hi, text);
        let line = sources.line_col(file, lo as u32).0;
        if !parses(&next) {
            out.dropped.push((line, d.code));
            continue;
        }
        out.applied.push(Applied {
            line,
            code: d.code,
            what: describe(d, &src[lo..hi], text),
        });
        out.text = next;
        limit = lo;
    }
    out.applied.reverse();
    out.dropped.reverse();
    out
}

/// A removal that leaves only blank space on its lines takes the lines.
fn widen(src: &str, lo: usize, hi: usize, text: &str) -> (usize, usize) {
    if !text.is_empty() {
        return (lo, hi);
    }
    let start = src[..lo].rfind('\n').map_or(0, |i| i + 1);
    let end = src[hi..].find('\n').map_or(src.len(), |i| hi + i + 1);
    let blank = |s: &str| s.chars().all(|c| c == ' ' || c == '\t' || c == '\r');
    if blank(&src[start..lo]) && blank(src[hi..end].trim_end_matches('\n')) {
        (start, end)
    } else {
        (lo, hi)
    }
}

/// Whether a text parses with no error.
pub fn parses(text: &str) -> bool {
    let mut diags = Diags::default();
    let tokens = crate::lexer::lex(FileId(0), text, &mut diags);
    if !diags.is_empty() {
        return false;
    }
    crate::parser::parse(tokens, &mut diags);
    diags.is_empty()
}

/// What an edit changed, as the listing says it.
fn describe(d: &Diagnostic, old: &str, new: &str) -> String {
    match d.code {
        "E0002" => format!("added `{new}`"),
        "E0210" => "the unused result is now given to `_`".into(),
        "E0302" => "marked the function `pub`".into(),
        "E0603" if d.message.contains("default") => {
            "removed a `default` that is never reached".into()
        }
        "E0603" => "removed a `case` that is never reached".into(),
        _ if new.is_empty() => format!("removed `{}`", old.trim()),
        _ if old.is_empty() => format!("added `{}`", new.trim()),
        _ => format!("`{old}` became `{new}`"),
    }
}

/// `N fixes applied, M errors left`.
pub fn summary(fixes: usize, errors: usize) -> String {
    format!(
        "{fixes} fix{} applied, {errors} error{} left",
        if fixes == 1 { "" } else { "es" },
        if errors == 1 { "" } else { "s" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::span::Span;

    fn one(src: &str, code: &'static str, lo: usize, hi: usize, text: &str) -> Round {
        let mut sources = SourceMap::default();
        let f = sources.add("a.grz".into(), src.into());
        let mut diags = Diags::default();
        diags.push(
            Diagnostic::new(code, Span::new(f, lo, hi), "m").edit(Span::new(f, lo, hi), text),
        );
        round(&diags, &sources, f)
    }

    #[test]
    fn applies_an_insertion() {
        let src = "void main() {\n    u32 x = 1\n}\n";
        let at = src.find('1').unwrap() + 1;
        let r = one(src, "E0002", at, at, ";");
        assert_eq!(r.text, "void main() {\n    u32 x = 1;\n}\n");
        assert_eq!(r.applied[0].line, 2);
    }

    #[test]
    fn a_removal_takes_its_blank_lines() {
        let src = "void main() {\n    u32 x = 1;\n    _ = x;\n}\n";
        let lo = src.find("_ =").unwrap();
        let r = one(src, "E0210", lo, lo + 6, "");
        assert_eq!(r.text, "void main() {\n    u32 x = 1;\n}\n");
    }

    #[test]
    fn drops_an_edit_that_does_not_parse() {
        let src = "void main() {\n}\n";
        let r = one(src, "E0205", 0, 4, "{{");
        assert_eq!(r.text, src);
        assert!(r.applied.is_empty());
        assert_eq!(r.dropped, vec![(1, "E0205")]);
    }

    #[test]
    fn summary_counts() {
        assert_eq!(summary(1, 0), "1 fix applied, 0 errors left");
        assert_eq!(summary(2, 1), "2 fixes applied, 1 error left");
    }
}
