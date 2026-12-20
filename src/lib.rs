//! The Grizzly compiler: reads `.grz` files, checks them in four phases and
//! emits C11 that an existing C compiler turns into an executable.

pub mod ast;
pub mod borrow;
pub mod bounds;
pub mod cache;
pub mod check;
pub mod deps;
pub mod diag;
pub mod doc;
pub mod docs;
pub mod driver;
pub mod emit;
pub mod explain;
pub mod fields;
pub mod fix;
pub mod fmt;
pub mod git;
pub mod ifaces;
pub mod json;
pub mod lexer;
pub mod lsp;
pub mod manage;
pub mod markdown;
pub mod modules;
pub mod names;
pub mod parser;
pub mod patterns;
pub mod project;
pub mod sha256;
pub mod sigs;
pub mod span;
pub mod tast;
pub mod toml;
pub mod traps;
pub mod types;
pub mod watch;
