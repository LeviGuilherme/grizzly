//! `import c "crc.h" as crc;` (Chapter 30): the headers of a package become
//! modules, once every other module is known, since only what they use of a
//! header is written.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::{Loader, Target, TESTS};
use crate::cheader::{self, Bind, BoundFn, Clang, Import, Line, Says, Unread, Widths};
use crate::diag::Diagnostic;
use crate::lexer::{lex, Tok};
use crate::span::Span;
use crate::toml;

/// An `import c` found while the modules were read.
pub(super) struct Wanted {
    module: usize,
    package: usize,
    alias: String,
    file: String,
    span: Span,
    at: Span,
    names: Vec<String>,
}

impl Loader<'_> {
    pub(super) fn wants_header(&mut self, module: usize, imp: &crate::ast::Import) {
        let Some((file, at)) = &imp.c else { return };
        let package = match self.modules[module].package {
            TESTS => 0,
            p => p,
        };
        self.headers.push(Wanted {
            module,
            package,
            alias: imp.name().to_string(),
            file: file.clone(),
            span: imp.span,
            at: *at,
            names: imp.names.iter().map(|(n, _)| n.clone()).collect(),
        });
    }

    /// Reads the headers asked for. `false` when there was none.
    pub(super) fn read_headers(&mut self) -> bool {
        let all = std::mem::take(&mut self.headers);
        let mut packages: Vec<usize> = all.iter().map(|w| w.package).collect();
        packages.sort_unstable();
        packages.dedup();
        for p in &packages {
            let own: Vec<&Wanted> = all.iter().filter(|w| w.package == *p).collect();
            self.headers_of(*p, &own);
        }
        !packages.is_empty()
    }

    fn headers_of(&mut self, package: usize, wanted: &[&Wanted]) {
        let p = &self.graph.packages[package];
        let c = p.project.as_ref().map(|p| p.c.clone()).unwrap_or_default();
        let include: Vec<PathBuf> = c.include.iter().map(|d| p.root.join(d)).collect();
        // One module for each file, with what every importer uses of it.
        let mut files: Vec<(String, BTreeSet<String>, Vec<&Wanted>)> = Vec::new();
        for w in wanted {
            let how = self.include_of(w, &include);
            let names = self.names_used(w);
            match files.iter_mut().find(|f| f.0 == how) {
                Some(f) => {
                    f.1.extend(names);
                    f.2.push(w);
                }
                None => files.push((how, names, vec![w])),
            }
        }
        let binds: Vec<Bind> = files
            .iter()
            .map(|(how, _, importers)| self.bind_of(how, importers[0]))
            .collect();
        let imports: Vec<Import> = files
            .iter()
            .zip(&binds)
            .map(|((include, names, _), bind)| Import {
                include: include.clone(),
                names: names.clone(),
                bind: bind.clone(),
            })
            .collect();
        let target = crate::target::current();
        // A program of one file has no build folder.
        let kept = self.graph.root().project.as_ref().map(|_| {
            let dir = self.graph.root().root.join("build").join("cache");
            let every = if crate::names::has_cursor() {
                "-all"
            } else {
                ""
            };
            dir.join(format!("headers-{}-{package}{every}", target.name()))
        });
        let clang = Clang::new(target, &include, &c.flags);
        let made = clang.map_err(|e| (0, Unread::Failed(e))).and_then(|clang| {
            let all = crate::names::has_cursor();
            cheader::read_kept(&imports, &clang, Widths::of(target), all, kept.as_deref())
        });
        let made = match made {
            Ok(m) => m,
            Err((i, why)) => {
                let w = files[i].2[0];
                self.diags.push(unread(w, &why));
                return;
            }
        };
        for w in &made.wrong {
            let d = Diagnostic::new("E0306", w.at, w.what.clone());
            self.diags.push(d.label(w.label.clone()));
        }
        let types = self.module_of_c(package, cheader::TYPES, cheader::TYPES, made.types);
        self.modules[types].key = cheader::TYPES.into();
        let all = files.iter().zip(made.headers).zip(binds);
        for (((how, _, importers), made), bind) in all {
            let shown = how.trim_matches(['"', '<', '>']);
            let shown = &self.shown(package, Path::new(shown));
            let stem = Path::new(shown)
                .file_stem()
                .map_or("header".into(), |s| s.to_string_lossy().into_owned());
            let m = self.module_of_c(package, shown, &stem, made);
            self.modules[m].key = importers[0].file.clone();
            // A function with no pointer is signed by its name alone.
            self.modules[m].signed = bind
                .fns
                .iter()
                .flat_map(|f| match f.lines.is_empty() {
                    true => vec![f.at],
                    false => f.lines.iter().map(|l| l.of_at.to(l.at)).collect(),
                })
                .collect();
            let ty = cheader::TYPES.to_string();
            let at = importers[0].span;
            self.modules[m]
                .imports
                .push((ty, Target::Module(types), at));
            for w in importers {
                let own = &mut self.modules[w.module].imports;
                own.push((w.alias.clone(), Target::Module(m), w.span));
            }
        }
    }

    /// `crc.bind.toml`, beside the header or beside the module that imports
    /// it (rule 16 of `specs/040-c-both-ways`).
    fn bind_of(&mut self, how: &str, w: &Wanted) -> Bind {
        let header = how.trim_matches(['"', '<', '>']);
        let name = Path::new(&w.file).with_extension("bind.toml");
        let name = name.file_name().map(PathBuf::from).unwrap_or_default();
        let of = &self.sources.file(self.modules[w.module].file).display;
        let beside = Path::new(of).parent().unwrap_or(Path::new("")).join(&name);
        let of_header = how
            .starts_with('"')
            .then(|| Path::new(header).with_file_name(&name));
        let found = of_header.into_iter().chain([beside]).find(|f| f.is_file());
        let Some(file) = found else {
            return Bind::default();
        };
        let text = match crate::span::read_source(&file) {
            Ok(text) => text,
            Err(e) => {
                let msg = format!("cannot read `{}`: {e}", file.display());
                self.diags.push(Diagnostic::new("E0306", w.at, msg));
                return Bind::default();
            }
        };
        let shown = self.shown(w.package, &file);
        let id = self.sources.add(shown, text.clone());
        let doc = toml::parse(id, &text, self.diags);
        for e in &doc.root {
            let msg = "a description is under the name of its function";
            self.diags.push(Diagnostic::new("E0306", e.key_span, msg));
        }
        let mut fns = Vec::new();
        for t in &doc.tables {
            let mut lines = Vec::new();
            for e in &t.entries {
                let says = match &e.value.kind {
                    toml::Kind::Str(s) => Says::read(s),
                    _ => None,
                };
                let Some(says) = says else {
                    let msg = "this is no description of a pointer";
                    self.diags.push(
                        Diagnostic::new("E0306", e.value.span, msg).label(
                            "one is `slice(len)`, `not_null`, `text` or `owned(f)`, as a text",
                        ),
                    );
                    continue;
                };
                lines.push(Line {
                    of: e.key.clone(),
                    of_at: e.key_span,
                    says,
                    at: e.value.span,
                });
            }
            fns.push(BoundFn {
                name: t.name.join("."),
                at: t.span,
                lines,
            });
        }
        Bind { text, fns }
    }

    /// How the messages name a file: from the folder of its package, as the
    /// others.
    fn shown(&self, package: usize, file: &Path) -> String {
        let root = &self.graph.packages[package].root;
        let full = std::path::absolute(root.join("x")).unwrap_or_default();
        let inside = full.parent().and_then(|r| file.strip_prefix(r).ok());
        inside
            .map_or(file.to_path_buf(), |f| root.join(f))
            .display()
            .to_string()
    }

    fn module_of_c(
        &mut self,
        package: usize,
        display: &str,
        stem: &str,
        (text, side): (String, cheader::Side),
    ) -> usize {
        let word = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
        let prefix: String = format!("c_{stem}").chars().map(word).collect();
        self.reading_c = Some(std::rc::Rc::new(side));
        let path = format!("c {display}");
        self.add(package, path, String::new(), prefix, display.into(), text)
    }

    /// What goes after `#include`: the file beside the module, then in the
    /// folders of the package, or the name, for the C compiler to look for.
    fn include_of(&self, w: &Wanted, include: &[PathBuf]) -> String {
        let of = self.sources.file(self.modules[w.module].file);
        let beside = Path::new(&of.display).parent().unwrap_or(Path::new(""));
        let dirs = std::iter::once(beside).chain(include.iter().map(PathBuf::as_path));
        for dir in dirs {
            let file = dir.join(&w.file);
            if file.is_file() {
                let file = std::path::absolute(&file).unwrap_or(file);
                return format!("\"{}\"", file.display());
            }
        }
        format!("<{}>", w.file)
    }

    /// The names after `name.` in the module, and the ones of its import.
    fn names_used(&self, w: &Wanted) -> BTreeSet<String> {
        let file = self.modules[w.module].file;
        let text = &self.sources.file(file).text;
        let toks = lex(file, text, &mut Default::default());
        let mut out: BTreeSet<String> = w.names.iter().cloned().collect();
        for t in toks.windows(3) {
            if let (Tok::Ident(a), Tok::Dot, Tok::Ident(n)) = (&t[0].tok, &t[1].tok, &t[2].tok) {
                if *a == w.alias {
                    out.insert(n.clone());
                }
            }
        }
        out
    }
}

fn unread(w: &Wanted, why: &Unread) -> Diagnostic {
    match why {
        Unread::Absent => Diagnostic::new("E0301", w.at, format!("header `{}` not found", w.file))
            .label(
                "looked for it beside this file, in the folders of `c_include` and where the compiler of C looks",
            ),
        Unread::Wrong(said) => Diagnostic::new(
            "E0805",
            w.at,
            format!("Clang cannot read `{}`: {}", w.file, in_short(said)),
        )
        .label(said.clone()),
        Unread::Failed(said) => Diagnostic::new("E0805", w.at, said.clone()),
    }
}

/// What Clang said, without the place, for who sees only the message.
fn in_short(said: &str) -> &str {
    said.split_once("error: ").map_or(said, |(_, what)| what)
}
