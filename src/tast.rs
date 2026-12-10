//! The typed tree that phase 3 produces and phase 4 reads. Every type decision
//! is already made here; emission only translates.

use crate::ast::{ArithMode, BinOp, UnOp};
use crate::span::Span;
use crate::types::{IntTy, StructId, Ty};

pub type LocalId = usize;

#[derive(Debug, Clone)]
pub struct Local {
    pub name: String,
    pub ty: Ty,
    /// Constants and loop variables cannot be assigned.
    pub mutable: bool,
    pub c_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvKind {
    /// `T(e)`: trap `convert` when the value does not fit.
    Checked,
    /// `T.wrap(e)`: keep the low bits.
    Wrap,
    /// `T.sat(e)`: stop at the type's limit.
    Sat,
}

#[derive(Debug, Clone)]
pub enum FmtPart {
    Text(Vec<u8>),
    Value(TExpr),
}

#[derive(Debug, Clone)]
pub struct TExpr {
    pub kind: TExprKind,
    pub ty: Ty,
    pub span: Span,
    /// The value when it is known at compile time (literals, constants and
    /// operators over them).
    pub cval: Option<i128>,
}

#[derive(Debug, Clone)]
pub enum TExprKind {
    Int(i128),
    Float(f64),
    Bool(bool),
    Local(LocalId),
    Call(usize, Vec<TExpr>),
    Field(Box<TExpr>, usize),
    Index(Box<TExpr>, Box<TExpr>, u64),
    Unary(UnOp, Box<TExpr>, ArithMode),
    Binary(BinOp, Box<TExpr>, Box<TExpr>, ArithMode),
    /// Implicit widening between integer types.
    Widen(Box<TExpr>),
    Convert(ConvKind, Box<TExpr>),
    InitStruct(StructId, Vec<(usize, TExpr)>),
    InitArray(Vec<TExpr>),
    /// `{}`: every byte zero.
    Zero,
    Print {
        newline: bool,
        parts: Vec<FmtPart>,
    },
    Ask(IntTy, Vec<u8>),
    Error,
}

#[derive(Debug, Clone)]
pub enum TStmt {
    Let(LocalId, TExpr, Span),
    /// `place = value` or `place op= value`.
    Assign(TExpr, Option<(BinOp, ArithMode)>, TExpr, Span),
    Expr(TExpr, Span),
    If(TExpr, Vec<TStmt>, Vec<TStmt>, Span),
    While(TExpr, Vec<TStmt>, Span),
    For {
        var: LocalId,
        ty: IntTy,
        rev: bool,
        start: TExpr,
        end: TExpr,
        step: u64,
        body: Vec<TStmt>,
        span: Span,
    },
    Break(Span),
    Continue(Span),
    Return(Option<TExpr>, Span),
    Block(Vec<TStmt>, Span),
}

#[derive(Debug, Clone)]
pub struct TFn {
    pub id: usize,
    pub locals: Vec<Local>,
    pub params: Vec<LocalId>,
    pub body: Vec<TStmt>,
}
