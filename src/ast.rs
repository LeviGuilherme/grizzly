//! The untyped syntax tree that the parser produces, one per module.

use crate::span::Span;

#[derive(Debug, Clone)]
pub struct Module {
    pub imports: Vec<Import>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone)]
pub struct Import {
    pub path: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Item {
    Fn(FnDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Const(ConstDecl),
    Range(RangeDecl),
}

/// `type Name = <integer type> in lo..hi;` (Chapter 12): an integer that only
/// holds `lo` up to, not including, `hi`.
#[derive(Debug, Clone)]
pub struct RangeDecl {
    pub is_pub: bool,
    pub name: String,
    pub name_span: Span,
    pub base: TypeExpr,
    pub lo: Expr,
    pub hi: Expr,
}

/// `enum Name : repr { variants, functions }` (Chapter 10).
#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub is_pub: bool,
    pub name: String,
    pub name_span: Span,
    /// The integer type after `:`, when the numbers matter.
    pub repr: Option<TypeExpr>,
    pub variants: Vec<VariantDecl>,
    /// The functions written inside the enum, after the variants.
    pub fns: Vec<FnDecl>,
}

#[derive(Debug, Clone)]
pub struct VariantDecl {
    pub name: String,
    pub span: Span,
    /// The data the variant carries, as `(type name, ...)`.
    pub fields: Vec<FieldDecl>,
    /// `= value`, for an enum with a representation.
    pub value: Option<Expr>,
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub is_pub: bool,
    pub ret: TypeExpr,
    pub name: String,
    pub name_span: Span,
    pub params: Vec<Param>,
    /// `where` conditions, joined with `&&` or written apart with `,`
    /// (Chapter 12).
    pub contract: Vec<Expr>,
    pub body: Block,
    /// The attributes written before the function, as `@test` (Appendix D).
    pub attrs: Vec<Attr>,
}

/// An attribute, `@name` or `@name(arguments)`, on the lines before an item.
#[derive(Debug, Clone)]
pub struct Attr {
    pub name: String,
    /// The argument when it is one name, as `bounds` in `@trap(bounds)`.
    pub arg: Option<(String, Span)>,
    /// Whether it was written with parentheses at all.
    pub has_args: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub mode: ParamMode,
    /// Written with `const` before the type, as in `const u8[] data`.
    pub is_const: bool,
    pub ty: TypeExpr,
    pub name: String,
    pub span: Span,
}

/// How a parameter receives its argument (Chapter 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamMode {
    /// A copy, or the ownership of a resource.
    Value,
    /// `ref T`: the caller's variable, lent for reading and writing.
    Ref,
    /// `const ref T`: the caller's value, lent for reading.
    ConstRef,
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub is_pub: bool,
    pub name: String,
    pub name_span: Span,
    pub fields: Vec<FieldDecl>,
    /// The functions written inside the struct, after the fields.
    pub fns: Vec<FnDecl>,
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub is_pub: bool,
    pub ty: TypeExpr,
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ConstDecl {
    pub is_pub: bool,
    pub ty: TypeExpr,
    pub name: String,
    pub name_span: Span,
    pub value: Expr,
}

#[derive(Debug, Clone)]
pub enum TypeKind {
    Void,
    /// A type name, optionally qualified by a module: `u8`, `Point`, `vec.Vec2`.
    Named(Option<String>, String),
    Array(Box<TypeExpr>, u64),
    /// `T[]`: a slice.
    Slice(Box<TypeExpr>),
    /// `T?`: a `T` or `none`.
    Opt(Box<TypeExpr>),
    /// `T!E`: a `T`, or an error `E`.
    Res(Box<TypeExpr>, Box<TypeExpr>),
}

#[derive(Debug, Clone)]
pub struct TypeExpr {
    pub kind: TypeKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    /// `T x = e;`, `auto x = e;` or `const T X = e;`. `ty` is `None` for `auto`.
    Let {
        ty: Option<TypeExpr>,
        is_const: bool,
        name: String,
        name_span: Span,
        init: Option<Expr>,
        /// `else`, after a value that is an optional.
        els: Option<OrElse>,
        span: Span,
    },
    Assign {
        target: Expr,
        op: Option<BinOp>,
        value: Expr,
        els: Option<OrElse>,
        span: Span,
    },
    Expr(Expr),
    If {
        cond: Expr,
        then: Block,
        els: Option<Box<Stmt>>,
        span: Span,
    },
    While {
        cond: Expr,
        body: Block,
        span: Span,
    },
    For {
        var: String,
        var_span: Span,
        rev: bool,
        start: Expr,
        end: Expr,
        step: Option<Expr>,
        body: Block,
        span: Span,
    },
    /// `for (x in a)`, over the elements of an array or slice.
    ForEach {
        var: String,
        var_span: Span,
        iter: Expr,
        body: Block,
        span: Span,
    },
    /// `_ = e;`: evaluates `e` and discards its value.
    Discard(Expr, Span),
    Break(Span),
    Continue(Span),
    Return(Option<Expr>, Span),
    /// `defer stmt`: runs when the enclosing block ends, by any way out.
    Defer(Box<Stmt>, Span),
    Block(Block),
    /// `switch (e) { case ...: ... default: ... }`.
    Switch {
        scrutinee: Expr,
        cases: Vec<Case>,
        span: Span,
    },
}

/// What `else` gives when the value before it is missing (Chapter 10).
#[derive(Debug, Clone)]
pub enum OrElse {
    /// `else value`.
    Value(Expr),
    /// `else { ... }`, which must leave with `return`, `break` or `continue`.
    Block(Block),
}

/// One `case` of a `switch`, or its `default` (no patterns).
#[derive(Debug, Clone)]
pub struct Case {
    pub patterns: Vec<Pattern>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Pattern {
    pub kind: PatKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum PatKind {
    /// `_`: any value.
    Wild,
    /// A name: any value, kept in a new variable.
    Bind(String),
    /// A fixed integer or character.
    Int(i128),
    /// A fixed text.
    Str(Vec<u8>),
    /// `Type.Variant`, with the patterns of its data when written.
    Variant(Vec<String>, Option<Vec<Pattern>>),
    /// `some p` (`some` alone matches any value).
    Some(Option<Box<Pattern>>),
    /// `none`.
    None,
    /// `ok p`: the value of a `T!E` that succeeded.
    Ok(Box<Pattern>),
    /// `err p`: the error of a `T!E`.
    Err(Box<Pattern>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Shl,
    Shr,
    BitAnd,
    BitOr,
    BitXor,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Shl => "<<",
            BinOp::Shr => ">>",
            BinOp::BitAnd => "&",
            BinOp::BitOr => "|",
            BinOp::BitXor => "^",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "&&",
            BinOp::Or => "||",
        }
    }

    pub fn is_arith(self) -> bool {
        matches!(
            self,
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem
        )
    }

    pub fn is_bitwise(self) -> bool {
        matches!(
            self,
            BinOp::Shl | BinOp::Shr | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor
        )
    }

    pub fn is_shift(self) -> bool {
        matches!(self, BinOp::Shl | BinOp::Shr)
    }

    pub fn is_comparison(self) -> bool {
        matches!(
            self,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
        )
    }

    pub fn is_logic(self) -> bool {
        matches!(self, BinOp::And | BinOp::Or)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    BitNot,
}

/// How the arithmetic operators written inside an expression behave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithMode {
    Checked,
    Wrap,
    Sat,
    /// `checked(e)`: an overflow makes the whole expression `none`.
    Report,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
    /// Written between parentheses, which allows operator mixes (FR-064, FR-066).
    pub paren: bool,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Int(u128),
    Float(f64),
    Bool(bool),
    Char(u8),
    Str(Vec<u8>),
    Name(String),
    Field(Box<Expr>, String, Span),
    Index(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>, Span),
    /// `wrap(e)` and `sat(e)`.
    Mode(ArithMode, Box<Expr>),
    InitList(Vec<InitItem>),
    /// `&e`: an argument the callee changes, or a slice that changes its elements.
    Borrow(Box<Expr>),
    /// `a[lo..hi]`.
    Slice(Box<Expr>, Box<Expr>, Box<Expr>),
    /// `.name = e`, an argument given by name.
    NamedArg(String, Span, Box<Expr>),
    /// `e is pattern`.
    Is(Box<Expr>, Box<Pattern>),
    /// `none`, the empty optional.
    None,
    /// `try e`: every error union in `e` is unwrapped, and an error leaves.
    Try(Box<Expr>),
    /// Stands in for an expression that failed to parse.
    Error,
}

#[derive(Debug, Clone)]
pub enum InitItem {
    Positional(Expr),
    Named(String, Span, Expr),
}
