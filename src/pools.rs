//! Pools (Chapter 24). `pool Tasks : Task[16];` is written, before anything
//! is checked, as the struct `Tasks`, its handle `Tasks.Id`, its error
//! `Tasks.Error` and the iterator of its handles, all from the text of
//! `src/std/pool.grz`. The rest of the compiler sees them as the types of the
//! module, and only the pool itself is new: the one value of the struct
//! `Tasks`, which the functions reach by its name.
//!
//! A pool inside a struct is written the same way, with the name of the
//! struct before its own, as in `Document.Nodes`. There is one for each value
//! of the struct, in a field of it, so it is a value like any other.

use crate::ast;
use crate::diag::Diags;
use crate::lexer::{lex, Tok, Token};
use crate::parser::parse;
use crate::span::{FileId, Span};

/// The file whose text the types of a pool are written from.
pub const FILE: &str = "std/pool.grz";
pub const TEXT: &str = include_str!("std/pool.grz");

/// The fields of a pool and the functions behind `edit`, `ids` and `clear`,
/// with names no program can write.
pub const VALUES: &str = "#values";
pub const USES: &str = "#uses";
pub const FRESH: &str = "#fresh";
pub const BITS: &str = "#bits";
pub const EDIT: &str = "#edit";
pub const IDS: &str = "#ids";
pub const CLEAR: &str = "#clear";
/// The number of a pool of a struct, in the pool and in its handles, the
/// allocator it keeps, and the function that ends it.
pub const NUMBER: &str = "#pool";
pub const ALLOC: &str = "#alloc";
pub const END: &str = "#end";
/// The name `std.mem` has in a module with a pool that asks for memory.
pub const MEM: &str = "#mem";

/// The most places a pool of a fixed length has.
pub const PLACES: u64 = 65_536;

/// The start of the names of the text that become the ones above.
const HIDDEN: &str = "hid_";

/// The operations that need a function of another name, by the name the
/// program calls.
pub fn hidden_fn(name: &str) -> Option<&'static str> {
    match name {
        "edit" => Some(EDIT),
        "ids" => Some(IDS),
        "clear" => Some(CLEAR),
        _ => None,
    }
}

/// The text of the types of a pool, as tokens.
pub fn text(file: FileId) -> Vec<Token> {
    let mut quiet = Diags::default();
    let tokens = lex(file, TEXT, &mut quiet);
    debug_assert!(quiet.is_empty());
    tokens
}

/// Whether a name is one of the types of a pool.
pub fn is_type(name: &str) -> bool {
    matches!(name, "Id" | "Ids" | "Error")
}

/// What a pool is, for the text above.
struct Kind {
    /// The name of its struct, with the one of the struct it is in.
    name: String,
    inner: bool,
    /// The allocator is a field of the struct the pool is in.
    lent: bool,
}

impl Kind {
    fn of(pool: &ast::PoolDecl, owner: Option<&ast::StructDecl>) -> Kind {
        let field = match &pool.size {
            ast::PoolSize::Grows(alloc) => match alloc.as_slice() {
                [Token {
                    tok: Tok::Ident(n), ..
                }] => Some(n),
                _ => None,
            },
            ast::PoolSize::Fixed(_) => None,
        };
        let has = |s: &ast::StructDecl| s.fields.iter().any(|f| Some(&f.name) == field);
        Kind {
            name: match owner {
                Some(s) => format!("{}.{}", s.name, pool.name),
                None => pool.name.clone(),
            },
            inner: owner.is_some(),
            lent: owner.is_some_and(has),
        }
    }

    /// Whether a part of the text with this attribute is in the pool.
    fn has(&self, pool: &ast::PoolDecl, attr: &str) -> bool {
        let grows = matches!(pool.size, ast::PoolSize::Grows(_));
        match attr {
            "fixed" => !grows,
            "grows" => grows,
            "module" => !self.inner,
            "inner" => self.inner,
            "tight" => !grows && !self.inner,
            "wide" => grows || self.inner,
            "lent" => self.lent,
            _ => true,
        }
    }
}

/// The field of its struct that gives the memory of a pool, when it is one.
pub fn lender<'a>(pool: &'a ast::PoolDecl, owner: &ast::StructDecl) -> Option<&'a str> {
    match &pool.size {
        ast::PoolSize::Grows(alloc) if Kind::of(pool, Some(owner)).lent => match &alloc[0].tok {
            Tok::Ident(n) => Some(n),
            _ => None,
        },
        _ => None,
    }
}

/// The types of a pool, as items of the module that declares it, alone or
/// inside the struct `owner`.
pub fn types(
    pool: &ast::PoolDecl,
    owner: Option<&ast::StructDecl>,
    text: &[Token],
    diags: &mut Diags,
) -> Vec<ast::Item> {
    let kind = Kind::of(pool, owner);
    let tight = kind.has(pool, "tight");
    let mut out: Vec<Token> = Vec::with_capacity(text.len());
    for t in text {
        let name = match &t.tok {
            Tok::Ident(n) => n.as_str(),
            _ => {
                out.push(t.clone());
                continue;
            }
        };
        let made = |tok: Tok| Token { tok, span: t.span };
        let own = |n: &str| made(Tok::Ident(n.into()));
        let number = |n: u128| made(Tok::Int(n));
        match name {
            "Value" => out.extend(value(pool, owner)),
            "CAP" => {
                if let ast::PoolSize::Fixed(len) = &pool.size {
                    out.extend(len.iter().cloned());
                }
            }
            "ALLOC" if kind.lent => out.extend([own("all"), made(Tok::Dot), own(ALLOC)]),
            "ALLOC" => {
                match &pool.size {
                    ast::PoolSize::Grows(alloc) => out.extend(alloc.iter().cloned()),
                    // In what a fixed pool leaves out.
                    ast::PoolSize::Fixed(_) => out.push(made(Tok::None)),
                }
            }
            "FAILURE" if kind.has(pool, "fixed") => out.push(own("Full")),
            "FAILURE" => out.push(own("OutOfMemory")),
            "PLACE_BITS" => out.push(number(if tight { 16 } else { 32 })),
            "PLACE_MASK" => out.push(number(if tight { 0xffff } else { 0xffff_ffff })),
            // The number of the pool, given to a function that has it from
            // the pool, that has it from its caller, or that receives it.
            "HERE" | "NUMBER" | "GIVEN" if !kind.inner => {}
            "HERE" => out.extend([own("all"), made(Tok::Dot), own(NUMBER), made(Tok::Comma)]),
            "NUMBER" => out.extend([own("number"), made(Tok::Comma)]),
            "GIVEN" => out.extend([own("u64"), own("number"), made(Tok::Comma)]),
            "Pool" => out.push(own(&kind.name)),
            "PoolId" => out.push(own(&format!("{}.Id", kind.name))),
            "PoolIds" => out.push(own(&format!("{}.Ids", kind.name))),
            "PoolError" => out.push(own(&format!("{}.Error", kind.name))),
            n => match n.strip_prefix(HIDDEN) {
                Some(rest) => out.push(own(&format!("#{rest}"))),
                None => out.push(t.clone()),
            },
        }
    }
    let mut module = parse(out, diags);
    let in_it = |attrs: &mut Vec<ast::Attr>| {
        let all = std::mem::take(attrs);
        all.iter().all(|a| kind.has(pool, &a.name))
    };
    let is_pub = owner.map_or(pool.is_pub, |s| s.is_pub);
    for item in &mut module.items {
        match item {
            ast::Item::Struct(s) => {
                s.is_pub = is_pub;
                s.is_ref |= kind.lent;
                s.name_span = pool.name_span;
                s.fields.retain_mut(|f| in_it(&mut f.attrs));
                s.fns.retain_mut(|f| in_it(&mut f.attrs));
            }
            ast::Item::Enum(e) => {
                e.is_pub = is_pub;
                e.name_span = pool.name_span;
            }
            _ => {}
        }
    }
    module.items
}

/// The type of the values of a pool. Inside a struct, `Nodes.Id` is the
/// handle of another of its pools.
fn value(pool: &ast::PoolDecl, owner: Option<&ast::StructDecl>) -> Vec<Token> {
    let mut out = Vec::new();
    for (k, t) in pool.value.iter().enumerate() {
        let after = |n: usize| pool.value.get(k + n).map(|t| &t.tok);
        let of_type = matches!((after(1), after(2)),
            (Some(Tok::Dot), Some(Tok::Ident(n))) if is_type(n));
        let first = k == 0 || pool.value[k - 1].tok != Tok::Dot;
        if let (Some(s), Tok::Ident(n), true) = (owner, &t.tok, first && of_type) {
            if s.pools.iter().any(|p| p.name == *n) {
                let name = |tok| Token { tok, span: t.span };
                out.extend([name(Tok::Ident(s.name.clone())), name(Tok::Dot)]);
            }
        }
        out.push(t.clone());
    }
    out
}

/// The import that gives the text of a pool the functions of `std.mem`.
pub fn import(span: Span) -> ast::Import {
    ast::Import {
        c: None,
        path: vec!["std".into(), "mem".into()],
        alias: Some((MEM.into(), span)),
        names: Vec::new(),
        span,
    }
}

/// Every pool of a module, alone or in a struct.
fn all(m: &ast::Module) -> impl Iterator<Item = &ast::PoolDecl> {
    m.items.iter().flat_map(|i| match i {
        ast::Item::Pool(p) => std::slice::from_ref(p),
        ast::Item::Struct(s) => s.pools.as_slice(),
        _ => &[],
    })
}

/// The items of a module that its file has, without the types of its pools.
pub fn written(m: &ast::Module) -> impl Iterator<Item = &ast::Item> {
    let pools: Vec<Span> = all(m).map(|p| p.name_span).collect();
    m.items.iter().filter(move |i| match i {
        ast::Item::Struct(s) => !pools.contains(&s.name_span),
        ast::Item::Enum(e) => !pools.contains(&e.name_span),
        _ => true,
    })
}

/// The type of the values of each pool of a module, with its length.
pub fn value_types(m: &ast::Module) -> impl Iterator<Item = &ast::TypeExpr> {
    m.items.iter().filter_map(|i| match i {
        ast::Item::Struct(s) => {
            let values = s.fields.iter().find(|f| f.name == VALUES)?;
            Some(&values.ty)
        }
        _ => None,
    })
}

/// The type of the values of each pool of some modules, where it is written.
pub fn values<'a>(modules: impl Iterator<Item = &'a ast::Module>) -> Vec<Span> {
    modules
        .flat_map(all)
        .filter_map(|p| {
            let (first, last) = (p.value.first()?, p.value.last()?);
            Some(first.span.to(last.span))
        })
        .collect()
}

/// Whether an attribute of a struct is one of the text above.
pub fn has_attr(s: &ast::StructDecl, name: &str, file: Option<FileId>) -> bool {
    s.attrs
        .iter()
        .any(|a| a.name == name && Some(a.span.file) == file)
}

/// The struct of a pool of a module, and whether its code is at `span`.
pub fn is_text(span: Span, file: Option<FileId>) -> bool {
    Some(span.file) == file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_of_a_pool_has_no_error() {
        let mut diags = Diags::default();
        let tokens = lex(FileId(0), "pool Tasks : u32[4];", &mut diags);
        let items = parse(tokens, &mut diags).items;
        let [ast::Item::Pool(pool)] = items.as_slice() else {
            panic!("not one pool");
        };
        let made = types(pool, None, &text(FileId(1)), &mut diags);
        assert!(diags.is_empty());
        let names: Vec<&str> = made
            .iter()
            .filter_map(|i| match i {
                ast::Item::Struct(s) => Some(s.name.as_str()),
                ast::Item::Enum(e) => Some(e.name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(names, ["Tasks.Error", "Tasks.Id", "Tasks.Ids", "Tasks"]);
    }
}
