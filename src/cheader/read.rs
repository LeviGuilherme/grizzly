//! What a header declares, from the tree that Clang writes of it as JSON
//! (R1 of `specs/040-c-both-ways`).

use std::collections::{BTreeMap, HashMap};

use super::types::{read, CTy, Names, Widths};
use crate::json::Json;

/// A function of C.
#[derive(Debug, Clone)]
pub struct Func {
    pub ret: CTy,
    /// The name each parameter has, empty for one without a name.
    pub params: Vec<(String, CTy)>,
    pub more: bool,
    /// Its name in the object file.
    pub symbol: String,
    /// It is only in the header (`static`, `inline`).
    pub inside: bool,
    /// Its type as Clang writes it.
    pub written: String,
    pub line: usize,
}

/// A `struct` or a `union`.
#[derive(Debug, Clone, Default)]
pub struct Record {
    /// How C names it in an expression.
    pub spelled: String,
    pub union: bool,
    /// `None` for one whose fields the header does not have.
    pub fields: Option<Vec<Field>>,
    /// The first `typedef` that names it.
    pub typedef: Option<String>,
    /// Where it is declared: the same in every header that brings it.
    pub place: String,
}

#[derive(Debug, Clone)]
pub struct Field {
    /// Empty for a `struct` or `union` with no name inside another.
    pub name: String,
    pub ty: CTy,
    pub bits: bool,
}

/// A variable of C.
#[derive(Debug, Clone)]
pub struct Var {
    pub ty: CTy,
    pub is_const: bool,
    pub symbol: String,
    /// It is `static`: each file that includes the header has its own.
    pub inside: bool,
}

/// What a header declares, with what the ones it includes do.
#[derive(Debug, Default)]
pub struct Header {
    pub fns: BTreeMap<String, Func>,
    pub records: BTreeMap<String, Record>,
    pub typedefs: HashMap<String, CTy>,
    /// The constants of each `enum`, with no value: a second reading asks it.
    pub constants: Vec<String>,
    pub enums: Vec<String>,
    pub vars: BTreeMap<String, Var>,
}

impl Header {
    /// All that it declares and a program may name.
    pub fn names(&self) -> Vec<String> {
        let tag = |k: &String| Some(k.split_once(' ')?.1.to_string());
        let tags = self.records.keys().filter_map(tag);
        let own = self.fns.keys().chain(self.typedefs.keys());
        let own = own.chain(self.vars.keys());
        let own = own.chain(&self.constants).chain(&self.enums).cloned();
        own.chain(tags.filter(|t| !t.starts_with('@'))).collect()
    }
}

/// The declarations of the tree of a header.
pub fn header(tree: &Json, widths: Widths) -> Header {
    let mut h = Reader {
        out: Header::default(),
        widths,
        file: String::new(),
        line: 0,
        found: Default::default(),
        full: HashMap::new(),
        nameless: HashMap::new(),
        last: None,
    };
    for d in tree.get("inner").and_then(Json::as_array).unwrap_or(&[]) {
        if text(d, "kind") != "RecordDecl" {
            h.place(d);
        }
        match text(d, "kind") {
            "FunctionDecl" => h.function(d),
            "RecordDecl" => {
                h.record(d);
                continue;
            }
            "TypedefDecl" => h.typedef(d),
            "EnumDecl" => h.enumeration(d),
            "VarDecl" => h.variable(d),
            _ => {}
        }
        h.pass(d);
    }
    h.out
}

struct Reader {
    out: Header,
    widths: Widths,
    /// Where the declaration being read is. Clang says a file or a line only
    /// when it is another one.
    file: String,
    line: usize,
    found: (String, usize),
    /// The one name of each file that has a record.
    full: HashMap<String, String>,
    /// The keys of the ones with no name, by the number Clang gives.
    nameless: HashMap<String, String>,
    last: Option<String>,
}

fn text<'a>(d: &'a Json, key: &str) -> &'a str {
    d.get(key).and_then(Json::as_str).unwrap_or("")
}

fn is(d: &Json, key: &str) -> bool {
    d.get(key).and_then(Json::as_bool).unwrap_or(false)
}

fn inner(d: &Json) -> &[Json] {
    d.get("inner").and_then(Json::as_array).unwrap_or(&[])
}

fn written(d: &Json) -> &str {
    d.get("type").map_or("", |t| text(t, "qualType"))
}

/// The type after the names that `typeof` and others give.
fn plain(d: &Json) -> &str {
    let t = d.get("type");
    let full = t.map_or("", |t| text(t, "desugaredQualType"));
    match written(d) {
        w if w.contains("typeof") && !full.is_empty() => full,
        w => w,
    }
}

impl Reader {
    /// Where a declaration is. Clang leaves out what is the same as in the
    /// last place it wrote, of any part of the tree, so all are read.
    fn place(&mut self, d: &Json) {
        self.at(d.get("loc"));
        self.found = (self.file.clone(), self.line);
        for end in ["begin", "end"] {
            self.at(d.get("range").and_then(|r| r.get(end)));
        }
    }

    fn at(&mut self, loc: Option<&Json>) {
        let Some(loc) = loc else { return };
        // In a macro, both places are written.
        for part in [loc.get("spellingLoc"), loc.get("expansionLoc"), Some(loc)] {
            let Some(part) = part else { continue };
            if let Some(f) = part.get("file").and_then(Json::as_str) {
                self.file = f.into();
            }
            if let Some(n) = part.get("line").and_then(Json::as_usize) {
                self.line = n;
            }
        }
    }

    /// The parts of a tree that nothing else reads.
    fn pass(&mut self, d: &Json) {
        for x in inner(d) {
            self.place(x);
            self.pass(x);
        }
    }

    fn ty(&self, written: &str) -> CTy {
        read(
            written,
            &Names {
                widths: self.widths,
                typedefs: &self.out.typedefs,
                last: self.last.as_deref(),
            },
        )
    }

    fn function(&mut self, d: &Json) {
        let name = text(d, "name");
        if is(d, "isImplicit") || name.is_empty() {
            return;
        }
        let all = written(d);
        let line = self.found.1;
        let CTy::Fn(ty) = self.ty(all) else { return };
        let params: Vec<(String, CTy)> = inner(d)
            .iter()
            .filter(|p| text(p, "kind") == "ParmVarDecl")
            .map(|p| (text(p, "name").to_string(), self.ty(plain(p))))
            .collect();
        let has_body = inner(d).iter().any(|x| text(x, "kind") == "CompoundStmt");
        let inside = text(d, "storageClass") == "static" || is(d, "inline") || has_body;
        let unlike = params.len() != ty.params.len();
        let f = Func {
            ret: ty.ret,
            params: match unlike {
                true => ty.params.into_iter().map(|t| (String::new(), t)).collect(),
                false => params,
            },
            more: ty.more,
            symbol: match text(d, "mangledName") {
                "" => name.to_string(),
                s => s.to_string(),
            },
            inside,
            written: all.to_string(),
            line,
        };
        // A second declaration may be the one with the names.
        let names = |f: &Func| f.params.iter().filter(|p| !p.0.is_empty()).count();
        match self.out.fns.get_mut(name) {
            Some(old) => {
                old.inside |= f.inside;
                if names(&f) > names(old) {
                    old.params = f.params;
                }
            }
            None => {
                self.out.fns.insert(name.to_string(), f);
            }
        }
    }

    /// Reads a `struct`. Its key.
    fn record(&mut self, d: &Json) -> String {
        self.place(d);
        let (file, line) = &self.found;
        let full = self.full.entry(file.clone());
        // Clang names a file by the way that reached it: `a/../b.h`, or with
        // `/` and `\\` in one name on Windows.
        let full = full.or_insert_with(|| {
            let full = crate::span::full_path(std::path::Path::new(file));
            full.display().to_string()
        });
        let place = format!("{full}:{line}");
        let word = text(d, "tagUsed");
        let name = text(d, "name");
        let key = match name {
            "" => format!("{word} @{}", self.nameless.len()),
            _ => format!("{word} {name}"),
        };
        if name.is_empty() {
            self.nameless.insert(text(d, "id").into(), key.clone());
        }
        let r = self.out.records.entry(key.clone()).or_default();
        r.union = word == "union";
        if !name.is_empty() {
            r.spelled = key.clone();
        }
        if !is(d, "completeDefinition") {
            return key;
        }
        r.place = place;
        let mut fields: Vec<Field> = Vec::new();
        for x in inner(d) {
            if text(x, "kind") != "RecordDecl" {
                self.place(x);
                self.pass(x);
            }
            match text(x, "kind") {
                "RecordDecl" => {
                    let k = self.record(x);
                    self.last = Some(k);
                }
                "EnumDecl" => self.enumeration(x),
                "FieldDecl" => {
                    let ty = self.ty(plain(x));
                    let name = text(x, "name").to_string();
                    self.spell(&ty, &key, &name);
                    fields.push(Field {
                        name,
                        ty,
                        bits: is(x, "isBitfield"),
                    });
                }
                _ => {}
            }
        }
        let r = self.out.records.entry(key.clone()).or_default();
        r.fields = Some(fields);
        key
    }

    /// The name in C of a `struct` with none, by the field that has it.
    fn spell(&mut self, ty: &CTy, outer: &str, field: &str) {
        let (key, more) = match ty {
            CTy::Record(k) => (k.clone(), ""),
            CTy::Array(t, _) => match &**t {
                CTy::Record(k) => (k.clone(), "[0]"),
                _ => return,
            },
            _ => return,
        };
        // The outer one may get its name after it.
        let of = format!("__typeof__((({outer} *)0)->{field}{more})");
        if !field.is_empty() {
            self.name(&key, of);
        }
    }

    /// Gives a name to a `struct` that has none, also in the names of the ones
    /// inside it.
    fn name(&mut self, key: &str, name: String) {
        match self.out.records.get_mut(key) {
            Some(r) if r.spelled.is_empty() => r.spelled = name.clone(),
            _ => return,
        }
        let (of, now) = (format!("({key} *)"), format!("({name} *)"));
        for r in self.out.records.values_mut() {
            r.spelled = r.spelled.replace(&of, &now);
        }
    }

    /// The key of the `struct` with no name that is the whole type of a
    /// declaration. A Clang before 22 puts one more level around it.
    fn nameless_in(&self, d: &Json) -> Option<&String> {
        inner(d).iter().find_map(|x| {
            let own = x.get("decl").and_then(|d| self.nameless.get(text(d, "id")));
            own.or_else(|| match text(x, "kind") {
                "ElaboratedType" => self.nameless_in(x),
                _ => None,
            })
        })
    }

    fn typedef(&mut self, d: &Json) {
        let name = text(d, "name").to_string();
        // `typedef struct { ... } name;`: the text has the name, and not
        // which one it is.
        let known = self.nameless_in(d).cloned();
        let mut ty = match (known, written(d).contains('*')) {
            (Some(key), false) => {
                self.name(&key, name.clone());
                CTy::Record(key)
            }
            _ => self.ty(plain(d)),
        };
        match &mut ty {
            CTy::Record(key) => {
                let r = self.out.records.entry(key.clone()).or_default();
                if r.spelled.is_empty() {
                    r.spelled = key.clone();
                }
                r.typedef.get_or_insert_with(|| name.clone());
            }
            CTy::Ptr(t, _) => {
                if let CTy::Fn(f) = &mut **t {
                    f.name = Some(name.clone());
                }
            }
            CTy::Fn(f) => f.name = Some(name.clone()),
            _ => {}
        }
        self.out.typedefs.insert(name, ty);
    }

    fn enumeration(&mut self, d: &Json) {
        let name = text(d, "name");
        if !name.is_empty() {
            self.out.enums.push(name.into());
        }
        for x in inner(d) {
            if text(x, "kind") == "EnumConstantDecl" {
                self.out.constants.push(text(x, "name").into());
            }
        }
    }

    fn variable(&mut self, d: &Json) {
        let is_const = {
            let w = written(d);
            w.starts_with("const ") || w.ends_with("*const") || w.ends_with(" const")
        };
        let var = Var {
            ty: self.ty(plain(d)),
            is_const,
            symbol: text(d, "mangledName").into(),
            inside: text(d, "storageClass") == "static",
        };
        self.out.vars.insert(text(d, "name").into(), var);
    }
}
