//! Finds and loads the modules of a program: the entry file and every file it
//! imports, directly or not. Each file is read and parsed on its own (phase 1).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

mod headers;

use crate::ast;
use crate::cheader;
use crate::deps::Graph;
use crate::diag::{Diagnostic, Diags};
use crate::lexer::{lex, Tok};
use crate::parser::{parse, parse_header};
use crate::span::{FileId, SourceMap, Span};

/// What an `import` refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Module(usize),
    StdIo,
    StdFs,
    /// `import options;`: the options of the package (Chapter 32).
    Options,
}

pub struct LoadedModule {
    /// The dotted path, such as `geom.vec`, or the entry file's name.
    pub key: String,
    /// The prefix of the C names of its items, such as `geom_vec`.
    pub c_prefix: String,
    pub file: FileId,
    /// The package it belongs to, in the build's [`Graph`]; [`STD`] for the
    /// standard library.
    pub package: usize,
    pub ast: ast::Module,
    /// The name each import is reachable by (its last segment), and its target.
    pub imports: Vec<(String, Target, Span)>,
    /// Of a module made of a header of C, what its text does not say.
    pub c: Option<std::rc::Rc<cheader::Side>>,
    /// Each line of the file that describes the header, which signs what the
    /// header does not say.
    pub signed: Vec<Span>,
}

pub struct Program {
    pub modules: Vec<LoadedModule>,
    /// The module that holds `main`.
    pub entry: usize,
    /// The options of each package, with the values of this build.
    pub options: Vec<Vec<crate::project::PackageOption>>,
    /// The file of the text the types of the pools come from, in a program
    /// that has one.
    pub pool_file: Option<FileId>,
    /// The `lib.grz` of the package that describes the target.
    pub chip: Option<usize>,
}

/// The modules of the standard library written in Grizzly, embedded in the
/// compiler (R9 of `specs/015-generics-and-collections`): `std.<name>`.
pub const STD_MODULES: &[(&str, &str)] = &[
    ("build", include_str!("std/build.grz")),
    ("c", include_str!("std/c.grz")),
    ("c_bind", include_str!("std/c_bind.grz")),
    ("c_copy", include_str!("std/c_copy.grz")),
    ("closure", include_str!("std/closure.grz")),
    ("hardware", include_str!("std/hardware.grz")),
    ("iter", include_str!("std/iter.grz")),
    ("rune", include_str!("std/rune.grz")),
    ("list", include_str!("std/list.grz")),
    ("text", include_str!("std/text.grz")),
    ("parts", include_str!("std/parts.grz")),
    ("letters", include_str!("std/letters.grz")),
    ("map", include_str!("std/map.grz")),
    ("mem", include_str!("std/mem.grz")),
    ("pointer", include_str!("std/pointer.grz")),
    ("process", include_str!("std/process.grz")),
    ("quant", include_str!("std/quant.grz")),
    ("slice", include_str!("std/slice.grz")),
    ("sync", include_str!("std/sync.grz")),
    ("target", include_str!("std/target.grz")),
    ("task", include_str!("std/task.grz")),
    ("time", include_str!("std/time.grz")),
    ("trap", include_str!("std/trap.grz")),
    ("types", include_str!("std/types.grz")),
    ("vector", include_str!("std/vector.grz")),
];

/// The modules of the chips that come with the compiler, each for the target
/// of its name (Chapter 30).
pub const CHIPS: &[(&str, &str)] = &[
    ("atmega328p", include_str!("std/atmega328p.grz")),
    ("esp32s3", include_str!("std/esp32s3.grz")),
];

/// Whether a name is the one of the module of a chip.
pub fn is_chip(name: &str) -> bool {
    CHIPS.iter().any(|(m, _)| *m == name)
}

/// What a function of `LETTERS_FNS` is called on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum On {
    /// A `str` or a `Text`.
    Text,
    /// A `rune`.
    Letter,
    /// A `u8`, for the functions that know only ASCII.
    Byte,
}

/// The functions the language gives a text, a letter and a byte, each with
/// the module of the library that has it and its signature (Chapters 16 and
/// 22). Their modules come in by themselves, for the programs that call them.
pub const LETTERS_FNS: &[(On, &str, &str, &str)] = &[
    (On::Text, "fit", "text", "str fit(usize max)"),
    (On::Text, "find", "text", "usize? find(str what)"),
    (On::Text, "find_last", "text", "usize? find_last(str what)"),
    (On::Text, "contains", "text", "bool contains(str what)"),
    (
        On::Text,
        "starts_with",
        "text",
        "bool starts_with(str what)",
    ),
    (On::Text, "ends_with", "text", "bool ends_with(str what)"),
    (
        On::Text,
        "strip_prefix",
        "text",
        "str? strip_prefix(str what)",
    ),
    (
        On::Text,
        "strip_suffix",
        "text",
        "str? strip_suffix(str what)",
    ),
    (On::Text, "trim", "text", "str trim()"),
    (On::Text, "trim_start", "text", "str trim_start()"),
    (On::Text, "trim_end", "text", "str trim_end()"),
    (
        On::Text,
        "eq_nocase_ascii",
        "text",
        "bool eq_nocase_ascii(str other)",
    ),
    (On::Text, "runes", "rune", "Iterator<rune> runes()"),
    (On::Text, "words", "parts", "Iterator<str> words()"),
    (On::Text, "split", "parts", "Iterator<str> split(str sep)"),
    (On::Text, "lines", "parts", "Iterator<str> lines()"),
    (On::Letter, "is_letter", "letters", "bool is_letter()"),
    (On::Letter, "is_upper", "letters", "bool is_upper()"),
    (On::Letter, "is_lower", "letters", "bool is_lower()"),
    (On::Letter, "is_digit", "letters", "bool is_digit()"),
    (On::Letter, "is_space", "rune", "bool is_space()"),
    (
        On::Byte,
        "is_letter_ascii",
        "rune",
        "bool is_letter_ascii()",
    ),
    (On::Byte, "is_upper_ascii", "rune", "bool is_upper_ascii()"),
    (On::Byte, "is_lower_ascii", "rune", "bool is_lower_ascii()"),
    (On::Byte, "is_digit_ascii", "rune", "bool is_digit_ascii()"),
    (On::Byte, "is_space_ascii", "rune", "bool is_space_ascii()"),
];

/// The functions of `LETTERS_FNS` for a value: a letter also has the ones of
/// a byte.
pub fn letters_fns(
    on: On,
) -> impl Iterator<Item = &'static (On, &'static str, &'static str, &'static str)> {
    LETTERS_FNS
        .iter()
        .filter(move |f| f.0 == on || (on, f.0) == (On::Letter, On::Byte))
}

/// The module and the signature of one of them.
pub fn letters_fn(on: On, name: &str) -> Option<(&'static str, &'static str)> {
    letters_fns(on).find(|f| f.1 == name).map(|f| (f.2, f.3))
}

/// The name a second declaration of a struct takes inside the compiler: its
/// own name, `#` and its number of parameters, as `List#1` for `List<T>`
/// beside `List<T, N>`. Only the standard library declares a name twice
/// (R10), and the written arguments pick the form.
pub fn form_name(name: &str, arity: usize) -> String {
    format!("{name}#{arity}")
}

/// The name a program writes for a struct: `List` for `List#1`.
pub fn plain_name(name: &str) -> &str {
    name.split('#').next().unwrap_or(name)
}

/// The name inside the compiler of a function written in a struct or an
/// interface that is a template of its own: `count#Iterator`.
pub fn owned_name(name: &str, owner: &str) -> String {
    format!("{name}#{owner}")
}

/// What `kind` is asked of, as `T` in `T.kind`: `>` for `Pair<u8, u8>.kind`,
/// and the type itself in a file that goes through `T.fields`.
fn asks_kind(toks: &[crate::lexer::Token]) -> Vec<String> {
    let mut out = Vec::new();
    let mut after = |word: &str| {
        for w in toks.windows(3) {
            match (&w[0].tok, &w[1].tok, &w[2].tok) {
                (Tok::Ident(t), Tok::Dot, Tok::Ident(n)) if n == word => out.push(t.clone()),
                (Tok::Gt, Tok::Dot, Tok::Ident(n)) if n == word => out.push(">".into()),
                _ => {}
            }
        }
    };
    let asked = |w: &[crate::lexer::Token]| matches!((&w[0].tok, &w[1].tok), (Tok::Dot, Tok::Ident(n)) if n == "kind");
    if toks.windows(2).any(asked) {
        after("kind");
        after("fields");
    }
    out
}

/// Whether a name before a dot may be the one of a type.
fn names_type(ast: &ast::Module, name: &str) -> bool {
    let generic = |g: &[ast::GenericParam]| g.iter().any(|g| g.name == name);
    let of_fns = |f: &[ast::FnDecl]| f.iter().any(|f| generic(&f.generics));
    matches!(name, ">" | "Self")
        || crate::types::Ty::from_primitive(name).is_some()
        || ast.items.iter().any(|i| match i {
            ast::Item::Struct(s) => s.name == name || generic(&s.generics) || of_fns(&s.fns),
            ast::Item::Enum(e) => e.name == name || of_fns(&e.fns),
            ast::Item::Fn(f) => generic(&f.generics),
            ast::Item::Range(r) => r.name == name,
            ast::Item::Interface(i) => generic(&i.generics) || of_fns(&i.fns),
            ast::Item::Extend(x) => of_fns(&x.fns),
            _ => false,
        })
}

/// Makes a template of each function with a body in an interface, whose
/// first parameter is `Self`, and of each method with parameters of its own,
/// which start with those of the struct (ADR-0040).
fn owned_templates(ast: &mut ast::Module) {
    let named = |g: &ast::GenericParam| ast::TypeExpr {
        kind: ast::TypeKind::Named(None, g.name.clone()),
        span: g.span,
    };
    // Takes the methods with parameters of their own out of the others.
    let with_own = |fns: &mut Vec<ast::FnDecl>| -> Vec<ast::FnDecl> {
        let every = std::mem::take(fns);
        let (own, others) = every.into_iter().partition(|f| !f.generics.is_empty());
        *fns = others;
        own
    };
    let mut made = Vec::new();
    for item in &mut ast.items {
        match item {
            ast::Item::Interface(i) => {
                let given = i.fns.iter().zip(&i.required).filter(|(_, r)| !**r);
                for (f, _) in given {
                    let mut f = f.clone();
                    let me = ast::GenericParam {
                        name: "Self".into(),
                        span: i.name_span,
                        value_ty: None,
                        bounds: vec![ast::BoundTy {
                            name: i.name.clone(),
                            span: i.name_span,
                            args: i.generics.iter().map(named).collect(),
                            func: None,
                        }],
                    };
                    let own = std::mem::take(&mut f.generics);
                    f.generics.push(me);
                    f.generics.extend(i.generics.iter().cloned());
                    f.generics.extend(own);
                    f.name = owned_name(&f.name, &i.name);
                    f.is_pub = true;
                    f.owner = Some(ast::Owner::Given(i.name.clone()));
                    made.push(f);
                }
            }
            ast::Item::Struct(s) => {
                for mut f in with_own(&mut s.fns) {
                    let own = std::mem::take(&mut f.generics);
                    f.generics.extend(s.generics.iter().cloned());
                    f.generics.extend(own);
                    f.bounds.extend(s.bounds.iter().cloned());
                    f.name = owned_name(&f.name, &s.name);
                    f.owner = Some(ast::Owner::Method(s.name.clone(), s.generics.len()));
                    made.push(f);
                }
            }
            ast::Item::Enum(e) => {
                for mut f in with_own(&mut e.fns) {
                    f.name = owned_name(&f.name, &e.name);
                    f.owner = Some(ast::Owner::Method(e.name.clone(), 0));
                    made.push(f);
                }
            }
            _ => {}
        }
    }
    ast.items.extend(made.into_iter().map(ast::Item::Fn));
}

/// Gives a struct declared a second time, with another number of
/// parameters, its `form_name`.
fn second_forms(ast: &mut ast::Module) {
    let mut seen = std::collections::HashSet::new();
    for item in &mut ast.items {
        if let ast::Item::Struct(s) = item {
            if !seen.insert(s.name.clone()) {
                s.name = form_name(&s.name, s.generics.len());
            }
        }
    }
}

thread_local! {
    /// Files that are part of the program although nothing imports them: the
    /// ones of the package that the person has open in the editor.
    static ALSO: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Gives the files, by their full path, that the next programs have even
/// when nothing imports them (BUG-036).
pub fn set_also(files: Vec<PathBuf>) {
    ALSO.with(|a| *a.borrow_mut() = files);
}

/// Set for `grizzly test`: the examples of the documentation are tests.
pub static DOC_TESTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The text of a module with a test for each example of its documentation
/// after it, and the lines its messages name (see [`SourceMap::add_mapped`]).
fn with_doc_tests(text: String) -> (String, Option<crate::span::Added>) {
    let mut scratch = Diags::default();
    let toks = lex(crate::span::FileId(0), &text, &mut scratch);
    let ast = parse(toks, &mut scratch);
    if !scratch.is_empty() {
        return (text, None);
    }
    let (tests, map) = crate::docs::tests(&crate::docs::items(&text, &ast), &ast, &text);
    if tests.is_empty() {
        return (text, None);
    }
    let mut out = text;
    if !out.ends_with('\n') {
        out.push('\n');
    }
    let from = out.matches('\n').count();
    out.push_str(&tests);
    (out, Some((from, map)))
}

/// The package of the modules of the standard library.
pub const STD: usize = usize::MAX;

/// The package of the files of `tests/`, the integration tests of the
/// package being built: each imports it by its name, as a dependent would
/// (Chapter 20, `specs/022-integration-tests-and-fuzzing` R1).
pub const TESTS: usize = usize::MAX - 1;

/// Set for `grizzly test`: the files of the package's `tests/` folder are
/// modules of the test program.
pub static INTEGRATION_TESTS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Whether a package's tests are the ones `grizzly test` runs: the package
/// being built and its `tests/` folder.
pub fn is_own(package: usize) -> bool {
    package == 0 || package == TESTS
}

/// Whether a module key names a module of the standard library, or the one of
/// a chip.
pub fn is_std(key: &str) -> bool {
    match key.strip_prefix("std.") {
        Some(n) => STD_MODULES.iter().any(|(m, _)| *m == n),
        None => is_chip(key),
    }
}

pub use crate::project::module_name;

/// Loads the program whose entry point is `entry` (a `.grz` file) without a
/// package around it: imports are relative to the entry file's folder.
pub fn load(entry: &Path, sources: &mut SourceMap, diags: &mut Diags) -> Result<Program, String> {
    let root = entry.parent().map(Path::to_path_buf).unwrap_or_default();
    load_package(entry, &Graph::plain(&root), sources, diags)
}

/// Loads the program whose entry point is `entry`, a file of the first
/// package of `graph`. A path is looked up in the package of the module that
/// imports it, then in that package's dependencies, then in `std` (Chapter
/// 14); circular imports are allowed.
pub fn load_package(
    entry: &Path,
    graph: &Graph,
    sources: &mut SourceMap,
    diags: &mut Diags,
) -> Result<Program, String> {
    let text = crate::span::read_source(entry)
        .map_err(|e| format!("cannot read `{}`: {e}", entry.display()))?;
    let stem = entry
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("main")
        .to_string();
    // A library's `lib.grz` is the module of the package's name, as its
    // dependents import it.
    let name = if stem == "lib" && !graph.root().name.is_empty() {
        graph.root().module()
    } else {
        module_name(&stem)
    };
    let mut loader = Loader {
        graph,
        sources,
        diags,
        modules: Vec::new(),
        by_key: HashMap::new(),
        prefixes: Default::default(),
        parse_on: Default::default(),
        text_used: false,
        iter_used: false,
        kind_used: false,
        letters_used: Default::default(),
        pool: None,
        headers: Vec::new(),
        reading_c: None,
    };
    let display = entry.display().to_string();
    loader.options_have_names();
    let first = loader.add(0, name.clone(), name.clone(), name, display, text);
    if INTEGRATION_TESTS.load(std::sync::atomic::Ordering::Relaxed) {
        loader.add_integration_tests();
    }
    let chip = loader.of_the_target();
    let mut next = 0;
    loop {
        while next < loader.modules.len() {
            loader.resolve_imports(next);
            next += 1;
        }
        if loader.add_also() {
            continue;
        }
        // The modules the language brings in by itself.
        let missing = |l: &Loader, m: &str| !l.by_key.contains_key(&(STD, m.into()));
        let name = if loader.iter_used && missing(&loader, "iter") {
            "iter"
        } else if loader.wants_text() && missing(&loader, "text") {
            "text"
        } else if loader.kind_used && missing(&loader, "types") {
            "types"
        } else {
            let letters = loader.letters_used.iter();
            match letters.copied().find(|m| missing(&loader, m)) {
                Some(m) => m,
                None if loader.read_headers() => continue,
                None => break,
            }
        };
        let (_, text) = STD_MODULES
            .iter()
            .find(|(m, _)| *m == name)
            .expect("the module is embedded");
        loader.add(
            STD,
            name.into(),
            format!("std.{name}"),
            format!("grz_{name}"),
            format!("std/{name}.grz"),
            text.to_string(),
        );
    }
    distinct_c_names(&mut loader.modules);
    Ok(Program {
        modules: loader.modules,
        entry: first,
        options: graph.packages.iter().map(|p| p.options.clone()).collect(),
        pool_file: loader.pool.map(|(f, _)| f),
        chip,
    })
}

/// The C name of an item is its module's prefix, `_` and its name, so the
/// function `extra_who` of `tools` and the function `who` of `tools.extra`
/// would both be `tools_extra_who`. When two items meet, the module with the
/// longer prefix takes another, until every name is its own.
fn distinct_c_names(modules: &mut [LoadedModule]) {
    for _ in 0..modules.len() {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut clash = None;
        'all: for (i, m) in modules.iter().enumerate() {
            for item in &m.ast.items {
                let name = match item {
                    ast::Item::Fn(f) => &f.name,
                    ast::Item::Struct(s) => &s.name,
                    ast::Item::Enum(e) => &e.name,
                    ast::Item::Const(c) => &c.name,
                    ast::Item::Range(r) => &r.name,
                    ast::Item::Interface(f) => &f.name,
                    ast::Item::Extend(_) | ast::Item::Pool(_) | ast::Item::Assert(_) => continue,
                };
                let c = format!("{}_{name}", m.c_prefix);
                match seen.get(&c) {
                    Some(&j) if j != i => {
                        let longer = if modules[j].c_prefix.len() > m.c_prefix.len() {
                            j
                        } else {
                            i
                        };
                        clash = Some(longer);
                        break 'all;
                    }
                    _ => {
                        seen.insert(c, i);
                    }
                }
            }
        }
        let Some(m) = clash else { return };
        modules[m].c_prefix.push_str("_m");
    }
}

struct Loader<'a> {
    graph: &'a Graph,
    sources: &'a mut SourceMap,
    diags: &'a mut Diags,
    modules: Vec<LoadedModule>,
    /// A module by its package and its path inside the package (`""` for a
    /// library's `lib.grz`).
    by_key: HashMap<(usize, String), usize>,
    /// The prefixes of C names already given.
    prefixes: std::collections::HashSet<String>,
    /// The names `parse` or `parse_base` is called on, as `u32` in
    /// `u32.parse(...)`.
    parse_on: std::collections::HashSet<String>,
    /// Whether a module calls a function of `str` that `std.text` provides.
    text_used: bool,
    /// Whether a module names `Iterator` or asks for one with `iter()`, both
    /// of `std.iter`, imported or not.
    iter_used: bool,
    /// Whether a module asks the kind of a type, an enum of `std.types`.
    kind_used: bool,
    /// The modules behind the functions of `LETTERS_FNS` that are called.
    letters_used: std::collections::BTreeSet<&'static str>,
    /// The file and the text of the types of a pool, once a module has one.
    pool: Option<(FileId, Vec<crate::lexer::Token>)>,
    /// The headers of C that the modules ask for.
    headers: Vec<headers::Wanted>,
    /// What comes with the module being added, when it is made of one.
    reading_c: Option<std::rc::Rc<cheader::Side>>,
}

impl Loader<'_> {
    fn add(
        &mut self,
        package: usize,
        path: String,
        key: String,
        c_prefix: String,
        display: String,
        text: String,
    ) -> usize {
        // Two packages may have modules with the same C name: the second
        // takes the number of its package.
        let c_prefix = if self.prefixes.contains(&c_prefix) && package == TESTS {
            format!("{c_prefix}_t")
        } else if self.prefixes.contains(&c_prefix) {
            format!("{c_prefix}_p{package}")
        } else {
            c_prefix
        };
        self.prefixes.insert(c_prefix.clone());
        // `grizzly test` runs the examples of the package's documentation
        // as tests of their modules (Chapter 33).
        let c = self.reading_c.take();
        let (text, map) = if package == 0
            && c.is_none()
            && !key.starts_with("std.")
            && DOC_TESTS.load(std::sync::atomic::Ordering::Relaxed)
        {
            with_doc_tests(text)
        } else {
            (text, None)
        };
        // The names of `std.c` are of the types that C has in the target.
        let text = match key.as_str() {
            "std.c" => cheader::Widths::of(crate::target::current()).names(text),
            _ => text,
        };
        let file = match map {
            Some((from, map)) => self.sources.add_mapped(display, text, from, map),
            None => self.sources.add(display, text),
        };
        let src = self.sources.file(file).text.clone();
        let toks = lex(file, &src, self.diags);
        // `u32.parse(...)` needs `std.text`, imported or not (Chapter 16).
        for w in toks.windows(4) {
            if let (Tok::Ident(t), Tok::Dot, Tok::Ident(n), Tok::LParen) =
                (&w[0].tok, &w[1].tok, &w[2].tok, &w[3].tok)
            {
                if n == "parse" || n == "parse_base" {
                    self.parse_on.insert(t.clone());
                }
                self.text_used |= t == "str" && (n == "from_utf8" || n == "utf8_prefix");
            }
        }
        // So do `s.fit(n)` and the others, on an expression of any kind.
        for w in toks.windows(3) {
            if let (Tok::Dot, Tok::Ident(n), Tok::LParen) = (&w[0].tok, &w[1].tok, &w[2].tok) {
                let found = LETTERS_FNS.iter().find(|f| f.1 == n);
                self.letters_used.extend(found.map(|f| f.2));
            }
        }
        self.iter_used |= toks.windows(3).any(|w| {
            matches!(&w[0].tok, Tok::Ident(n) if n == "Iterator")
                || matches!((&w[0].tok, &w[1].tok, &w[2].tok),
                    (Tok::Dot, Tok::Ident(n), Tok::LParen) if n == "iter")
        });
        let kinds = asks_kind(&toks);
        let mut ast = match c.is_some() || key == "std.c" {
            true => parse_header(toks, self.diags),
            false => parse(toks, self.diags),
        };
        self.kind_used |= kinds.iter().any(|n| names_type(&ast, n));
        if key.starts_with("std.") {
            second_forms(&mut ast);
        }
        self.pool_types(&mut ast);
        owned_templates(&mut ast);
        self.modules.push(LoadedModule {
            key,
            c_prefix,
            file,
            package,
            ast,
            imports: Vec::new(),
            c,
            signed: Vec::new(),
        });
        let id = self.modules.len() - 1;
        self.by_key.insert((package, path), id);
        id
    }

    /// Adds the types of each pool of a module after its declaration, or
    /// after the struct it is in.
    fn pool_types(&mut self, ast: &mut ast::Module) {
        let mut asks = None;
        let mut found = false;
        for item in &mut ast.items {
            let (pools, inner) = match item {
                ast::Item::Pool(p) => (std::slice::from_ref(p), false),
                ast::Item::Struct(s) => {
                    if let (Some(p), false) = (s.pools.first(), s.generics.is_empty()) {
                        self.diags.push(
                            Diagnostic::new(
                                "E0201",
                                p.span,
                                "a struct with parameters has no pool of its own",
                            )
                            .label(format!("`{}` has parameters", s.name))
                            .help("declare the pool in a struct without them"),
                        );
                        let gone = std::mem::take(&mut s.pools);
                        let names: Vec<_> = gone.iter().map(|p| &p.name).collect();
                        s.fields.retain(|f| !names.contains(&&f.name));
                    }
                    (s.pools.as_slice(), true)
                }
                _ => continue,
            };
            for p in pools {
                found = true;
                if inner || matches!(p.size, ast::PoolSize::Grows(_)) {
                    asks = asks.or(Some(p.span));
                }
            }
        }
        if !found {
            return;
        }
        if let Some(span) = asks {
            ast.imports.push(crate::pools::import(span));
        }
        self.iter_used = true;
        if self.pool.is_none() {
            let text = crate::pools::TEXT.to_string();
            let file = self.sources.add(crate::pools::FILE.into(), text);
            self.pool = Some((file, crate::pools::text(file)));
        }
        let Some((_, text)) = &self.pool else { return };
        for item in std::mem::take(&mut ast.items) {
            let types = match &item {
                ast::Item::Pool(p) => crate::pools::types(p, None, text, self.diags),
                ast::Item::Struct(s) => {
                    let pools = s.pools.iter();
                    pools
                        .flat_map(|p| crate::pools::types(p, Some(s), text, self.diags))
                        .collect()
                }
                _ => Vec::new(),
            };
            ast.items.push(item);
            ast.items.extend(types);
        }
    }

    /// Adds every `.grz` file of the package's `tests/` folder, in the order
    /// of their names, as a module of [`TESTS`] named after its file. A file
    /// named as a module of the package, or as the package, is refused with
    /// `E0102`: the names of their tests would be the same.
    fn add_integration_tests(&mut self) {
        let root = self.graph.root();
        if root.project.is_none() || root.name.is_empty() {
            return;
        }
        let Ok(dir) = std::fs::read_dir(root.root.join("tests")) else {
            return;
        };
        let mut files: Vec<PathBuf> = dir
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "grz"))
            .collect();
        files.sort();
        let package = root.module();
        let src = root.src.clone();
        for file in files {
            let Some(stem) = file.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let name = module_name(stem);
            let text = match crate::span::read_source(&file) {
                Ok(t) => t,
                Err(e) => {
                    return self.diags.push(Diagnostic::new(
                        "E0301",
                        Span::default(),
                        format!("cannot read `{}`: {e}", file.display()),
                    ));
                }
            };
            let display = file.display().to_string();
            let clash =
                name == package || self.find_file(&src, std::slice::from_ref(&name)).is_some();
            if clash {
                let id = self.sources.add(display, text);
                let end = self.sources.file(id).text.find('\n').unwrap_or(0);
                self.diags.push(
                    Diagnostic::new(
                        "E0102",
                        Span::new(id, 0, end),
                        format!(
                            "the test file `{stem}.grz` has the name of a module of `{package}`"
                        ),
                    )
                    .label("its tests would be named as that module's")
                    .help("give the file of `tests` another name"),
                );
                continue;
            }
            self.add(TESTS, name.clone(), name.clone(), name, display, text);
        }
    }

    /// Adds one file of [`set_also`] that the program does not have yet, as
    /// the module an import of it would add. Says whether it added one.
    fn add_also(&mut self) -> bool {
        let root = self.graph.root();
        for file in ALSO.with(|a| a.borrow().clone()) {
            let Ok(rel) = file.strip_prefix(&root.src) else {
                continue;
            };
            let mut path: Vec<String> = rel
                .with_extension("")
                .iter()
                .map(|c| module_name(&c.to_string_lossy()))
                .collect();
            if path == ["lib"] && !root.name.is_empty() {
                path = vec![root.module()];
            }
            let key = path.join(".");
            let main = path == ["main"];
            if path.is_empty() || main || self.by_key.contains_key(&(0, key.clone())) {
                continue;
            }
            let Ok(text) = crate::span::read_source(&file) else {
                continue;
            };
            let display = file.display().to_string();
            self.add(0, key.clone(), key, path.join("_"), display, text);
            return true;
        }
        false
    }

    /// Whether a module calls `parse` on a number type, primitive or with a
    /// range, or a function of `str`, which `std.text` provides (Chapters 6
    /// and 16).
    fn wants_text(&self) -> bool {
        self.text_used
            || self.parse_on.iter().any(|t| {
                matches!(crate::types::Ty::from_primitive(t), Some(ty) if !ty.is_slice())
                    || self.modules.iter().any(|m| {
                        m.ast
                            .items
                            .iter()
                            .any(|i| matches!(i, crate::ast::Item::Range(r) if r.name == *t))
                    })
            })
    }

    /// A word of the language as the name of an option, which no program could
    /// write.
    fn options_have_names(&mut self) {
        for o in self.graph.packages.iter().flat_map(|p| &p.options) {
            if crate::lexer::is_keyword(&o.name) {
                let msg = format!(
                    "`{}` cannot be the name of an option: it is a word of the language",
                    o.name
                );
                self.diags.push(Diagnostic::new("E0306", o.span, msg));
            }
        }
    }

    /// `import options;`: a name kept for the options of the package.
    fn options_module(&mut self, imp: &ast::Import, package: usize) {
        if !imp.names.is_empty() {
            self.diags.push(
                Diagnostic::new("E0904", imp.span, "an option is read as `options.name`")
                    .help("write `import options;`"),
            );
        }
        let src = self.graph.packages.get(package).map(|p| p.src.clone());
        if let Some(file) = src.and_then(|src| self.find_file(&src, &imp.path)) {
            self.diags.push(
                Diagnostic::new(
                    "E0102",
                    imp.span,
                    format!(
                        "`{}` has the name of the options of the package",
                        file.display()
                    ),
                )
                .label("the options, and not that file")
                .help("give the file another name"),
            );
        }
    }

    /// The module of the chip that a package describes, which every program
    /// for it has.
    fn of_the_target(&mut self) -> Option<usize> {
        let (k, _) = self.graph.describes()?;
        let p = &self.graph.packages[k];
        let name = p.module();
        let path = if k == 0 { name.clone() } else { String::new() };
        if let Some(&m) = self.by_key.get(&(k, path.clone())) {
            return Some(m);
        }
        let file = p.src.join("lib.grz");
        let text = crate::span::read_source(&file).ok()?;
        let display = file.display().to_string();
        Some(self.add(k, path, name.clone(), name, display, text))
    }

    /// `import esp32s3;`: a name kept for the module of the chip.
    fn chip_has_the_name(&mut self, imp: &ast::Import, package: usize) {
        let src = self.graph.packages.get(package).map(|p| p.src.clone());
        if let Some(file) = src.and_then(|src| self.find_file(&src, &imp.path)) {
            self.diags.push(
                Diagnostic::new(
                    "E0102",
                    imp.span,
                    format!("`{}` has the name of the module of a chip", file.display()),
                )
                .label("the module that comes with `grizzly`, and not that file")
                .help("give the file another name"),
            );
        }
    }

    fn resolve_imports(&mut self, id: usize) {
        let imports = self.modules[id].ast.imports.clone();
        let mut resolved = Vec::new();
        for imp in imports {
            let alias = imp.name().to_string();
            if resolved
                .iter()
                .any(|(a, _, _): &(String, Target, Span)| *a == alias)
            {
                self.diags.push(Diagnostic::new(
                    "E0102",
                    imp.span,
                    format!("the name `{alias}` is imported twice"),
                ));
                continue;
            }
            if imp.path == ["std", "io"] {
                resolved.push((alias, Target::StdIo, imp.span));
                continue;
            }
            if imp.path == ["std", "fs"] {
                resolved.push((alias, Target::StdFs, imp.span));
                continue;
            }
            if imp.c.is_some() {
                self.wants_header(id, &imp);
                continue;
            }
            let package = self.modules[id].package;
            if imp.path == ["options"] && package != STD {
                self.options_module(&imp, package);
                resolved.push((alias, Target::Options, imp.span));
                continue;
            }
            let key = imp.path.join(".");
            let library = match imp.path.as_slice() {
                [first, name] if first == "std" => Some((name, STD_MODULES)),
                [name] => Some((name, CHIPS)),
                _ => None,
            };
            if let Some((name, all)) = library {
                if let Some((_, text)) = all.iter().find(|(m, _)| m == name) {
                    if package != STD && is_chip(name) {
                        self.chip_has_the_name(&imp, package);
                    }
                    if let Some(&m) = self.by_key.get(&(STD, name.clone())) {
                        resolved.push((alias, Target::Module(m), imp.span));
                        continue;
                    }
                    let display = format!("std/{name}.grz");
                    let m = self.add(
                        STD,
                        name.clone(),
                        key,
                        format!("grz_{name}"),
                        display,
                        text.to_string(),
                    );
                    resolved.push((alias, Target::Module(m), imp.span));
                    continue;
                }
            }
            // A dependency of `package` named by the import's first part.
            let dependency = |package: usize| {
                let deps = &self.graph.packages.get(package)?.deps;
                let (_, dep) = deps.iter().find(|(n, _)| *n == imp.path[0])?;
                let src = &self.graph.packages[*dep].src;
                let rest = &imp.path[1..];
                let file = if rest.is_empty() {
                    Some(src.join("lib.grz")).filter(|f| f.is_file())
                } else {
                    self.find_file(src, rest)
                }?;
                Some((*dep, rest.join("."), file))
            };
            // The package's own module, then a dependency's (Chapter 14).
            // A file of `tests/` has no modules of its own: it imports the
            // package by its name, and the package's dependencies.
            let found = if package == TESTS {
                let root = self.graph.root();
                let rest = &imp.path[1..];
                if imp.path[0] != root.module() {
                    dependency(0)
                } else {
                    let file = if rest.is_empty() {
                        Some(root.src.join("lib.grz")).filter(|f| f.is_file())
                    } else {
                        self.find_file(&root.src, rest)
                    };
                    // A library's `lib.grz` is the entry, kept under the
                    // package's name.
                    let path = if rest.is_empty() {
                        root.module()
                    } else {
                        rest.join(".")
                    };
                    file.map(|f| (0, path, f))
                }
            } else {
                let own = (package != STD)
                    .then(|| self.find_file(&self.graph.packages[package].src, &imp.path))
                    .flatten()
                    .map(|f| (package, imp.path.join("."), f));
                own.or_else(|| dependency(package))
            };
            if let Some((pkg, path, _)) = &found {
                if let Some(&m) = self.by_key.get(&(*pkg, path.clone())) {
                    resolved.push((alias, Target::Module(m), imp.span));
                    continue;
                }
            }
            match found {
                Some((pkg, path, file)) => match crate::span::read_source(&file) {
                    Ok(text) => {
                        let display = file.display().to_string();
                        let key = if pkg == 0 {
                            path.clone()
                        } else {
                            let name = self.graph.packages[pkg].module();
                            if path.is_empty() {
                                name
                            } else {
                                format!("{name}.{path}")
                            }
                        };
                        let prefix = key.replace('.', "_");
                        let m = self.add(pkg, path, key, prefix, display, text);
                        resolved.push((alias, Target::Module(m), imp.span));
                    }
                    Err(e) => self.diags.push(Diagnostic::new(
                        "E0301",
                        imp.span,
                        format!("cannot read module `{}`: {e}", imp.path.join(".")),
                    )),
                },
                None => self.diags.push(
                    Diagnostic::new(
                        "E0301",
                        imp.span,
                        format!("module `{}` not found", imp.path.join(".")),
                    )
                    .label(if self.graph.root().project.is_some() {
                        format!(
                            "looked for `{}.grz` in `src`, and for a dependency `{}`",
                            imp.path.join("/"),
                            imp.path[0]
                        )
                    } else {
                        format!(
                            "looked for `{}.grz` next to the entry file",
                            imp.path.join("/")
                        )
                    }),
                ),
            }
        }
        self.modules[id].imports.extend(resolved);
    }

    /// `a.b` is `a/b.grz`; a module name with underscores may be a file name
    /// with hyphens (`unit_square` is `unit-square.grz`).
    fn find_file(&self, root: &Path, path: &[String]) -> Option<PathBuf> {
        let mut dir = root.to_path_buf();
        for seg in &path[..path.len() - 1] {
            dir.push(seg);
        }
        let last = &path[path.len() - 1];
        for name in [last.replace('_', "-"), last.clone()] {
            let candidate = dir.join(format!("{name}.grz"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }
}
