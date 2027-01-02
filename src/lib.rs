//! The Grizzly compiler: reads `.grz` files, checks them in four phases and
//! emits C11 that an existing C compiler turns into an executable.

// They panic when a pipe is closed: the command writes through `out`.
#![deny(clippy::print_stdout, clippy::print_stderr)]

// First: its macros are used by the modules below.
#[macro_use]
pub mod out;

pub mod absent;
pub mod ast;
pub mod boards;
pub mod borrow;
pub mod bounds;
pub mod cache;
pub mod chain;
pub mod changes;
pub mod cheader;
pub mod check;
pub mod complete;
pub mod csources;
pub mod cursor;
pub mod deps;
pub mod depth;
pub mod diag;
pub mod doc;
pub mod docs;
pub mod driver;
pub mod emit;
pub mod evaluate;
pub mod explain;
pub mod fields;
pub mod fix;
pub mod fmt;
pub mod fuzz;
pub mod git;
pub mod ifaces;
pub mod json;
pub mod lexer;
pub mod library;
pub mod library_c;
pub mod locks;
pub mod lsp;
pub mod manage;
pub mod markdown;
pub mod modules;
pub mod names;
pub mod parser;
pub mod patterns;
pub mod pools;
pub mod project;
pub mod restrict;
pub mod room;
pub mod sha256;
pub mod signed;
pub mod sigs;
pub mod span;
pub mod stacks;
pub mod target;
pub mod tast;
pub mod temps;
pub mod toml;
pub mod toolchain;
pub mod traps;
pub mod types;
pub mod uses;
pub mod waits;
pub mod watch;
pub mod wild;
