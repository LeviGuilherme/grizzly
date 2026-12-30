//! Documentation comments (Chapter 33, research.md R4 of
//! `specs/020-diagnostics-and-tools`): the `///` lines right before an item
//! are its documentation, and the first `//!` lines of a file are the
//! module's. The indented lines of a documentation are examples, which
//! `grizzly test` runs as tests of the item's module.

use crate::ast::{FnDecl, Item, Module};

/// The documentation of one item of a module.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemDoc {
    /// The item's name, with its struct, enum or interface for a member:
    /// `Queue`, `Queue.push`.
    pub path: String,
    /// The text, without the `///` and the one space after it.
    pub text: String,
    /// Whether code outside the module can name it.
    pub public: bool,
    /// The byte offset of the start of the item's first line.
    pub at: usize,
    /// Where each line of `text` starts in the file.
    pub offsets: Vec<usize>,
}

/// The text of the `//!` lines at the top of a file.
pub fn module_doc(src: &str) -> String {
    let mut out = Vec::new();
    for line in src.lines() {
        match line.trim_start().strip_prefix("//!") {
            Some(rest) => out.push(rest.strip_prefix(' ').unwrap_or(rest)),
            None => break,
        }
    }
    out.join("\n")
}

/// The `///` lines right before the line of `offset`, attributes between
/// them allowed; `None` when there are none.
pub fn comment_before(src: &str, offset: usize) -> Option<String> {
    comment_lines(src, offset).map(|(t, _)| t)
}

/// [`comment_before`], with where each of its lines starts in `src`.
fn comment_lines(src: &str, offset: usize) -> Option<(String, Vec<usize>)> {
    let start = src[..offset.min(src.len())]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let mut lines = Vec::new();
    let mut end = start;
    while end > 0 {
        let line_start = src[..end - 1].rfind('\n').map_or(0, |i| i + 1);
        let raw = &src[line_start..end - 1];
        let indent = raw.len() - raw.trim_start().len();
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("///") {
            let (text, skip) = match rest.strip_prefix(' ') {
                Some(r) => (r, 4),
                None => (rest, 3),
            };
            lines.push((text.trim_end(), line_start + indent + skip));
        } else if !line.starts_with('@') {
            break;
        }
        end = line_start;
    }
    if lines.is_empty() {
        return None;
    }
    lines.reverse();
    let text = lines.iter().map(|(l, _)| *l).collect::<Vec<_>>().join("\n");
    Some((text, lines.into_iter().map(|(_, o)| o).collect()))
}

/// Where an item starts: its first line, under any `///` and attributes.
fn line_start(src: &str, offset: usize) -> usize {
    src[..offset.min(src.len())]
        .rfind('\n')
        .map_or(0, |i| i + 1)
}

/// Every item of the module that has documentation, or is public, in the
/// order of the file.
pub fn items(src: &str, m: &Module) -> Vec<ItemDoc> {
    let mut out = Vec::new();
    let mut push = |path: String, public: bool, offset: usize| {
        let found = comment_lines(src, offset);
        if found.is_some() || public {
            let (text, offsets) = found.unwrap_or_default();
            out.push(ItemDoc {
                path,
                text,
                public,
                at: line_start(src, offset),
                offsets,
            });
        }
    };
    let fns =
        |push: &mut dyn FnMut(String, bool, usize), owner: &str, public: bool, fs: &[FnDecl]| {
            for f in fs {
                push(
                    format!("{owner}.{}", f.name),
                    public && f.is_pub,
                    f.ret.span.lo as usize,
                );
            }
        };
    for item in crate::pools::written(m) {
        match item {
            Item::Fn(f) => push(f.name.clone(), f.is_pub, f.ret.span.lo as usize),
            Item::Struct(s) => {
                push(s.name.clone(), s.is_pub, s.name_span.lo as usize);
                for fd in &s.fields {
                    push(
                        format!("{}.{}", s.name, fd.name),
                        s.is_pub && fd.is_pub,
                        fd.ty.span.lo as usize,
                    );
                }
                fns(&mut push, &s.name, s.is_pub, &s.fns);
            }
            Item::Enum(e) => {
                push(e.name.clone(), e.is_pub, e.name_span.lo as usize);
                for v in &e.variants {
                    // A variant is public with its enum; one written on the
                    // enum's line has no documentation of its own.
                    let own = line_start(src, v.span.lo as usize)
                        != line_start(src, e.name_span.lo as usize);
                    if own {
                        push(
                            format!("{}.{}", e.name, v.name),
                            e.is_pub,
                            v.span.lo as usize,
                        );
                    }
                }
                fns(&mut push, &e.name, e.is_pub, &e.fns);
            }
            Item::Interface(i) => {
                push(i.name.clone(), i.is_pub, i.name_span.lo as usize);
                fns(&mut push, &i.name, i.is_pub, &i.fns);
            }
            Item::Const(c) => push(c.name.clone(), c.is_pub, c.ty.span.lo as usize),
            Item::Range(r) => push(r.name.clone(), r.is_pub, r.name_span.lo as usize),
            Item::Assert(_) => {}
            Item::Pool(p) => push(p.name.clone(), p.is_pub, p.name_span.lo as usize),
            Item::Extend(x) => {
                let owner = src[x.ty.span.lo as usize..x.ty.span.hi as usize].to_string();
                fns(&mut push, &owner, true, &x.fns);
            }
        }
    }
    out
}

/// The first paragraph's first line: the summary that lists show.
pub fn summary(text: &str) -> &str {
    text.lines().next().unwrap_or("").trim()
}

/// The examples of a documentation: each run of lines indented by four
/// spaces, blank lines inside it kept, without the indentation.
pub fn examples(text: &str) -> Vec<String> {
    examples_at(text).into_iter().map(|(_, e)| e).collect()
}

/// [`examples`], each with the index of its first line in `text`.
fn examples_at(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    let mut first = 0;
    let mut in_fence = false;
    for (i, line) in text.lines().enumerate() {
        if current.is_empty() {
            first = i;
        }
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        if !in_fence {
            if let Some(code) = line.strip_prefix("    ") {
                current.push(code);
                continue;
            }
            if line.trim().is_empty() && !current.is_empty() {
                current.push("");
                continue;
            }
        }
        flush(&mut current, first, &mut out);
    }
    flush(&mut current, first, &mut out);
    out
}

fn flush(current: &mut Vec<&str>, first: usize, out: &mut Vec<(usize, String)>) {
    while current.last().is_some_and(|l| l.is_empty()) {
        current.pop();
    }
    if !current.is_empty() {
        out.push((first, current.join("\n")));
    }
    current.clear();
}

/// The one-based line and column of a byte offset.
fn line_col(src: &str, offset: usize) -> (usize, usize) {
    let before = &src[..offset.min(src.len())];
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    (
        before.matches('\n').count() + 1,
        before[start..].chars().count() + 1,
    )
}

/// The prefix of the name of a test made from an example.
const PREFIX: &str = "__doc_";

/// The functions `grizzly test` adds to a module for its examples, each a
/// `@test`; one that uses `try` returns `void!Error`, with the module's
/// `Error`. With them, for each of their lines, the line of `src` a message
/// about it names and how many columns to add (research.md R4): an example's
/// own line in the comment.
pub fn tests(docs: &[ItemDoc], m: &Module, src: &str) -> (String, Vec<(usize, isize)>) {
    let has_error = m
        .items
        .iter()
        .any(|i| matches!(i, Item::Enum(e) if e.name == "Error"));
    let mut out = String::new();
    let mut map = Vec::new();
    for d in docs {
        let item_line = line_col(src, d.at).0;
        for (n, (first, code)) in examples_at(&d.text).iter().enumerate() {
            let uses_try = code
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|w| w == "try");
            let ret = if uses_try && has_error {
                "void!Error"
            } else {
                "void"
            };
            out.push_str(&format!(
                "@test\n{ret} {PREFIX}{}_{}() {{\n",
                n + 1,
                d.path.replace('.', "__")
            ));
            map.push((item_line, 0));
            map.push((item_line, 0));
            for (k, line) in code.lines().enumerate() {
                out.push_str("    ");
                out.push_str(line);
                out.push('\n');
                // The code starts four columns after the comment's text.
                let (l, c) = d
                    .offsets
                    .get(first + k)
                    .map_or((item_line, 1), |o| line_col(src, *o));
                map.push((l, c as isize + 4 - 5));
            }
            out.push_str("}\n");
            map.push((item_line, 0));
        }
    }
    (out, map)
}

/// The name a test made from an example shows, as `Queue (doc)`; `None` for
/// any other function.
pub fn test_name(f: &str) -> Option<String> {
    let rest = f.strip_prefix(PREFIX)?;
    let (n, path) = rest.split_once('_')?;
    let path = path.replace("__", ".");
    Some(match n {
        "1" => format!("{path} (doc)"),
        _ => format!("{path} (doc {n})"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> Module {
        let mut d = crate::diag::Diags::default();
        let toks = crate::lexer::lex(crate::span::FileId(0), src, &mut d);
        let m = crate::parser::parse(toks, &mut d);
        assert!(d.is_empty());
        m
    }

    const QUEUE: &str = "//! Queues.
//! Of fixed size.

/// A queue.
///
/// Holds `N` values.
///
///     Queue<u8, 4> q = {};
///     try q.push(7);
pub struct Queue<T, usize N> {
    T[N] data;

    /// Adds a value.
    pub void push(ref Self q, T value) {
    }

    usize spare(const ref Self q) {
        return 0;
    }
}

/// Private, but documented.
@test
void inner() {
}
";

    #[test]
    fn reads_the_comments_of_items() {
        let m = parse(QUEUE);
        assert_eq!(module_doc(QUEUE), "Queues.\nOf fixed size.");
        let docs = items(QUEUE, &m);
        let paths: Vec<&str> = docs.iter().map(|d| d.path.as_str()).collect();
        assert_eq!(paths, ["Queue", "Queue.push", "inner"]);
        assert_eq!(summary(&docs[0].text), "A queue.");
        assert_eq!(docs[1].text, "Adds a value.");
        assert!(!docs[2].public);
    }

    #[test]
    fn finds_the_examples() {
        let m = parse(QUEUE);
        let docs = items(QUEUE, &m);
        assert_eq!(
            examples(&docs[0].text),
            ["Queue<u8, 4> q = {};\ntry q.push(7);"]
        );
        let (t, map) = tests(&docs, &m, QUEUE);
        assert!(t.starts_with("@test\nvoid __doc_1_Queue() {\n    Queue<u8, 4> q = {};\n"));
        assert_eq!(t.lines().count(), map.len());
        // `try q.push(7);` is on line 9, its `t` in column 9.
        assert_eq!(map[3], (9, 4));
        assert_eq!(test_name("__doc_1_Queue").as_deref(), Some("Queue (doc)"));
        assert_eq!(
            test_name("__doc_2_Queue__push").as_deref(),
            Some("Queue.push (doc 2)")
        );
        assert_eq!(test_name("push"), None);
    }

    #[test]
    fn a_fenced_block_is_not_an_example() {
        assert!(examples("text\n```\n    not run\n```\n").is_empty());
        assert_eq!(examples("a\n\n    one\n\n    two\nb").len(), 1);
    }
}
