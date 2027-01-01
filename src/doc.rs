//! `grizzly doc` and `grizzly check --docs` (Chapters 33 and 34, research.md
//! R4 of `specs/020-diagnostics-and-tools`): the public interface of the
//! package's modules, as a listing or as pages in `build/doc`, and the
//! warning `W0001` for a public item without documentation.

use std::path::Path;

use crate::ast::{EnumDecl, FnDecl, Item, ParamMode, StructDecl};
use crate::changes::Notes;
use crate::deps::Graph;
use crate::diag::{Diagnostic, Diags};
use crate::docs;
use crate::markdown::{escape, inline, to_html};
use crate::modules::{LoadedModule, Program};
use crate::span::{SourceMap, Span};

/// One public item of a module, as the listing and the pages show it.
struct Entry {
    /// `Queue`, `Queue.push`.
    path: String,
    /// The signature, one line.
    sig: String,
    /// Under a struct, enum, interface or `extend`.
    member: bool,
    text: String,
    span: Span,
}

/// The modules of the package being built, the entry first, with their
/// public items.
fn modules<'a>(
    prog: &'a Program,
    sources: &SourceMap,
    notes: &Notes,
) -> Vec<(&'a LoadedModule, Vec<Entry>)> {
    let mut list: Vec<&LoadedModule> = prog.modules.iter().filter(|m| m.package == 0).collect();
    list.sort_by_key(|m| m.key != prog.modules[prog.entry].key);
    list.into_iter()
        .map(|m| (m, entries(m, sources, notes)))
        .collect()
}

fn entries(m: &LoadedModule, sources: &SourceMap, notes: &Notes) -> Vec<Entry> {
    let src = &sources.file(m.file).text;
    let text = |s: Span| norm(&src[s.lo as usize..(s.hi as usize).min(src.len())]);
    let found = docs::items(src, &m.ast);
    let doc_of = |path: &str| {
        found
            .iter()
            .find(|d| d.path == path)
            .map(|d| d.text.clone())
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    let fns = |out: &mut Vec<Entry>, owner: &str, fs: &[FnDecl], all: bool| {
        for f in fs.iter().filter(|f| all || f.is_pub) {
            let path = format!("{owner}.{}", f.name);
            out.push(Entry {
                sig: fn_sig(src, f),
                text: doc_of(&path),
                path,
                member: true,
                span: f.name_span,
            });
        }
    };
    for item in crate::pools::written(&m.ast) {
        match item {
            Item::Pool(p) if p.is_pub => out.push(Entry {
                path: p.name.clone(),
                sig: text(p.span).trim_end_matches(';').to_string(),
                member: false,
                text: doc_of(&p.name),
                span: p.name_span,
            }),
            Item::Fn(f) if f.is_pub && f.attrs.iter().all(|a| a.name != "test") => {
                out.push(Entry {
                    path: f.name.clone(),
                    sig: fn_sig(src, f),
                    member: false,
                    text: doc_of(&f.name),
                    span: f.name_span,
                });
            }
            Item::Struct(s) if s.is_pub => {
                out.push(Entry {
                    path: s.name.clone(),
                    sig: struct_sig(src, s),
                    member: false,
                    text: doc_of(&s.name),
                    span: s.name_span,
                });
                for fd in s.fields.iter().filter(|f| f.is_pub) {
                    let path = format!("{}.{}", s.name, fd.name);
                    let pool = s.pools.iter().find(|p| p.name_span == fd.span);
                    out.push(Entry {
                        sig: match pool {
                            Some(p) => text(p.span).trim_end_matches(';').to_string(),
                            None => format!("{} {}", text(fd.ty.span), fd.name),
                        },
                        text: doc_of(&path),
                        path,
                        member: true,
                        span: fd.span,
                    });
                }
                fns(&mut out, &s.name, &s.fns, false);
            }
            Item::Enum(e) if e.is_pub => {
                out.push(Entry {
                    path: e.name.clone(),
                    sig: enum_sig(src, e),
                    member: false,
                    text: doc_of(&e.name),
                    span: e.name_span,
                });
                fns(&mut out, &e.name, &e.fns, false);
            }
            Item::Interface(i) if i.is_pub => {
                out.push(Entry {
                    path: i.name.clone(),
                    sig: format!("interface {}", i.name),
                    member: false,
                    text: doc_of(&i.name),
                    span: i.name_span,
                });
                fns(&mut out, &i.name, &i.fns, true);
            }
            Item::Const(c) if c.is_pub => out.push(Entry {
                path: c.name.clone(),
                sig: format!(
                    "{}{} {}",
                    if c.global { "" } else { "const " },
                    text(c.ty.span),
                    c.name
                ),
                member: false,
                text: doc_of(&c.name),
                span: c.name_span,
            }),
            Item::Range(r) => {
                if r.is_pub {
                    out.push(Entry {
                        path: r.name.clone(),
                        sig: format!(
                            "type {} = {} in {}",
                            r.name,
                            text(r.base.span),
                            text(r.lo.span.to(r.hi.span))
                        ),
                        member: false,
                        text: doc_of(&r.name),
                        span: r.name_span,
                    });
                }
            }
            Item::Extend(x) => {
                let owner = text(x.ty.span);
                let iface = match &x.iface.module {
                    Some(m) => format!("{m}.{}", x.iface.name),
                    None => x.iface.name.clone(),
                };
                out.push(Entry {
                    path: format!("{owner} : {iface}"),
                    sig: format!("extend {owner} : {iface}"),
                    member: false,
                    text: String::new(),
                    span: x.span,
                });
                fns(&mut out, &owner, &x.fns, true);
            }
            _ => {}
        }
    }
    // What a function does to pools goes under it (Chapter 24).
    for e in &mut out {
        for line in notes.get(&e.span).into_iter().flat_map(|n| n.lines()) {
            e.sig.push_str("\n  ");
            e.sig.push_str(line);
        }
    }
    out
}

/// Spaces and line breaks of a piece of source as single spaces.
fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn slice(src: &str, lo: u32, hi: u32) -> &str {
    &src[(lo as usize).min(src.len())..(hi as usize).min(src.len())]
}

/// `void!Error push(ref Self, T) where T: Eq`: the parameters by their
/// types, as Chapter 33 lists them.
fn fn_sig(src: &str, f: &FnDecl) -> String {
    let no_traps = f.attrs.iter().any(|a| a.name == "no_traps");
    let mut s = format!(
        "{}{} {}",
        if no_traps { "@no_traps " } else { "" },
        norm(slice(src, f.ret.span.lo, f.ret.span.hi)),
        f.name
    );
    if let (Some(first), Some(last)) = (f.generics.first(), f.generics.last()) {
        s.push('<');
        s.push_str(&norm(slice(src, first.span.lo, last_hi(src, last.span.hi))));
        s.push('>');
    }
    let params: Vec<String> = f
        .params
        .iter()
        .map(|p| {
            let mode = match p.mode {
                ParamMode::Value if p.is_const => "const ",
                ParamMode::Value => "",
                ParamMode::Ref => "ref ",
                ParamMode::ConstRef => "const ref ",
            };
            format!("{mode}{}", norm(slice(src, p.ty.span.lo, p.ty.span.hi)))
        })
        .collect();
    s.push_str(&format!("({})", params.join(", ")));
    // What follows the parameters: `from(...)` and `where`.
    let after = f.params.last().map_or(f.name_span.hi, |p| p.span.hi);
    let tail = slice(src, after, f.body.span.lo);
    if let Some(close) = tail.find(')') {
        let rest = norm(tail[close + 1..].trim_end_matches([';', '{']));
        if !rest.is_empty() {
            s.push(' ');
            s.push_str(&rest);
        }
    }
    s
}

/// The end of a generic parameter with its type or bounds: up to the `,`
/// or `>` that follows it.
fn last_hi(src: &str, hi: u32) -> u32 {
    let rest = &src[(hi as usize).min(src.len())..];
    let n = rest.find(['>', ',']).unwrap_or(0);
    hi + n as u32
}

/// `struct Queue<T, usize N> : Zero where N > 0`.
fn struct_sig(src: &str, s: &StructDecl) -> String {
    let rest = &src[s.name_span.lo as usize..];
    let head = rest.find('{').map_or(rest, |i| &rest[..i]);
    let kind = if s.is_ref { "ref struct" } else { "struct" };
    format!("{kind} {}", norm(head))
}

/// `enum Error { Full }`, with the types of a variant's data.
fn enum_sig(src: &str, e: &EnumDecl) -> String {
    let variants: Vec<String> = e
        .variants
        .iter()
        .map(|v| {
            if v.fields.is_empty() {
                v.name.clone()
            } else {
                let tys: Vec<String> = v
                    .fields
                    .iter()
                    .map(|f| norm(slice(src, f.ty.span.lo, f.ty.span.hi)))
                    .collect();
                format!("{}({})", v.name, tys.join(", "))
            }
        })
        .collect();
    let repr = e
        .repr
        .as_ref()
        .map(|r| format!(" : {}", norm(slice(src, r.span.lo, r.span.hi))))
        .unwrap_or_default();
    format!("enum {}{repr} {{ {} }}", e.name, variants.join(", "))
}

/// What the package and each dependency forbid to themselves, one line for
/// each that does (Chapter 30).
fn forbidden(graph: &Graph) -> Vec<String> {
    let all = graph.packages.iter().filter_map(|p| {
        let forbid = &p.project.as_ref()?.forbid;
        let names: Vec<&str> = forbid.iter().map(|f| f.name()).collect();
        (!names.is_empty()).then(|| format!("{} forbids {}", p.name, names.join(", ")))
    });
    all.collect()
}

/// `grizzly doc --list`: what the packages forbid to themselves, and each
/// module, then its public items, members under their type.
pub fn list(prog: &Program, graph: &Graph, sources: &SourceMap, notes: &Notes) -> String {
    let mut out = String::new();
    for line in forbidden(graph) {
        out.push_str(&line);
        out.push('\n');
    }
    for (m, entries) in modules(prog, sources, notes) {
        if entries.is_empty() {
            continue;
        }
        out.push_str(&m.key);
        out.push('\n');
        for e in entries {
            for line in e.sig.lines() {
                out.push_str(if e.member { "    " } else { "  " });
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

/// `W0001` for each public item of the package without documentation.
pub fn missing(prog: &Program, sources: &SourceMap, notes: &Notes) -> Diags {
    let mut diags = Diags::default();
    for (_, entries) in modules(prog, sources, notes) {
        for e in entries {
            if e.text.trim().is_empty() && !e.path.contains(" : ") {
                diags.push(
                    Diagnostic::new(
                        "W0001",
                        e.span,
                        format!("`{}` is public and has no documentation", e.path),
                    )
                    .label("no `///` comment before it")
                    .help("write what it does in a `///` comment on the lines before it"),
                );
            }
        }
    }
    diags
}

const CSS: &str = "body{font-family:system-ui,sans-serif;max-width:52rem;margin:2rem auto;\
padding:0 1rem;line-height:1.5;color:#222}code,pre{font-family:ui-monospace,monospace}\
pre{background:#f4f4f4;padding:.75rem;overflow-x:auto}h2,h3{margin-bottom:.25rem}\
h2 code,h3 code{font-size:1rem}.member{margin-left:1.5rem}a{color:#7a3e00}\
nav{margin-bottom:1rem}";

fn page(title: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <title>{}</title>\n<style>{CSS}</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        escape(title)
    )
}

/// The pages of `grizzly doc`: `index.html` and one page per module, in
/// `dir`. Returns the files written.
pub fn write_pages(
    prog: &Program,
    graph: &Graph,
    sources: &SourceMap,
    notes: &Notes,
    name: &str,
    dir: &Path,
) -> std::io::Result<Vec<std::path::PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut written = Vec::new();
    let mut index = format!("<h1>{}</h1>\n<ul>\n", escape(name));
    for (m, entries) in modules(prog, sources, notes) {
        let src = &sources.file(m.file).text;
        let about = docs::module_doc(src);
        index.push_str(&format!(
            "<li><a href=\"{}.html\"><code>{}</code></a> {}</li>\n",
            escape(&m.key),
            escape(&m.key),
            inline(docs::summary(&about))
        ));
        let mut body = format!(
            "<nav><a href=\"index.html\">{}</a></nav>\n<h1><code>{}</code></h1>\n{}",
            escape(name),
            escape(&m.key),
            to_html(&about)
        );
        if !entries.is_empty() {
            body.push_str("<ul>\n");
            for e in entries.iter().filter(|e| !e.member) {
                body.push_str(&format!(
                    "<li><a href=\"#{}\"><code>{}</code></a> {}</li>\n",
                    escape(&e.path),
                    escape(&e.path),
                    inline(docs::summary(&e.text))
                ));
            }
            body.push_str("</ul>\n");
        }
        for e in &entries {
            let (tag, class) = if e.member {
                ("h3", " class=\"member\"")
            } else {
                ("h2", "")
            };
            body.push_str(&format!(
                "<section{class}>\n<{tag} id=\"{}\"><code>{}</code></{tag}>\n{}</section>\n",
                escape(&e.path),
                escape(&e.sig),
                to_html(&e.text)
            ));
        }
        let file = dir.join(format!("{}.html", m.key));
        std::fs::write(&file, page(&m.key, &body))?;
        written.push(file);
    }
    index.push_str("</ul>\n");
    for line in forbidden(graph) {
        index.push_str(&format!("<p>{}</p>\n", escape(&line)));
    }
    let file = dir.join("index.html");
    std::fs::write(&file, page(name, &index))?;
    written.insert(0, file);
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_by_type() {
        let src = "pub struct Queue<T, usize N> : Zero where N > 0 {\n    T[N] data;\n\n    \
                   pub bool contains(const ref Self queue, T value) where T: Eq {\n        \
                   return false;\n    }\n}\npub enum Error { Full, Bad(u8 code) }\n";
        let mut d = Diags::default();
        let toks = crate::lexer::lex(crate::span::FileId(0), src, &mut d);
        let m = crate::parser::parse(toks, &mut d);
        assert!(d.is_empty());
        let Item::Struct(s) = &m.items[0] else {
            panic!()
        };
        assert_eq!(
            struct_sig(src, s),
            "struct Queue<T, usize N> : Zero where N > 0"
        );
        assert_eq!(
            fn_sig(src, &s.fns[0]),
            "bool contains(const ref Self, T) where T: Eq"
        );
        let Item::Enum(e) = &m.items[1] else { panic!() };
        assert_eq!(enum_sig(src, e), "enum Error { Full, Bad(u8) }");
    }
}
