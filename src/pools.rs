//! Pools (Chapter 24). `pool Tasks : Task[16];` is written, before anything
//! is checked, as the struct `Tasks`, its handle `Tasks.Id`, its error
//! `Tasks.Error` and the iterator of its handles, all from the text of
//! `src/std/pool.grz`. The rest of the compiler sees them as the types of the
//! module, and only the pool itself is new: the one value of the struct
//! `Tasks`, which the functions reach by its name.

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

/// The types of a pool, as items of the module that declares it.
pub fn types(pool: &ast::PoolDecl, text: &[Token], diags: &mut Diags) -> Vec<ast::Item> {
    let mut out: Vec<Token> = Vec::with_capacity(text.len());
    for t in text {
        let name = match &t.tok {
            Tok::Ident(n) => n.as_str(),
            _ => {
                out.push(t.clone());
                continue;
            }
        };
        let own = |n: String| Token {
            tok: Tok::Ident(n),
            span: t.span,
        };
        match name {
            "Value" => out.extend(pool.value.iter().cloned()),
            "CAP" => out.extend(pool.len.iter().cloned()),
            "Pool" => out.push(own(pool.name.clone())),
            "PoolId" => out.push(own(format!("{}.Id", pool.name))),
            "PoolIds" => out.push(own(format!("{}.Ids", pool.name))),
            "PoolError" => out.push(own(format!("{}.Error", pool.name))),
            n => match n.strip_prefix(HIDDEN) {
                Some(rest) => out.push(own(format!("#{rest}"))),
                None => out.push(t.clone()),
            },
        }
    }
    let mut module = parse(out, diags);
    for item in &mut module.items {
        match item {
            ast::Item::Struct(s) => {
                s.is_pub = pool.is_pub;
                s.name_span = pool.name_span;
            }
            ast::Item::Enum(e) => {
                e.is_pub = pool.is_pub;
                e.name_span = pool.name_span;
            }
            _ => {}
        }
    }
    module.items
}

/// The items of a module that its file has, without the types of its pools.
pub fn written(m: &ast::Module) -> impl Iterator<Item = &ast::Item> {
    let pools: Vec<Span> = m
        .items
        .iter()
        .filter_map(|i| match i {
            ast::Item::Pool(p) => Some(p.name_span),
            _ => None,
        })
        .collect();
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
        .flat_map(|m| &m.items)
        .filter_map(|i| match i {
            ast::Item::Pool(p) => {
                let (first, last) = (p.value.first()?, p.value.last()?);
                Some(first.span.to(last.span))
            }
            _ => None,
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
        let made = types(pool, &text(FileId(1)), &mut diags);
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
