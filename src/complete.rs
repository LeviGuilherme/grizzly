//! What the editor offers at the cursor (`grizzly lsp`, ADR-0034): the
//! checks say what is there ([`Place`]), and this module lists what the
//! language and the program let the person write in that place.

use crate::ast::{Owner, ParamMode};
use crate::cursor::{Cursor, Place};
use crate::ifaces::{core_id, Core, IfaceFn};
use crate::lexer::{Tok, Token};
use crate::modules::{plain_name, On, Target};
use crate::names::CURSOR;
use crate::sigs::{abstract_args, Env, FnInfo, ItemRef, ParamInfo, Sigs, WRITER};
use crate::tast::BitOp;
use crate::types::{IntTy, Ty, ALL_INTS};

/// The kinds of the protocol (`CompletionItemKind`) this module uses.
pub mod kind {
    pub const METHOD: u32 = 2;
    pub const FUNCTION: u32 = 3;
    pub const FIELD: u32 = 5;
    pub const VARIABLE: u32 = 6;
    pub const INTERFACE: u32 = 8;
    pub const MODULE: u32 = 9;
    pub const ENUM: u32 = 13;
    pub const KEYWORD: u32 = 14;
    pub const SNIPPET: u32 = 15;
    pub const VARIANT: u32 = 20;
    pub const CONSTANT: u32 = 21;
    pub const STRUCT: u32 = 22;
    pub const TYPE_PARAM: u32 = 25;
}

/// One name the editor offers.
#[derive(Debug, Clone)]
pub struct Item {
    pub label: String,
    pub kind: u32,
    pub detail: String,
    pub snippet: Option<Snippet>,
}

/// What the editor writes in place of a label.
#[derive(Debug, Clone)]
pub struct Snippet {
    /// A snippet of the protocol: `$1`, `${1:name}` and `$0` are the places
    /// Tab stops at.
    pub text: String,
    /// The word the person types to find it.
    pub word: &'static str,
}

fn item(label: impl Into<String>, kind: u32, detail: impl Into<String>) -> Item {
    Item {
        label: label.into(),
        kind,
        detail: detail.into(),
        snippet: None,
    }
}

/// The words of the language that start or continue a statement or an item.
#[rustfmt::skip]
const KEYWORDS: &[&str] = &[
    "auto", "break", "by", "case", "const", "continue", "default", "defer", "dyn", "else", "enum", "fn",
    "extend", "false", "for", "if", "import", "in", "interface", "is", "none", "pub", "ref",
    "return", "rev", "select", "struct", "switch", "true", "try", "type", "unsafe", "void", "where",
    "while",
];

/// The functions of the language that need no import.
const BUILTINS: &[(&str, &str)] = &[
    ("assert", "void assert(bool condition)"),
    ("checked", "T? checked(T calculation)"),
    ("panic", "void panic(str message)"),
    ("sat", "T sat(T calculation)"),
    ("take", "T take(T place)"),
    ("wrap", "T wrap(T calculation)"),
];

/// The keywords, the primitive types, the functions of the language and its
/// interfaces: what every place for a name has.
pub fn language() -> Vec<Item> {
    let mut list: Vec<Item> = KEYWORDS
        .iter()
        .map(|k| item(*k, kind::KEYWORD, ""))
        .collect();
    list.extend(ALL_INTS.iter().map(|t| item(t.name(), kind::KEYWORD, "")));
    list.extend(["f32", "f64", "bool", "rune", "str"].map(|t| item(t, kind::KEYWORD, "")));
    list.extend(BUILTINS.iter().map(|(n, d)| item(*n, kind::FUNCTION, *d)));
    list.extend(
        crate::ifaces::CORE
            .iter()
            .map(|(_, n)| item(*n, kind::INTERFACE, format!("interface {n}"))),
    );
    list.push(item("Iterator", kind::INTERFACE, "interface Iterator<T>"));
    list
}

/// What the name of a `for` over fields, or over variants, has.
pub fn of_part(variant: bool) -> Vec<Item> {
    let all: &[(&str, &str)] = match variant {
        true => &[("name", "str"), ("value", "the value")],
        false => &[
            ("name", "str"),
            ("label", "str"),
            ("skip", "bool"),
            ("kind", "types.Kind"),
        ],
    };
    let all = all.iter().map(|(n, d)| item(*n, kind::FIELD, *d));
    all.collect()
}

/// What `T.fields` and `T.variants` have.
pub fn of_list() -> Vec<Item> {
    vec![item("len", kind::FUNCTION, "usize len()")]
}

/// What a value has inside such a `for`.
pub fn with_parts() -> Vec<Item> {
    let all = [("get", "get(field)"), ("set", "set(field, value)")];
    let all = all.iter().map(|(n, d)| item(*n, kind::FUNCTION, *d));
    all.collect()
}

/// The attributes a program writes before a function or a field (Appendix D).
pub fn attributes() -> Vec<Item> {
    let all = [
        ("test", "@test"),
        ("trap", "@trap(kind)"),
        ("pure", "@pure"),
        ("changes", "@changes(Pool)"),
        ("at", "@at(offset)"),
        ("as", "@as(u32)"),
        ("bits", "@bits(start, width)"),
        ("packed", "@packed"),
        ("align", "@align(n)"),
        ("named", "@named(\"text\")"),
        ("skip", "@skip"),
        ("export", "@export(\"name\")"),
        ("no_traps", "@no_traps"),
    ];
    all.iter()
        .map(|(n, d)| item(*n, kind::KEYWORD, *d))
        .collect()
}

/// What goes at the word at `i` when it is in an attribute: `@te`,
/// `@trap(ove`.
pub fn attribute(toks: &[Token], i: usize) -> Option<Vec<Item>> {
    let before = |n: usize| i.checked_sub(n).map(|p| &toks[p].tok);
    if before(1) == Some(&Tok::At) {
        return Some(attributes());
    }
    let name = matches!(before(2), Some(Tok::Ident(n)) if n == "trap");
    if before(1) == Some(&Tok::LParen) && name && before(3) == Some(&Tok::At) {
        let kinds = crate::sigs::TRAP_KINDS.iter();
        return Some(kinds.map(|k| item(*k, kind::CONSTANT, "a trap")).collect());
    }
    None
}

/// The parameters the word at `i` sees when no check reaches it, as in the
/// signature of a function being written: the ones of the declaration that
/// has it, and of the ones around.
pub fn declared_params(toks: &[Token], i: usize) -> Vec<Item> {
    let ends = |p: &usize| {
        matches!(
            toks[*p].tok,
            Tok::Semi | Tok::LBrace | Tok::RBrace | Tok::Eof
        )
    };
    let mut list = Vec::new();
    let mut at = i;
    loop {
        let start = (0..at).rev().find(ends).map_or(0, |p| p + 1);
        let end = (at..toks.len()).find(ends).unwrap_or(toks.len());
        header_params(&toks[start..end], &mut list);
        // The brace the word is inside of, after the header of what has it.
        let mut depth = 0;
        let open = (0..at).rev().find(|p| match toks[*p].tok {
            Tok::RBrace => {
                depth += 1;
                false
            }
            Tok::LBrace if depth == 0 => true,
            Tok::LBrace => {
                depth -= 1;
                false
            }
            _ => false,
        });
        match open.and_then(|p| p.checked_sub(1)) {
            Some(before) => at = before,
            None => return list,
        }
    }
}

/// `T` and `N` of `struct Box<T, usize N>`, and `a` of `f<T>(T a)`.
fn header_params(toks: &[Token], out: &mut Vec<Item>) {
    let name = |i: usize| match toks.get(i).map(|t| &t.tok) {
        Some(Tok::Ident(n)) if n != CURSOR => Some(n.clone()),
        _ => None,
    };
    let is = |i: usize, t: &Tok| toks.get(i).is_some_and(|x| x.tok == *t);
    // The name declared: after `struct`, or a type, and before `<` or `(`.
    let Some(at) = (1..toks.len()).find(|&i| {
        let opens = is(i + 1, &Tok::Lt) || is(i + 1, &Tok::LParen);
        let typed = matches!(
            toks[i - 1].tok,
            Tok::Struct
                | Tok::Interface
                | Tok::Void
                | Tok::Ident(_)
                | Tok::RBracket
                | Tok::Question
                | Tok::Gt
        );
        opens && typed && name(i).is_some()
    }) else {
        return;
    };
    let mut i = at + 1;
    if is(i, &Tok::Lt) {
        // Inside of `<S: Source<T>, T>`, the list of the bound is skipped.
        let mut depth = 1;
        while i < toks.len() && depth > 0 {
            i += 1;
            if is(i, &Tok::Lt) {
                depth += 1;
            } else if is(i, &Tok::Gt) {
                depth -= 1;
            }
            if depth != 1 {
                continue;
            }
            let ends = is(i + 1, &Tok::Comma) || is(i + 1, &Tok::Gt) || is(i + 1, &Tok::Colon);
            // After a `:` come the interfaces, not a parameter.
            let first = is(i - 1, &Tok::Lt) || is(i - 1, &Tok::Comma) || name(i - 1).is_some();
            if let (Some(n), true, true) = (name(i), ends, first) {
                out.push(item(n, kind::TYPE_PARAM, ""));
            }
        }
        i += 1;
    }
    // What is written before a function is not inside of it.
    let cursor = |t: &Token| matches!(&t.tok, Tok::Ident(n) if n == CURSOR);
    if !is(i, &Tok::LParen) || toks[..i].iter().any(cursor) {
        return;
    }
    while i < toks.len() && !is(i, &Tok::RParen) {
        i += 1;
        let typed = matches!(
            toks[i.min(toks.len()) - 1].tok,
            Tok::Ident(_) | Tok::RBracket | Tok::Question | Tok::Gt
        );
        let ends = is(i + 1, &Tok::Comma) || is(i + 1, &Tok::RParen);
        if let (Some(n), true, true) = (name(i), typed, ends) {
            out.push(item(n, kind::VARIABLE, ""));
        }
    }
}

fn params(sigs: &Sigs, params: &[ParamInfo]) -> String {
    let list: Vec<String> = params
        .iter()
        .map(|p| {
            let mode = match p.mode {
                ParamMode::Value => "",
                ParamMode::Ref => "ref ",
                ParamMode::ConstRef => "const ref ",
            };
            format!("{mode}{} {}", sigs.type_name(&p.ty), p.name)
        })
        .collect();
    list.join(", ")
}

/// `u32 add(u32 a, ref Point p)`.
pub fn fn_sig(sigs: &Sigs, f: &FnInfo) -> String {
    format!(
        "{} {}({})",
        sigs.type_name(&f.ret),
        f.name,
        params(sigs, &f.params)
    )
}

/// `fn_sig` of a function an interface requires.
pub fn iface_fn_sig(sigs: &Sigs, f: &IfaceFn) -> String {
    let ret = sigs.type_name(&f.ret);
    format!("{ret} {}({})", f.name, params(sigs, &f.params))
}

/// The functions of a type that `module` can call: the methods, on a value,
/// or the others, on the type.
fn fns(sigs: &Sigs, module: usize, ty: &Ty, env: &Env, methods: bool) -> Vec<Item> {
    let near = sigs.module_of(ty).is_none_or(|m| m == module);
    let extended = sigs
        .extends
        .iter()
        .filter(|x| x.ty == *ty)
        .flat_map(|x| x.fns.values());
    let mut list: Vec<Item> = sigs
        .fns_of(ty)
        .into_iter()
        .flat_map(|t| t.values())
        .chain(extended)
        .filter(|f| sigs.unmet_in(**f, env).is_none())
        .map(|f| &sigs.fns[*f])
        .filter(|f| f.is_method() == methods && (near || f.is_pub))
        // On a parameter of a template, only what its bounds here give.
        .filter(|f| match (ty, f.iface) {
            (Ty::Param(..), Some(i)) => sigs.implements(ty, i, env),
            _ => true,
        })
        .map(|f| {
            let k = if methods {
                kind::METHOD
            } else {
                kind::FUNCTION
            };
            item(f.name.clone(), k, fn_sig(sigs, f))
        })
        .collect();
    // What `if (T is Interface)` says that a parameter is, for its side.
    if let Ty::Param(_, i) = ty {
        let known = env.bounds.get(*i).into_iter().flatten();
        for f in known.flat_map(|b| sigs.iface_fns(*b)) {
            if methods && !list.iter().any(|x| x.label == f.name) {
                list.push(item(f.name.clone(), kind::METHOD, iface_fn_sig(sigs, f)));
            }
        }
    }
    list.sort_by(|a, b| a.label.cmp(&b.label));
    list
}

/// The functions of a type that are templates: the ones with parameters of
/// their own, and the ones an interface gives (Chapter 22). They are the
/// methods, on a value, or the others, on the type.
fn generated(sigs: &Sigs, module: usize, ty: &Ty, env: &Env, methods: bool) -> Vec<Item> {
    let near = sigs.module_of(ty).is_none_or(|m| m == module);
    let mut list = Vec::new();
    for t in 0..sigs.templates.len() {
        let info = &sigs.templates[t];
        let name = plain_name(&info.name);
        let found = match &info.owner {
            Some(Owner::Method(..)) if near || info.is_pub => sigs.own_template(ty, name),
            Some(Owner::Given(_)) => sigs.given(ty, name, env),
            _ => None,
        };
        if found.is_none_or(|(k, _)| k != t) {
            continue;
        }
        let own = sigs.inst_index.get(&(t, abstract_args(info, t)));
        let Some(f) = own.and_then(|i| sigs.instances[*i].fid) else {
            continue;
        };
        let method = sigs.fns[f].is_method() || matches!(info.owner, Some(Owner::Given(_)));
        if method == methods {
            let k = if methods {
                kind::METHOD
            } else {
                kind::FUNCTION
            };
            list.push(item(name, k, fn_sig(sigs, &sigs.fns[f])));
        }
    }
    list
}

/// The fields of a struct that `module` can use.
fn fields(sigs: &Sigs, module: usize, ty: &Ty) -> Vec<Item> {
    let Ty::Struct(s) = ty else {
        return Vec::new();
    };
    let info = &sigs.structs[s.0];
    info.fields
        .iter()
        .filter(|f| *s != WRITER && (info.module == module || f.is_pub))
        .map(|f| item(f.name.clone(), kind::FIELD, sigs.field_type(f)))
        .collect()
}

/// Whether an item is a pool of a struct, which goes after its name too.
fn is_pool(sigs: &Sigs, ty: &Ty, i: &Item) -> bool {
    let Ty::Struct(s) = ty else { return false };
    let mut fields = sigs.structs[s.0].fields.iter();
    fields.any(|f| f.name == i.label && matches!(f.ty, Ty::Struct(p) if sigs.structs[p.0].inner))
}

/// The pools of a struct, and its other fields.
pub fn pools_and_fields(sigs: &Sigs, module: usize, ty: &Ty) -> (Vec<Item>, Vec<Item>) {
    fields(sigs, module, ty)
        .into_iter()
        .partition(|i| is_pool(sigs, ty, i))
}

/// Whether the word at `i` is the allocator of a pool, after its `in`.
pub fn is_allocator(toks: &[Token], i: usize) -> bool {
    let ends = |t: &Token| matches!(t.tok, Tok::Semi | Tok::LBrace | Tok::RBrace);
    let start = toks[..i].iter().rposition(ends).map_or(0, |p| p + 1);
    let decl = &toks[start..i];
    decl.iter().any(|t| t.tok == Tok::Pool) && decl.last().is_some_and(|t| t.tok == Tok::In)
}

/// The name of the struct whose body the word at `i` is in.
pub fn struct_around(toks: &[Token], i: usize) -> Option<&str> {
    let mut depth = 0;
    for p in (0..i).rev() {
        match &toks[p].tok {
            Tok::RBrace => depth += 1,
            Tok::LBrace if depth > 0 => depth -= 1,
            Tok::LBrace => {
                // The header: from the last `}` or `;` to this brace.
                let start = (0..p)
                    .rev()
                    .find(|q| matches!(toks[*q].tok, Tok::Semi | Tok::LBrace | Tok::RBrace))
                    .map_or(0, |q| q + 1);
                let at = (start..p).find(|q| toks[*q].tok == Tok::Struct);
                if let Some(Tok::Ident(n)) = at.map(|q| &toks[q + 1].tok) {
                    return Some(n);
                }
            }
            _ => {}
        }
    }
    None
}

/// What goes after the `.` of a pool (Chapter 24).
fn of_pool(sigs: &Sigs, pool: &Ty) -> Option<Vec<Item>> {
    let info = match pool {
        Ty::Struct(s) => &sigs.structs[s.0],
        _ => return None,
    };
    if !(info.pool || info.inner) {
        return None;
    }
    let values = &info
        .fields
        .iter()
        .find(|f| f.name == crate::pools::VALUES)?
        .ty;
    let (name, value) = (&info.name, sigs.type_name(values.elem()?));
    let fns = [
        ("add", format!("{name}.Id!{name}.Error add({value} value)")),
        ("cap", "usize cap()".into()),
        ("clear", "void clear()".into()),
        ("edit", format!("ref? {value} edit({name}.Id id)")),
        ("find", format!("const ref? {value} find({name}.Id id)")),
        ("has", format!("bool has({name}.Id id)")),
        ("ids", format!("Iterator<{name}.Id> ids()")),
        ("len", "usize len()".into()),
        ("remove", format!("{value}? remove({name}.Id id)")),
    ];
    // The types go after the name of the pool, and not after a value.
    let mut list = match info.pool {
        true => types_of_pool(name),
        false => Vec::new(),
    };
    list.extend(fns.map(|(n, sig)| item(n, kind::METHOD, sig)));
    Some(list)
}

fn types_of_pool(name: &str) -> Vec<Item> {
    vec![
        item("Id", kind::STRUCT, format!("struct {name}.Id")),
        item("Error", kind::ENUM, format!("enum {name}.Error")),
    ]
}

/// What goes after the `.` of a value.
pub fn of_value(sigs: &Sigs, module: usize, ty: &Ty, env: &Env) -> Vec<Item> {
    if let Some(list) = of_pool(sigs, ty) {
        return list;
    }
    let mut list = fields(sigs, module, ty);
    list.extend(fns(sigs, module, ty, env, true));
    for i in generated(sigs, module, ty, env, true) {
        if !list.iter().any(|x| x.label == i.label) {
            list.push(i);
        }
    }
    let on = match ty {
        Ty::Rune => Some(On::Letter),
        Ty::Int(IntTy::U8) => Some(On::Byte),
        Ty::Struct(s) if sigs.structs[s.0].text => Some(On::Text),
        t if *t == Ty::str() => Some(On::Text),
        _ => None,
    };
    for (_, name, _, sig) in on.into_iter().flat_map(crate::modules::letters_fns) {
        if !list.iter().any(|x| x.label == *name) {
            list.push(item(*name, kind::METHOD, *sig));
        }
    }
    match ty {
        // A value that may be missing has nothing until it is unwrapped.
        Ty::Opt(_) | Ty::Res(..) | Ty::Error | Ty::Void => return Vec::new(),
        Ty::Array(..) | Ty::Slice(..) => list.push(item("len", kind::METHOD, "usize len()")),
        Ty::Int(it) => list.extend(bit_methods(*it)),
        Ty::Float(f) => {
            let f = sigs.type_name(&Ty::Float(*f));
            let sig = format!("{f} mul_add({f} factor, {f} more)");
            list.push(item("mul_add", kind::METHOD, sig));
        }
        // The library alone calls an allocator.
        Ty::Dyn(i, _) if !sigs.is_mem_allocator(*i) => {
            let fns = sigs.table_fns(*i).iter();
            list.extend(fns.map(|f| item(f.name.clone(), kind::METHOD, iface_fn_sig(sigs, f))));
        }
        Ty::Struct(s) if *s == WRITER => {
            for n in ["print", "println"] {
                list.push(item(n, kind::METHOD, format!("void {n}(str format, ...)")));
            }
        }
        Ty::Struct(s) if sigs.structs[s.0].text => {
            list.push(item("format", kind::METHOD, "format(str format, ...)"));
        }
        Ty::Rune => list.push(item("len", kind::METHOD, "usize len()")),
        Ty::File => {
            let sig = "usize!fs.Error read(ref u8[] block)";
            list.push(item("read", kind::METHOD, sig));
        }
        _ => {}
    }
    let elem = match ty {
        Ty::Array(t, _) | Ty::Slice(t, _) => Some((**t).clone()),
        Ty::Struct(s) => sigs.structs[s.0].sequence.and_then(|(d, _)| {
            let data = &sigs.structs[s.0].fields[d].ty;
            data.elem().cloned()
        }),
        _ => None,
    };
    if let Some(t) = elem.filter(|t| sigs.implements(t, core_id(Core::Copy), env)) {
        let sig = format!("Iterator<{}> iter()", sigs.type_name(&t));
        list.push(item("iter", kind::METHOD, sig));
    }
    let hashes = !matches!(ty, Ty::Dyn(..) | Ty::File)
        && sigs.implements(ty, core_id(Core::Hash), env)
        && !list.iter().any(|i| i.label == "hash");
    if hashes {
        list.push(item("hash", kind::METHOD, "u64 hash()"));
    }
    list
}

/// The bit methods of an integer (Chapter 4).
fn bit_methods(it: IntTy) -> impl Iterator<Item = Item> {
    use BitOp::*;
    [
        Bit,
        WithBit,
        Field,
        WithField,
        Rotl,
        Rotr,
        TrailingZeros,
        LeadingZeros,
        CountOnes,
        ToBe,
        ToLe,
    ]
    .into_iter()
    .filter(move |op| it.bits() > 8 || !matches!(op, ToBe | ToLe))
    .map(move |op| {
        let ret = match op {
            Bit => "bool",
            TrailingZeros | LeadingZeros | CountOnes => "u32",
            _ => it.name(),
        };
        let sig = format!("{ret} {}{}", op.name(), op.params());
        item(op.name(), kind::METHOD, sig)
    })
}

/// What goes after the `.` of the name of a type.
pub fn of_type(sigs: &Sigs, module: usize, ty: &Ty) -> Vec<Item> {
    if let Ty::Struct(s) = ty {
        if sigs.structs[s.0].inner {
            return types_of_pool(&sigs.structs[s.0].name);
        }
    }
    if let Some(list) = of_pool(sigs, ty) {
        return list;
    }
    let name = sigs.type_name(ty);
    let mut list = fields(sigs, module, ty);
    list.retain(|i| is_pool(sigs, ty, i));
    if !matches!(ty, Ty::Error) {
        for (n, detail) in [
            ("name", "str"),
            ("kind", "types.Kind"),
            ("size", "usize"),
            ("align", "usize"),
        ] {
            list.push(item(n, kind::CONSTANT, detail));
        }
        if matches!(ty, Ty::Struct(_) | Ty::Param(..)) {
            list.push(item("fields", kind::CONSTANT, "the fields"));
        }
        if matches!(ty, Ty::Enum(_) | Ty::Param(..)) {
            list.push(item("variants", kind::CONSTANT, "the variants"));
        }
    }
    if matches!(ty, Ty::Int(_) | Ty::Float(_)) {
        list.push(item("min", kind::CONSTANT, name.clone()));
        list.push(item("max", kind::CONSTANT, name.clone()));
    }
    if matches!(ty, Ty::Int(it) if it.bits() > 8) {
        for n in ["from_be", "from_le"] {
            list.push(item(n, kind::FUNCTION, format!("{name} {n}({name} value)")));
        }
    }
    if matches!(ty, Ty::Int(_) | Ty::Ranged(_)) {
        for (n, args) in [
            ("parse_base", "str text, u32 base"),
            ("sat", "value"),
            ("wrap", "value"),
        ] {
            list.push(item(n, kind::FUNCTION, format!("{n}({args})")));
        }
    }
    if matches!(ty, Ty::Int(_) | Ty::Ranged(_) | Ty::Float(_) | Ty::Bool) {
        list.push(item("parse", kind::FUNCTION, "parse(str text)"));
    }
    if *ty == Ty::Rune {
        list.push(item("from", kind::FUNCTION, "rune? from(u32 number)"));
    }
    if *ty == Ty::str() {
        for (n, sig) in [
            (
                "from_utf8",
                "str!text.ParseError from_utf8(const u8[] bytes)",
            ),
            ("utf8_prefix", "str utf8_prefix(const u8[] bytes)"),
        ] {
            list.push(item(n, kind::FUNCTION, sig));
        }
    }
    if let Ty::Enum(e) = ty {
        list.extend(variants(sigs, ty));
        if let (Some(r), false) = (
            sigs.enums[e.0].repr,
            sigs.enums[e.0].fns.contains_key("from"),
        ) {
            let sig = format!("{name}? from({} number)", r.name());
            list.push(item("from", kind::FUNCTION, sig));
        }
    }
    list.extend(fns(sigs, module, ty, &Env::default(), false));
    list.extend(generated(sigs, module, ty, &Env::default(), false));
    list
}

fn variants(sigs: &Sigs, ty: &Ty) -> Vec<Item> {
    let Ty::Enum(e) = ty else {
        return Vec::new();
    };
    let info = &sigs.enums[e.0];
    info.variants
        .iter()
        .map(|v| {
            let data: Vec<String> = v
                .fields
                .iter()
                .map(|f| format!("{} {}", sigs.type_name(&f.ty), f.name))
                .collect();
            let data = if data.is_empty() {
                String::new()
            } else {
                format!("({})", data.join(", "))
            };
            let detail = format!("{}.{}{data}", info.name, v.name);
            item(v.name.clone(), kind::VARIANT, detail)
        })
        .collect()
}

/// The functions of `std.io`, which the checks know by name (Chapters 3
/// and 4).
fn std_io() -> Vec<Item> {
    let mut list: Vec<Item> = [
        ("print", "void print(str format, ...)"),
        ("println", "void println(str format, ...)"),
        ("read_line", "str read_line(ref u8[] buffer)"),
        ("ask_str", "str ask_str(str prompt, ref u8[] buffer)"),
    ]
    .iter()
    .map(|(n, d)| item(*n, kind::FUNCTION, *d))
    .collect();
    for t in ALL_INTS {
        let n = t.name();
        list.push(item(
            format!("ask_{n}"),
            kind::FUNCTION,
            format!("{n} ask_{n}(str prompt)"),
        ));
    }
    // The writer a `show` receives (Chapter 18).
    list.push(item("Writer", kind::STRUCT, "struct Writer"));
    list.sort_by(|a, b| a.label.cmp(&b.label));
    list
}

/// The functions and types of `std.fs` (Chapter 6).
fn std_fs() -> Vec<Item> {
    [
        ("Error", kind::ENUM, "enum Error"),
        ("File", kind::STRUCT, "struct File"),
        ("create", kind::FUNCTION, "File!fs.Error create(str path)"),
        ("open", kind::FUNCTION, "File!fs.Error open(str path)"),
        (
            "read_line",
            kind::FUNCTION,
            "str!fs.Error read_line(ref File file, ref u8[] buffer)",
        ),
        (
            "write",
            kind::FUNCTION,
            "void write(ref File file, str text)",
        ),
    ]
    .iter()
    .map(|(n, k, d)| item(*n, *k, *d))
    .collect()
}

/// What goes after the `.` of a module that the module `from` imports.
pub fn of_module(sigs: &Sigs, from: usize, target: Target) -> Vec<Item> {
    match target {
        Target::StdIo => std_io(),
        Target::StdFs => std_fs(),
        Target::Options => {
            let options = sigs.options_of(from).1.iter();
            let detail = |o: &crate::project::PackageOption| format!("= {}", o.value);
            options
                .map(|o| item(o.name.clone(), kind::CONSTANT, detail(o)))
                .collect()
        }
        Target::Module(m) => declared(sigs, m, true),
    }
}

/// The items a module declares.
fn declared(sigs: &Sigs, m: usize, only_pub: bool) -> Vec<Item> {
    let mut list: Vec<Item> = sigs.modules[m]
        .items
        .iter()
        // `Tasks.Id` goes after the name of its pool.
        .filter(|(name, i)| !name.contains('.') && (!only_pub || sigs.item_is_pub(**i)))
        .map(|(name, i)| of_item(sigs, name, *i))
        .collect();
    list.extend(sigs.modules[m].aliases.keys().map(|n| other_name(n)));
    // A type with two forms, as `List`, is one name.
    list.sort_by(|a, b| a.label.cmp(&b.label));
    list.dedup_by(|a, b| a.label == b.label);
    list
}

fn of_item(sigs: &Sigs, name: &str, i: ItemRef) -> Item {
    let name = crate::modules::plain_name(name);
    let (k, detail) = match i {
        ItemRef::Fn(f) => (kind::FUNCTION, fn_sig(sigs, &sigs.fns[f])),
        ItemRef::Struct(s) if sigs.structs[s.0].pool => (kind::STRUCT, format!("pool {name}")),
        ItemRef::Struct(_) => (kind::STRUCT, format!("struct {name}")),
        ItemRef::Enum(_) => (kind::ENUM, format!("enum {name}")),
        ItemRef::Const(c) => {
            let ty = sigs.type_name(&sigs.consts[c].ty);
            match sigs.consts[c].global {
                true => (kind::VARIABLE, format!("{ty} {name}")),
                false => (kind::CONSTANT, format!("const {ty} {name}")),
            }
        }
        ItemRef::Range(_) => (kind::STRUCT, format!("type {name}")),
        ItemRef::Template(t) => {
            let k = match sigs.templates[t].kind {
                crate::sigs::TemplKind::Struct => kind::STRUCT,
                crate::sigs::TemplKind::Fn => kind::FUNCTION,
                crate::sigs::TemplKind::Iface => kind::INTERFACE,
            };
            (k, name.to_string())
        }
        ItemRef::Iface(_) => (kind::INTERFACE, format!("interface {name}")),
    };
    item(name, k, detail)
}

/// What a file names without a module: what it declares, the modules it
/// imports and the items it imports by name.
pub fn of_file(sigs: &Sigs, m: usize) -> Vec<Item> {
    let mut list = declared(sigs, m, false);
    for (alias, target) in &sigs.modules[m].imports {
        let detail = match target {
            Target::Module(t) => sigs.modules[*t].key.clone(),
            Target::StdIo => "std.io".into(),
            Target::StdFs => "std.fs".into(),
            Target::Options => "options".into(),
        };
        list.push(item(alias.clone(), kind::MODULE, detail));
    }
    for (name, other) in &sigs.modules[m].named {
        if let Some(i) = sigs.modules[*other].items.get(name) {
            list.push(of_item(sigs, name, *i));
        } else if sigs.modules[*other].aliases.contains_key(name) {
            list.push(other_name(name));
        }
    }
    list
}

/// `c.int`, another name of a type.
fn other_name(name: &str) -> Item {
    item(name, kind::STRUCT, format!("type {name}"))
}

/// What goes after `Ptr.`, whose type the call says (Chapter 30).
pub fn of_pointer() -> Vec<Item> {
    let all = [("to", "to(&place)"), ("at", "at(usize address)")];
    let all = all.iter().map(|(n, d)| item(*n, kind::FUNCTION, *d));
    all.collect()
}

/// What closes the brackets still open on the line of the cursor, the word
/// `i`, where the next line is not a part of them: it goes on with a chain
/// (`.filter(x => x|` before `.map(...)`), it closes the block the line is
/// in (`add({ .id|` before the `}` of an `if`), or it is another declaration
/// (`void f() { g(|` before `u8 h()`).
pub fn closers(toks: &[Token], i: usize, text: &str) -> String {
    let next = &toks[i + 1];
    let between = &text[toks[i].span.hi as usize..next.span.lo as usize];
    // In `{ .hour`, a next line with a point gives another field, and no
    // chain goes on.
    let field = i >= 2
        && toks[i - 1].tok == Tok::Dot
        && matches!(toks[i - 2].tok, Tok::LBrace | Tok::Comma);
    let other = if field { Tok::RBrace } else { Tok::Dot };
    if !between.contains('\n') {
        return String::new();
    }
    let step = |t: &Tok| match t {
        Tok::LParen | Tok::LBracket | Tok::LBrace => 1,
        Tok::RParen | Tok::RBracket | Tok::RBrace => -1,
        _ => 0,
    };
    let start_of = |at: u32| text[..at as usize].rfind('\n').map_or(0, |k| k + 1) as u32;
    let start = start_of(toks[i].span.lo);
    let mut open: Vec<char> = Vec::new();
    for t in toks[..i].iter().filter(|t| t.span.lo >= start) {
        match t.tok {
            Tok::LParen => open.push(')'),
            Tok::LBracket => open.push(']'),
            Tok::LBrace => open.push('}'),
            Tok::RParen | Tok::RBracket | Tok::RBrace => {
                open.pop();
            }
            _ => {}
        }
    }
    let before: i32 = toks[..i]
        .iter()
        .filter(|t| t.span.lo < start)
        .map(|t| step(&t.tok))
        .sum();
    let outside = before == 0 && next.span.lo == start_of(next.span.lo);
    if next.tok != other && !(open.contains(&'}') && outside) {
        return String::new();
    }
    // The ones that a later line closes stay as they are.
    let missing: i32 = toks.iter().map(|t| step(&t.tok)).sum();
    let count = usize::try_from(missing).unwrap_or(0);
    open.iter().rev().take(count).collect()
}

fn variables(sigs: &Sigs, names: &[(String, Ty)]) -> Vec<Item> {
    names
        .iter()
        // The word being written may be the name of a declaration.
        .filter(|(n, _)| n != CURSOR)
        .map(|(n, t)| item(n.clone(), kind::VARIABLE, sigs.type_name(t)))
        .collect()
}

/// What goes at the cursor the checks found. `None` where the names of the
/// last check say more: a pattern of the error of a pool, whose type has a
/// name of two or three words, of which the cursor may be at any.
pub fn at(sigs: &Sigs, cursor: &Cursor) -> Option<Vec<Item>> {
    let m = cursor.module;
    let mut list = match &cursor.place {
        Place::Value(ty) => of_value(sigs, m, ty, &cursor.env),
        Place::Walked(ty) => {
            let mut list = of_value(sigs, m, ty, &cursor.env);
            list.extend(with_parts());
            list
        }
        Place::List => of_list(),
        Place::Part(variant) => of_part(*variant),
        Place::Type(ty) => of_type(sigs, m, ty),
        // `Point.closer`, a method held as a function (Chapter 22).
        Place::Held(ty) => {
            let mut list = of_type(sigs, m, ty);
            list.extend(fns(sigs, m, ty, &cursor.env, true));
            list
        }
        Place::Module(t) => of_module(sigs, m, *t),
        Place::Names(names) => {
            let mut list = variables(sigs, names);
            let params = cursor.env.names.iter();
            list.extend(params.map(|n| item(n.clone(), kind::TYPE_PARAM, "")));
            if let Some(owner) = &cursor.owner {
                list.push(item("Self", kind::KEYWORD, ""));
                list.extend(pools_and_fields(sigs, m, owner).0);
            }
            list.extend(of_file(sigs, m));
            list.extend(language());
            list
        }
        Place::FormatName(names) => {
            let mut list = variables(sigs, names);
            let file = of_file(sigs, m).into_iter();
            list.extend(file.filter(|i| i.kind == kind::CONSTANT));
            list
        }
        Place::FormatField(ty) => fields(sigs, m, ty),
        Place::Field(ty, given) => fields(sigs, m, ty)
            .into_iter()
            .filter(|i| !given.contains(&i.label) && !is_pool(sigs, ty, i))
            .collect(),
        Place::Param(names) => variables(sigs, names),
        Place::Pattern(ty) => {
            let words: &[&str] = match ty {
                Ty::Opt(_) => &["some", "none"],
                Ty::Res(..) => &["ok", "err"],
                _ => &[],
            };
            let mut list: Vec<Item> = words.iter().map(|w| item(*w, kind::KEYWORD, "")).collect();
            if let Ty::Enum(_) = ty {
                let name = sigs.type_name(ty);
                let first = name.split('.').next().unwrap_or_default();
                list.push(item(first, kind::ENUM, ""));
                list.extend(
                    of_file(sigs, m)
                        .into_iter()
                        .filter(|i| i.kind == kind::MODULE),
                );
            }
            list
        }
        Place::Variant(Ty::Enum(e)) if sigs.pool_error(*e) => return None,
        Place::Variant(ty) => variants(sigs, ty),
    };
    // The innermost name hides the others.
    let mut seen = std::collections::HashSet::new();
    list.retain(|i| seen.insert(i.label.clone()));
    Some(list)
}

/// Whether the word at `i` is the name of something being declared, which
/// nothing that exists completes: `u32 total`, `struct Ring`, `for (i in`.
pub fn is_new_name(toks: &[Token], i: usize, text: &str) -> bool {
    let Some(prev) = i.checked_sub(1).map(|p| &toks[p]) else {
        return false;
    };
    let same_line = !text[prev.span.hi as usize..toks[i].span.lo as usize].contains('\n');
    match &prev.tok {
        // A pattern follows these.
        Tok::Ident(n) => same_line && !matches!(n.as_str(), "some" | "ok" | "err"),
        // `ref? Sensor`: the type comes after the `?`.
        Tok::Question if i >= 2 && toks[i - 2].tok == Tok::Ref => false,
        Tok::RBracket | Tok::Question => same_line,
        Tok::Auto | Tok::Void | Tok::Struct | Tok::Enum | Tok::Interface | Tok::Type => true,
        Tok::LParen => i >= 2 && toks[i - 2].tok == Tok::For,
        _ => false,
    }
}

/// The path before the word at `i` when it is a part of an import: `std` in
/// `import std.li`.
pub fn import_path(toks: &[Token], i: usize) -> Option<Vec<String>> {
    let mut path = Vec::new();
    let mut at = i;
    while at >= 2 && toks[at - 1].tok == Tok::Dot {
        let Tok::Ident(n) = &toks[at - 2].tok else {
            return None;
        };
        path.insert(0, n.clone());
        at -= 2;
    }
    (at >= 1 && toks[at - 1].tok == Tok::Import).then_some(path)
}

/// What an `import` can name after `path`: the library, the modules in the
/// folder of the package, and its dependencies. A file of `tests/` imports
/// the package by its name (Chapter 20).
pub fn of_import(path: &[String], graph: &crate::deps::Graph, in_tests: bool) -> Vec<Item> {
    let modules = |dir: &std::path::Path| -> Vec<Item> {
        let mut list: Vec<Item> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let name = crate::modules::module_name(p.file_stem()?.to_str()?);
                let ident = !name.is_empty()
                    && !name.starts_with(|c: char| c.is_ascii_digit())
                    && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                let module = p.extension().is_some_and(|x| x == "grz") && name != "main";
                (ident && (module || p.is_dir())).then(|| item(name, kind::MODULE, ""))
            })
            .collect();
        list.sort_by(|a, b| a.label.cmp(&b.label));
        list
    };
    let root = graph.root();
    let Some(first) = path.first() else {
        let mut list = vec![
            item("std", kind::MODULE, "the standard library"),
            item("options", kind::MODULE, "the options of the package"),
        ];
        if in_tests {
            list.push(item(root.module(), kind::MODULE, ""));
        } else {
            list.extend(modules(&root.src));
        }
        let chips = crate::modules::CHIPS.iter();
        list.extend(chips.map(|(n, _)| item(*n, kind::MODULE, format!("the chip {n}"))));
        list.extend(
            root.deps
                .iter()
                .map(|(n, _)| item(n.clone(), kind::MODULE, "")),
        );
        return list;
    };
    if first == "std" {
        let known = crate::modules::STD_MODULES.iter().map(|(n, _)| *n);
        return if path.len() == 1 {
            ["io", "fs"]
                .into_iter()
                .chain(known)
                .map(|n| item(n, kind::MODULE, format!("std.{n}")))
                .collect()
        } else {
            Vec::new()
        };
    }
    let dep = root.deps.iter().find(|(n, _)| n == first);
    let (mut dir, rest) = match dep {
        Some((_, d)) => (graph.packages[*d].src.clone(), &path[1..]),
        None if in_tests && *first == root.module() => (root.src.clone(), &path[1..]),
        None => (root.src.clone(), path),
    };
    dir.extend(rest);
    modules(&dir)
}

/// What can start at a place of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    /// A statement of a block.
    Statement,
    /// The same, or the `else` of the `if`, or of the `case` of a `select`,
    /// that ends before it.
    AfterIf,
    /// After an `else`: a block or another `if`.
    Else,
    /// A `case` of a `switch`.
    Case,
    /// A `case` of a `select`.
    SelectCase,
    /// The same, or the `else` of the `case` before it.
    AfterSelectCase,
    /// An item of a file.
    Item,
    /// An item of a file, after its `pub`.
    Public,
}

/// The structures of the language: the word, what the list shows beside it
/// and what the editor writes.
type Structure = (&'static str, &'static str, &'static str);

const IF: Structure = ("if", "if (condition) { }", "if (${1:condition}) {\n\t$0\n}");
const ELSE: Structure = ("else", "else { }", "else {\n\t$0\n}");

const STATEMENTS: &[Structure] = &[
    IF,
    (
        "while",
        "while (condition) { }",
        "while (${1:condition}) {\n\t$0\n}",
    ),
    (
        "for",
        "for (i in 0..n) { }",
        "for (${1:i} in ${2:0..n}) {\n\t$0\n}",
    ),
    (
        "switch",
        "switch (value) { }",
        "switch (${1:value}) {\n\t$0\n}",
    ),
    (
        "select",
        "select { case operation { } }",
        "select {\n\tcase ${1:operation} {\n\t\t$0\n\t}\n}",
    ),
];

const CASES: &[Structure] = &[
    ("case", "case pattern:", "case ${1:pattern}: $0"),
    ("default", "default:", "default: $0"),
];

const SELECT_CASES: &[Structure] = &[
    (
        "case",
        "case operation { }",
        "case ${1:operation} {\n\t$0\n}",
    ),
    ("default", "default { }", "default {\n\t$0\n}"),
];

const DECLARATIONS: &[Structure] = &[
    ("struct", "struct Name { }", "struct ${1:Name} {\n\t$0\n}"),
    ("enum", "enum Name { }", "enum ${1:Name} {\n\t$0\n}"),
    (
        "interface",
        "interface Name { }",
        "interface ${1:Name} {\n\t$0\n}",
    ),
    (
        "type",
        "type Name = u32 in 0..10;",
        "type ${1:Name} = ${2:u32} in ${3:0..10};$0",
    ),
];

/// The declarations that take no `pub`.
const PRIVATE: &[Structure] = &[
    (
        "extend",
        "extend Type : Interface { }",
        "extend ${1:Type} : ${2:Interface} {\n\t$0\n}",
    ),
    (
        "test",
        "@test void name() { }",
        "@test\nvoid ${1:name}() {\n\t$0\n}",
    ),
];

const MAIN: Structure = ("main", "void main() { }", "void main() {\n\t$0\n}");

/// The place of the bracket that opens the one at `close`.
fn opening(toks: &[Token], close: usize) -> Option<usize> {
    let mut depth = 0;
    (0..=close).rev().find(|p| {
        match toks[*p].tok {
            Tok::RBrace | Tok::RParen | Tok::RBracket => depth += 1,
            Tok::LBrace | Tok::LParen | Tok::LBracket => depth -= 1,
            _ => {}
        }
        depth == 0
    })
}

/// The bracket the word at `i` is in.
fn bracket_around(toks: &[Token], i: usize) -> Option<usize> {
    let mut at = i;
    while at > 0 {
        at -= 1;
        match toks[at].tok {
            Tok::RBrace | Tok::RParen | Tok::RBracket => at = opening(toks, at)?,
            Tok::LBrace | Tok::LParen | Tok::LBracket => return Some(at),
            _ => {}
        }
    }
    None
}

/// Where the statement, the `case` or the item that has the word at `i`
/// starts.
fn start_of(toks: &[Token], i: usize) -> usize {
    let mut at = i;
    while at > 0 {
        match toks[at - 1].tok {
            Tok::Semi | Tok::LBrace | Tok::RBrace => break,
            Tok::RParen | Tok::RBracket => match opening(toks, at - 1) {
                Some(p) => at = p,
                None => break,
            },
            _ => at -= 1,
        }
    }
    at
}

/// What starts in the braces the word at `i` is in; none in the ones of a
/// value or of a type.
fn inside(toks: &[Token], i: usize) -> Option<Start> {
    let Some(open) = bracket_around(toks, i) else {
        return Some(Start::Item);
    };
    if toks[open].tok != Tok::LBrace {
        return None;
    }
    let header = &toks[start_of(toks, open)..open];
    let Some(last) = header.last() else {
        // A block on its own, or a value inside of another.
        return inside(toks, open).filter(|s| *s == Start::Statement);
    };
    match header[0].tok {
        Tok::Switch => return Some(Start::Case),
        Tok::Select => return Some(Start::SelectCase),
        _ => {}
    }
    let of_type = |t: &Token| {
        matches!(
            t.tok,
            Tok::Struct | Tok::Enum | Tok::Interface | Tok::Extend
        )
    };
    let value = matches!(
        last.tok,
        Tok::Eq | Tok::Comma | Tok::LParen | Tok::LBracket | Tok::Return | Tok::Colon
    );
    (!value && !header.iter().any(of_type)).then_some(Start::Statement)
}

/// What can start at the word at `i`, by what is written before it.
fn start_at(toks: &[Token], i: usize) -> Option<Start> {
    let Some(before) = i.checked_sub(1) else {
        return Some(Start::Item);
    };
    match toks[before].tok {
        Tok::Semi | Tok::LBrace => inside(toks, i),
        Tok::RBrace => {
            let first = opening(toks, before).map(|p| start_of(toks, p));
            // `} else if (b) {` starts at its `else`.
            let word = first.map(|f| match toks[f].tok {
                Tok::Else => &toks[f + 1].tok,
                _ => &toks[f].tok,
            });
            Some(match (inside(toks, i)?, word) {
                (Start::Statement, Some(Tok::If)) => Start::AfterIf,
                (Start::SelectCase, Some(Tok::Case)) => Start::AfterSelectCase,
                (s, _) => s,
            })
        }
        Tok::Else if before > 0 && toks[before - 1].tok == Tok::RBrace => Some(Start::Else),
        // The statement of a `case` of a `switch`.
        Tok::Colon => {
            let first = &toks[start_of(toks, before)].tok;
            let case = matches!(first, Tok::Case | Tok::Default);
            case.then_some(Start::Statement)
        }
        Tok::Pub => (inside(toks, i)? == Start::Item).then_some(Start::Public),
        _ => None,
    }
}

/// The text with a `case` at the word, to ask the checks what its `switch`
/// is over, when a `case` can start there.
pub fn as_case(toks: &[Token], i: usize, text: &str, rest: &str) -> Option<String> {
    let rest = rest.trim();
    let alone = rest.is_empty() || rest.starts_with('}');
    if !alone || start_at(toks, i) != Some(Start::Case) {
        return None;
    }
    let (lo, hi) = (toks[i].span.lo as usize, toks[i].span.hi as usize);
    Some(format!(
        "{}case {CURSOR}: {{ }}{}",
        &text[..lo],
        &text[hi..]
    ))
}

/// The name of an enum as the module `m` writes it.
fn enum_name(sigs: &Sigs, m: usize, e: usize) -> Option<String> {
    let info = &sigs.enums[e];
    let here = &sigs.modules[m];
    let alias = |found: &dyn Fn(&Target) -> bool| {
        let mut all = here.imports.iter().filter(|(_, t)| found(t));
        all.next().map(|(alias, _)| alias.clone())
    };
    if info.name == "fs.Error" {
        return Some(format!("{}.Error", alias(&|t| matches!(t, Target::StdFs))?));
    }
    // `Option<u32>` is `Option` in a pattern.
    let name = plain_name(info.name.split('<').next()?);
    let first = name.split('.').next()?;
    if info.module == m || here.named.get(first) == Some(&info.module) {
        return Some(name.to_string());
    }
    let of = |t: &Target| matches!(t, Target::Module(t) if *t == info.module);
    Some(format!("{}.{name}", alias(&of)?))
}

/// One `case` for each variant that the `switch` at the cursor does not
/// handle yet, with a name for each piece of data.
pub fn cases(sigs: &Sigs, cursor: &Cursor) -> Option<Item> {
    let Place::Pattern(Ty::Enum(e)) = &cursor.place else {
        return None;
    };
    let name = enum_name(sigs, cursor.module, e.0)?;
    let variants = &sigs.enums[e.0].variants;
    let left: Vec<_> = cursor.missing.iter().map(|i| &variants[*i]).collect();
    if left.is_empty() {
        return None;
    }
    let lines: Vec<String> = left
        .iter()
        .enumerate()
        .map(|(n, v)| {
            let data: Vec<&str> = v.fields.iter().map(|f| f.name.as_str()).collect();
            let data = match data.is_empty() {
                true => String::new(),
                false => format!("({})", data.join(", ")),
            };
            // The last place is the end of the last `case`.
            let stop = if n + 1 == left.len() { 0 } else { n + 1 };
            format!("case {name}.{}{data}: ${stop}", v.name)
        })
        .collect();
    let names: Vec<&str> = left.iter().map(|v| v.name.as_str()).collect();
    let snippet = Snippet {
        text: lines.join("\n"),
        word: "case",
    };
    Some(Item {
        snippet: Some(snippet),
        ..item(EVERY_CASE, kind::SNIPPET, names.join(", "))
    })
}

/// The label of [`cases`].
pub const EVERY_CASE: &str = "case for each variant left";

/// Puts in `list` the structures that can start at the word at `i`, each in
/// the place of its plain word. `rest` is what the line has after the word:
/// when it goes on, the structure is already written and only the word is
/// missing. `entry` is whether the file is the one that has `main`.
pub fn structures(list: &mut Vec<Item>, toks: &[Token], i: usize, rest: &str, entry: bool) {
    let rest = rest.trim();
    if !(rest.is_empty() || rest.starts_with('}')) {
        return;
    }
    let Some(start) = start_at(toks, i) else {
        return;
    };
    let mut all: Vec<Structure> = match start {
        Start::Statement | Start::AfterIf => STATEMENTS.to_vec(),
        Start::Else => vec![IF],
        Start::Case => CASES.to_vec(),
        Start::SelectCase | Start::AfterSelectCase => SELECT_CASES.to_vec(),
        Start::Item => [DECLARATIONS, PRIVATE].concat(),
        Start::Public => DECLARATIONS.to_vec(),
    };
    if matches!(start, Start::AfterIf | Start::AfterSelectCase) {
        all.push(ELSE);
    }
    let main =
        |p: &[Token]| matches!(&p[0].tok, Tok::Ident(n) if n == "main") && p[1].tok == Tok::LParen;
    if start == Start::Item && entry && !toks.windows(2).any(main) {
        all.push(MAIN);
    }
    for (label, detail, snippet) in all {
        list.retain(|x| x.label != label || x.kind != kind::KEYWORD);
        list.push(Item {
            snippet: Some(Snippet {
                text: snippet.to_string(),
                word: label,
            }),
            ..item(label, kind::SNIPPET, detail)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diag::Diags;
    use crate::span::FileId;

    fn at_cursor(text: &str) -> (Vec<Token>, usize, String) {
        let text = text.replace('|', CURSOR);
        let toks = crate::lexer::lex(FileId(0), &text, &mut Diags::default());
        let i = toks
            .iter()
            .position(|t| t.tok == Tok::Ident(CURSOR.into()))
            .unwrap();
        (toks, i, text)
    }

    #[test]
    fn every_keyword_is_a_word_of_the_lexer() {
        for k in KEYWORDS {
            let toks = crate::lexer::lex(FileId(0), k, &mut Diags::default());
            assert!(!matches!(toks[0].tok, Tok::Ident(_)), "{k}");
        }
    }

    #[test]
    fn the_block_of_a_line_ends_before_what_is_outside_it() {
        let closed = |text: &str| {
            let (toks, i, text) = at_cursor(text);
            closers(&toks, i, &text)
        };
        assert_eq!(closed("void f() { g(|\n\nu8 h() { return 1; }\n"), ")}");
        assert_eq!(closed("void f() {\n    if (a) { g(|\n    b();\n}\n"), "");
        assert_eq!(closed("void f() { g(|\n    a);\n}\n"), "");
        assert_eq!(closed("void f() {\n    g(|\n    b();\n}\n"), "");
        assert_eq!(closed("void f() { g(|); }\nu8 h() { return 1; }\n"), "");
    }

    #[test]
    fn a_name_being_declared_is_new() {
        for new in ["u32 |", "struct |", "for (|", "u8[4] |", "u32? |", "auto |"] {
            let (toks, i, text) = at_cursor(new);
            assert!(is_new_name(&toks, i, &text), "{new}");
        }
        for old in [
            "|",
            "x = |",
            "f(|",
            "x\n|",
            "x is some |",
            "a + |",
            "a[|",
            "ref? |",
        ] {
            let (toks, i, text) = at_cursor(old);
            assert!(!is_new_name(&toks, i, &text), "{old}");
        }
    }

    #[test]
    fn a_signature_being_written_has_its_parameters() {
        for (text, want) in [
            ("struct Box<T, usize N> { T[|] data; }", vec!["T", "N"]),
            ("struct Box<T: Eq + Show> { T a; |", vec!["T"]),
            ("T pick<T>(bool first, |", vec!["T", "first"]),
            ("str f(str a, str b) from(|) { return a; }", vec!["a", "b"]),
            ("void f() { g(a, b); |", vec![]),
            ("struct S { u8 a; | void f(u8 b) { } }", vec![]),
            ("|", vec![]),
        ] {
            let (toks, i, _) = at_cursor(text);
            let got = declared_params(&toks, i);
            let got: Vec<&str> = got.iter().map(|x| x.label.as_str()).collect();
            assert_eq!(got, want, "{text}");
        }
    }

    #[test]
    fn the_path_of_an_import() {
        for (text, want) in [
            ("import |", Some(vec![])),
            ("import std.|", Some(vec!["std".to_string()])),
            ("x = std.|", None),
            ("|", None),
        ] {
            let (toks, i, _) = at_cursor(text);
            assert_eq!(import_path(&toks, i), want, "{text}");
        }
    }

    /// The words whose structure is offered at the `|`.
    fn offered(text: &str) -> String {
        let rest = text.split_once('|').unwrap().1;
        let rest = rest.lines().next().unwrap_or("").to_string();
        let (toks, i, _) = at_cursor(text);
        let mut list = language();
        structures(&mut list, &toks, i, &rest, true);
        let all = list.iter().filter(|x| x.snippet.is_some());
        all.map(|x| x.label.as_str()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_structure_is_offered_where_it_starts() {
        let statements = "if while for switch select";
        let after_if = "if while for switch select else";
        let public = "struct enum interface type";
        let file = "struct enum interface type extend test";
        let with_main = "struct enum interface type extend test main";
        for (text, want) in [
            // A file.
            ("|", with_main),
            ("import std.io;\n\n|\n\nvoid main() { }", file),
            ("struct A { }\n|", with_main),
            ("pub |", public),
            ("@test\n|", ""),
            // A block.
            ("void f() { | }", statements),
            ("void f() {\n    g();\n    |\n}", statements),
            ("void f() {\n    { | }\n}", statements),
            ("void f() { while (a) { | } }", statements),
            ("void f() { while (a) { } | }", statements),
            ("void f() { x = y.map(v => { | }); }", statements),
            ("struct A { void f() { | } }", statements),
            ("extend A : B { void f() { | } }", statements),
            ("void f() { switch (a) { case B.C: | } }", statements),
            ("void f() { switch (a) { case B.C { | } } }", statements),
            (
                "void f() { select { case a.b() is some c { | } } }",
                statements,
            ),
            ("void f() { u8[2] a = { 1, 2 };\n| }", statements),
            // An `else`, and the `if` after it.
            ("void f() { if (a) { } | }", after_if),
            ("void f() { if (a) { } else if (b) { } | }", after_if),
            ("void f() { if (a) { } else { } | }", statements),
            ("void f() { if (a) { } else | }", "if"),
            // A `case`.
            ("void f() { switch (a) { | } }", "case default"),
            (
                "void f() { switch (g(x => { h(); })) { | } }",
                "case default",
            ),
            (
                "void f() { switch (a) { case 1: g();\n| } }",
                "case default",
            ),
            ("void f() { select { | } }", "case default"),
            (
                "void f() { select { case a.b() { } | } }",
                "case default else",
            ),
            // Not where a structure starts.
            ("struct A { | }", ""),
            ("enum A { | }", ""),
            ("interface A { | }", ""),
            ("extend A : B { | }", ""),
            ("void f() { A a = { | }; }", ""),
            ("void f() { A[2] a = { { | } }; }", ""),
            ("void f() { g(|", ""),
            ("void f() { x = |", ""),
            ("void f() { a.| }", ""),
            ("void f() { return | }", ""),
            ("void f() { a\n| }", ""),
            ("struct A : | { }", ""),
            // The structure is already written.
            ("void f() { | (a) { } }", ""),
            ("| A { }", ""),
        ] {
            assert_eq!(offered(text), want, "{text}");
        }
    }

    /// Each structure, with something in its body, is a program that parses
    /// and that `grizzly fmt` leaves as it is.
    #[test]
    fn a_structure_is_right_and_in_the_style_of_fmt() {
        let filled = |snippet: &str, body: &str, indent: &str| {
            let mut text = snippet.replace("$0", body);
            while let Some(at) = text.find("${") {
                let end = at + text[at..].find('}').unwrap();
                let name = text[at..end].split_once(':').unwrap().1.to_string();
                text.replace_range(at..=end, &name);
            }
            let text = text.replace('\t', "    ");
            let lines = text.lines().map(|l| format!("{indent}{l}\n"));
            lines.collect::<String>()
        };
        let block = |s: &str| format!("void f() {{\n{s}}}\n");
        let mut all = Vec::new();
        for s in STATEMENTS {
            let body = if s.0 == "switch" {
                "default: g();"
            } else {
                "g();"
            };
            all.push(block(&filled(s.2, body, "    ")));
        }
        let (then, other) = (filled(IF.2, "g();", "    "), filled(ELSE.2, "g();", "    "));
        all.push(block(&format!(
            "{} {}",
            then.trim_end(),
            other.trim_start()
        )));
        for (word, cases) in [("switch (a)", CASES), ("select", SELECT_CASES)] {
            for s in cases {
                let case = filled(s.2, "g();", "        ");
                all.push(block(&format!("    {word} {{\n{case}    }}\n")));
            }
        }
        for s in [DECLARATIONS, PRIVATE, &[MAIN]].concat() {
            let body = match s.0 {
                "struct" => "u32 a;",
                "enum" => "A,",
                "interface" => "void g();",
                "extend" => "void g() {\n\t}",
                "type" => "",
                _ => "g();",
            };
            all.push(filled(s.2, body, ""));
        }
        for text in all {
            match crate::fmt::format(FileId(0), &text) {
                Ok(new) => assert_eq!(new, text),
                Err(e) => panic!("{text}\n{:?}", e.list),
            }
        }
    }
}
