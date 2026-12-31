//! The types of C, from the text Clang gives of each one (`const char *`,
//! `int (*)(void *, size_t)`). Who reads it has only to know how a type is
//! written: Clang already said what each name is.

use std::collections::HashMap;

/// A type of C.
#[derive(Debug, Clone, PartialEq)]
pub enum CTy {
    Void,
    Bool,
    /// A number: how C writes it, and its type in Grizzly.
    Num(&'static str, &'static str),
    /// What it reaches, and whether that is `const`.
    Ptr(Box<CTy>, bool),
    /// `None` for one with no length, the last field of a struct.
    Array(Box<CTy>, Option<u64>),
    /// A `struct` or a `union`, by the key in the header.
    Record(String),
    Fn(Box<CFnTy>),
    /// One that has no form in Grizzly, and why.
    No(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct CFnTy {
    pub ret: CTy,
    pub params: Vec<CTy>,
    pub more: bool,
    /// The `typedef` that names it.
    pub name: Option<String>,
}

/// How many bits the numbers of C have in the target.
#[derive(Debug, Clone, Copy)]
pub struct Widths {
    pub int: u8,
    pub long: u8,
    pub address: u8,
}

impl Widths {
    /// The text of `std.c`, written for a computer with a `long` of 64 bits.
    pub fn names(&self, text: String) -> String {
        text.replace("int = i32", &format!("int = {}", self.int_name()))
            .replace("uint = u32", &format!("uint = {}", self.uint_name()))
            .replace("long = i64", &format!("long = {}", self.long_name()))
            .replace("ulong = u64", &format!("ulong = {}", self.ulong_name()))
    }

    pub fn int_name(self) -> &'static str {
        match self.int {
            16 => "i16",
            _ => "i32",
        }
    }

    pub fn uint_name(self) -> &'static str {
        match self.int {
            16 => "u16",
            _ => "u32",
        }
    }

    pub fn long_name(self) -> &'static str {
        match self.long {
            32 => "i32",
            _ => "i64",
        }
    }

    /// The number of `ptrdiff_t`: as large as an address, with a sign.
    pub fn distance_name(self) -> &'static str {
        match self.address {
            16 => "i16",
            32 => "i32",
            _ => "i64",
        }
    }

    pub fn ulong_name(self) -> &'static str {
        match self.long {
            32 => "u32",
            _ => "u64",
        }
    }
}

/// The names of C that have a type of their own in Grizzly: what they are
/// in each system is not what the program says.
pub fn of_name(name: &str, w: Widths) -> Option<CTy> {
    Some(match name {
        "size_t" | "__size_t" | "uintptr_t" => CTy::Num("__SIZE_TYPE__", "usize"),
        "ssize_t" | "__signed_size_t" | "ptrdiff_t" | "__ptrdiff_t" | "intptr_t" => {
            CTy::Num("__PTRDIFF_TYPE__", w.distance_name())
        }
        "va_list" | "__builtin_va_list" | "__gnuc_va_list" => {
            CTy::No("the arguments of a function with `...`".into())
        }
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    Num(u64),
    Is(char),
    More,
}

fn lex(text: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_alphanumeric() || c == '_' {
            let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_');
            let (word, after) = rest.split_at(end.unwrap_or(rest.len()));
            out.push(match word.parse() {
                Ok(n) => Tok::Num(n),
                Err(_) => Tok::Word(word.into()),
            });
            rest = after;
        } else if let Some(after) = rest.strip_prefix("...") {
            out.push(Tok::More);
            rest = after;
        } else {
            if !c.is_whitespace() {
                out.push(Tok::Is(c));
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// What reads a type needs of the header.
pub struct Names<'a> {
    pub widths: Widths,
    pub typedefs: &'a HashMap<String, CTy>,
    /// The `struct` or `union` without a name that was just declared.
    pub last: Option<&'a str>,
}

struct Reader<'a> {
    toks: Vec<Tok>,
    at: usize,
    names: &'a Names<'a>,
    /// An attribute makes it the type of a vector.
    vector: bool,
}

/// The steps of a declarator, the ones nearest to the name first.
enum Step {
    Ptr(bool),
    Array(Option<u64>),
    Fn(Vec<CTy>, bool),
}

/// The type a text of Clang names.
pub fn read(text: &str, names: &Names) -> CTy {
    // `struct (unnamed at a.h:2:3)`, `union s::(anonymous at a.h:4:5)`.
    let nameless = ["(unnamed", "(anonymous"];
    let mut text = text.to_string();
    if let Some(at) = nameless.iter().find_map(|n| text.find(n)) {
        let end = text[at..].find(')').map_or(text.len(), |e| at + e + 1);
        let word = text[..at].trim_end().rfind(' ').map_or(0, |i| i + 1);
        let start = match text[..at].ends_with("::") {
            true => word,
            false => at,
        };
        text.replace_range(start..end, "0");
    }
    let mut r = Reader {
        toks: lex(&text),
        at: 0,
        names,
        vector: false,
    };
    let got = r.whole();
    if r.vector {
        return no("a vector of the processor");
    }
    match r.at == r.toks.len() {
        true => got,
        false => no("a type that only this compiler of C has"),
    }
}

fn no(why: &str) -> CTy {
    CTy::No(why.into())
}

impl CTy {
    /// Why the type has no form in Grizzly, looking at all of it but what a
    /// pointer to a struct reaches.
    pub fn refused(&self) -> Option<&str> {
        match self {
            CTy::No(why) => Some(why),
            CTy::Ptr(t, _) | CTy::Array(t, _) => t.refused(),
            CTy::Fn(f) => f.params.iter().chain([&f.ret]).find_map(CTy::refused),
            _ => None,
        }
    }
}

impl Reader<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }

    fn eat(&mut self, c: char) -> bool {
        let is = self.peek() == Some(&Tok::Is(c));
        self.at += usize::from(is);
        is
    }

    fn whole(&mut self) -> CTy {
        let (base, is_const) = self.base();
        let mut steps = Vec::new();
        self.declarator(&mut steps);
        apply(base, is_const, steps)
    }

    /// The words before the declarator, and whether one is `const`.
    fn base(&mut self) -> (CTy, bool) {
        let mut is_const = false;
        let mut words: Vec<String> = Vec::new();
        let mut found = None;
        while let Some(Tok::Word(w)) = self.peek().cloned() {
            self.at += 1;
            match w.as_str() {
                "const" => is_const = true,
                "__attribute__" => self.attribute(),
                w if is_quiet(w) => {}
                "struct" | "union" | "enum" => found = Some(self.tagged(&w)),
                _ => words.push(w),
            }
        }
        (found.unwrap_or_else(|| self.named(&words)), is_const)
    }

    fn tagged(&mut self, word: &str) -> CTy {
        let name = self.peek().cloned();
        self.at += 1;
        match (word, name) {
            // Its constants are of `int`, and so is it.
            ("enum", _) => CTy::Num("int", self.names.widths.int_name()),
            // What a `va_list` is in some systems.
            (_, Some(Tok::Word(n))) if n == "__va_list_tag" || n == "__va_list" => {
                no("the arguments of a function with `...`")
            }
            (_, Some(Tok::Word(n))) => CTy::Record(format!("{word} {n}")),
            (_, Some(Tok::Num(0))) => match self.names.last {
                Some(key) => CTy::Record(key.into()),
                None => no("a `struct` without a name"),
            },
            _ => no("a type that cannot be read"),
        }
    }

    fn named(&self, words: &[String]) -> CTy {
        let w = self.names.widths;
        let all: Vec<&str> = words.iter().map(String::as_str).collect();
        let num = CTy::Num;
        match all[..] {
            ["void"] => CTy::Void,
            ["_Bool" | "bool"] => CTy::Bool,
            ["char"] => num("char", "u8"),
            ["signed", "char"] => num("signed char", "i8"),
            ["unsigned", "char"] => num("unsigned char", "u8"),
            ["short"] => num("short", "i16"),
            ["unsigned", "short"] => num("unsigned short", "u16"),
            ["int"] => num("int", w.int_name()),
            ["unsigned", "int"] => num("unsigned int", w.uint_name()),
            ["long"] => num("long", w.long_name()),
            ["unsigned", "long"] => num("unsigned long", w.ulong_name()),
            ["long", "long"] => num("long long", "i64"),
            ["unsigned", "long", "long"] => num("unsigned long long", "u64"),
            ["float"] => num("float", "f32"),
            ["double"] => num("double", "f64"),
            ["long", "double"] => no("a `long double`"),
            ["__int128"] | ["unsigned", "__int128"] => no("a number of 128 bits"),
            [name] => match of_name(name, w) {
                Some(t) => t,
                None => match self.names.typedefs.get(name) {
                    Some(t) => t.clone(),
                    None => no(&format!("`{name}`, a type of the compiler of C")),
                },
            },
            _ if all.contains(&"_Complex") => no("a complex number"),
            _ => no("a type that cannot be read"),
        }
    }

    /// `((...))` after `__attribute__`.
    fn attribute(&mut self) {
        let mut depth = 0;
        while let Some(t) = self.toks.get(self.at) {
            match t {
                Tok::Is('(') => depth += 1,
                Tok::Is(')') => depth -= 1,
                Tok::Word(w) => self.vector |= w.contains("vector"),
                _ => {}
            }
            self.at += 1;
            if depth == 0 {
                break;
            }
        }
    }

    /// `*const (*[4])(int)`, without a name.
    fn declarator(&mut self, out: &mut Vec<Step>) {
        let mut pointers = Vec::new();
        while self.eat('*') {
            let mut is_const = false;
            while let Some(Tok::Word(w)) = self.peek().cloned() {
                self.at += 1;
                match w.as_str() {
                    "const" => is_const = true,
                    "__attribute__" => self.attribute(),
                    _ => {}
                }
            }
            pointers.push(Step::Ptr(is_const));
        }
        // `(` opens a group before a `*`, `[` or another group, and the
        // parameters of a function otherwise.
        let group = self.peek() == Some(&Tok::Is('('))
            && matches!(
                self.toks.get(self.at + 1),
                Some(Tok::Is('*' | '[' | '(' | '^'))
            );
        if group {
            self.at += 1;
            self.declarator(out);
            if !self.eat(')') {
                self.at = usize::MAX / 2;
                return;
            }
        }
        loop {
            if self.eat('[') {
                let n = match self.peek() {
                    Some(Tok::Num(n)) => Some(*n),
                    _ => None,
                };
                self.at += usize::from(n.is_some());
                if !self.eat(']') {
                    self.at = usize::MAX / 2;
                    return;
                }
                out.push(Step::Array(n));
            } else if self.eat('(') {
                let (params, more) = self.params();
                out.push(Step::Fn(params, more));
            } else if self.peek() == Some(&Tok::Word("__attribute__".into())) {
                self.at += 1;
                self.attribute();
            } else {
                break;
            }
        }
        out.extend(pointers.into_iter().rev());
    }

    fn params(&mut self) -> (Vec<CTy>, bool) {
        let mut out = Vec::new();
        let mut more = false;
        while !self.eat(')') {
            if self.peek() == Some(&Tok::More) {
                self.at += 1;
                more = true;
            } else if self.peek().is_none() {
                self.at = usize::MAX / 2;
                break;
            } else {
                out.push(self.whole());
            }
            self.eat(',');
        }
        if out == [CTy::Void] {
            out.clear();
        }
        (out, more)
    }
}

/// A word that changes nothing for who calls.
fn is_quiet(w: &str) -> bool {
    matches!(
        w,
        "volatile"
            | "restrict"
            | "__restrict"
            | "_Nonnull"
            | "_Nullable"
            | "_Null_unspecified"
            | "__unaligned"
            | "register"
    )
}

/// The type whose declarator has these steps. The last one is the nearest to
/// the base.
fn apply(base: CTy, is_const: bool, steps: Vec<Step>) -> CTy {
    let mut ty = base;
    // Whether what a pointer reaches is `const`.
    let mut reads = is_const;
    for s in steps.into_iter().rev() {
        ty = match s {
            Step::Ptr(own) => {
                let t = CTy::Ptr(Box::new(ty), reads);
                reads = own;
                t
            }
            Step::Array(n) => CTy::Array(Box::new(ty), n),
            Step::Fn(params, more) => {
                reads = false;
                CTy::Fn(Box::new(CFnTy {
                    ret: ty,
                    params,
                    more,
                    name: None,
                }))
            }
        };
    }
    ty
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> String {
        let mut typedefs = HashMap::new();
        typedefs.insert("byte".to_string(), CTy::Num("unsigned char", "u8"));
        let names = Names {
            widths: Widths {
                int: 32,
                long: 64,
                address: 64,
            },
            typedefs: &typedefs,
            last: Some("struct 7"),
        };
        show(&read(text, &names))
    }

    fn show(t: &CTy) -> String {
        match t {
            CTy::Void => "void".into(),
            CTy::Bool => "bool".into(),
            CTy::Num(_, g) => g.to_string(),
            CTy::Ptr(t, c) => format!("ptr({}{})", if *c { "const " } else { "" }, show(t)),
            CTy::Array(t, n) => format!("[{n:?} {}]", show(t)),
            CTy::Record(k) => k.clone(),
            CTy::Fn(f) => {
                let params: Vec<String> = f.params.iter().map(show).collect();
                let more = if f.more { " ..." } else { "" };
                format!("fn({}{more}) {}", params.join(", "), show(&f.ret))
            }
            CTy::No(_) => "no".into(),
        }
    }

    #[test]
    fn numbers_and_pointers() {
        assert_eq!(of("const unsigned char *"), "ptr(const u8)");
        assert_eq!(of("const char *const *"), "ptr(const ptr(const u8))");
        assert_eq!(of("char *const *"), "ptr(const ptr(u8))");
        assert_eq!(of("byte *restrict"), "ptr(u8)");
        assert_eq!(of("size_t"), "usize");
        assert_eq!(of("volatile unsigned long"), "u64");
        assert_eq!(of("enum color"), "i32");
        assert_eq!(of("struct node *"), "ptr(struct node)");
    }

    #[test]
    fn arrays_and_functions() {
        assert_eq!(of("char[4][3]"), "[Some(4) [Some(3) u8]]");
        assert_eq!(of("int[]"), "[None i32]");
        assert_eq!(
            of("int (*)(void *, const char *restrict, size_t)"),
            "ptr(fn(ptr(void), ptr(const u8), usize) i32)"
        );
        assert_eq!(of("void (void)"), "fn() void");
        assert_eq!(of("int (const char *, ...)"), "fn(ptr(const u8) ...) i32");
        assert_eq!(
            of("void (*(void *, void (*)(int)))(int)"),
            "fn(ptr(void), ptr(fn(i32) void)) ptr(fn(i32) void)"
        );
        assert_eq!(of("int *(*[4])(void)"), "[Some(4) ptr(fn() ptr(i32))]");
        assert_eq!(of("void (int) __attribute__((noreturn))"), "fn(i32) void");
    }

    #[test]
    fn what_has_no_form() {
        assert_eq!(of("long double"), "no");
        assert_eq!(of("_Complex double"), "no");
        assert_eq!(
            of("__attribute__((__vector_size__(4 * sizeof(float)))) float"),
            "no"
        );
        assert_eq!(of("unknown_t"), "no");
        assert_eq!(of("void (^)(int)"), "no");
        assert_eq!(of("_Atomic(int)"), "fn(i32) no");
    }

    #[test]
    fn structs_without_a_name() {
        assert_eq!(of("struct (unnamed at u.h:2:25)"), "struct 7");
        assert_eq!(of("union a_t::(anonymous at u.h:2:47)"), "struct 7");
        assert_eq!(of("struct (unnamed at u.h:2:25)[2]"), "[Some(2) struct 7]");
    }
}
