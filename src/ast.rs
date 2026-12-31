//! The untyped syntax tree that the parser produces, one per module.

use crate::lexer::Token;
use crate::span::Span;

#[derive(Debug, Clone)]
pub struct Module {
    pub imports: Vec<Import>,
    pub items: Vec<Item>,
    /// Other names of types, which only the library and the modules made of
    /// a header of C have.
    pub aliases: Vec<Alias>,
    pub unsafes: Unsafes,
}

/// `pub type int = i32;`
#[derive(Debug, Clone)]
pub struct Alias {
    pub name: String,
    pub name_span: Span,
    pub ty: TypeExpr,
}

/// Every `unsafe` of a file (Chapter 30). The word changes nothing of the
/// expression it signs, so it is not a part of the tree.
#[derive(Debug, Clone, Default)]
pub struct Unsafes {
    /// The word, and the expression after it.
    pub signed: Vec<(Span, Span)>,
    /// The word before a function, and the name of the function.
    pub fns: Vec<(Span, Span)>,
    /// The closures: a signature outside one does not reach its body.
    pub closures: Vec<Span>,
}

#[derive(Debug, Clone)]
pub struct Import {
    /// Of a header, the name after `as`.
    pub path: Vec<String>,
    /// The file of `import c "crc.h" as crc;` (Chapter 30).
    pub c: Option<(String, Span)>,
    /// The name given after `as`, as `words` in `import util.text as words;`
    /// (Chapter 14).
    pub alias: Option<(String, Span)>,
    /// The items brought by name, as `Queue` in `import queue: Queue;`
    /// (Chapter 13).
    pub names: Vec<(String, Span)>,
    pub span: Span,
}

impl Import {
    /// The name the module is reached by: the one after `as`, or the last
    /// name of the path.
    pub fn name(&self) -> &str {
        match &self.alias {
            Some((a, _)) => a,
            None => self.path.last().map_or("", String::as_str),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Item {
    Fn(FnDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Const(ConstDecl),
    Range(RangeDecl),
    Interface(InterfaceDecl),
    Extend(ExtendDecl),
    /// The declaration itself: the types it makes come after it, as items
    /// of the same module (`src/pools.rs`).
    Pool(PoolDecl),
    /// `assert(condition);`: what has to be true while compiling (Chapter 32).
    Assert(Expr),
}

/// `pool Name : T[N];` (Chapter 24). The type and the length are kept as
/// written, for the text of `src/std/pool.grz`.
#[derive(Debug, Clone)]
pub struct PoolDecl {
    pub is_pub: bool,
    pub name: String,
    pub name_span: Span,
    pub value: Vec<Token>,
    pub size: PoolSize,
    pub span: Span,
}

/// How many values a pool may have.
#[derive(Debug, Clone)]
pub enum PoolSize {
    /// The number between the brackets.
    Fixed(Vec<Token>),
    /// As many as fit in the memory the allocator after `in` gives: a
    /// constant, or a field of the struct the pool is in.
    Grows(Vec<Token>),
}

/// `interface Name { functions }` (Chapter 18): the functions a type needs,
/// with `Self` for the type. A function with a body is given to every type.
#[derive(Debug, Clone)]
pub struct InterfaceDecl {
    pub is_pub: bool,
    pub name: String,
    pub name_span: Span,
    /// The parameters between `<` and `>`, as `T` in `Iterator<T>`
    /// (Chapter 22).
    pub generics: Vec<GenericParam>,
    pub fns: Vec<FnDecl>,
    /// For each function: written without a body, so every type needs it.
    pub required: Vec<bool>,
}

/// `extend Type : Interface { functions }` (Chapter 18): an interface given
/// to a type that already exists, in the module of the type or of the
/// interface.
#[derive(Debug, Clone)]
pub struct ExtendDecl {
    pub ty: TypeExpr,
    pub iface: IfaceDecl,
    pub fns: Vec<FnDecl>,
    pub span: Span,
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
    /// `unsafe` before the result: who calls it signs the call (Chapter 30).
    pub is_unsafe: bool,
    pub ret: TypeExpr,
    pub name: String,
    pub name_span: Span,
    /// The parameters between `<` and `>` after the name (Chapter 18).
    pub generics: Vec<GenericParam>,
    /// The `where T: I` conditions on its type parameters (Chapter 17).
    pub bounds: Vec<Bound>,
    pub params: Vec<Param>,
    /// `where` conditions, joined with `&&` or written apart with `,`
    /// (Chapter 12).
    pub contract: Vec<Expr>,
    pub body: Block,
    /// The attributes written before the function, as `@test` (Appendix D).
    pub attrs: Vec<Attr>,
    /// `from(...)` after the parameters: where the references of the
    /// result come from, and what the function stores in a parameter
    /// (Chapter 18).
    pub from: Option<Origins>,
    /// For a function made a template by the loader: what it was written in.
    pub owner: Option<Owner>,
}

/// Where a function that the loader made a template was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    /// With a body, in the interface of this name: `Self` is its first
    /// parameter, and those of the interface follow.
    Given(String),
    /// A method with parameters of its own, in the struct or the enum of this
    /// name and this number of parameters, which come first.
    Method(String, usize),
}

/// A parameter, or a field reached from it, named in `from`: `text`,
/// `it.rest`.
#[derive(Debug, Clone)]
pub struct FromPath {
    pub parts: Vec<String>,
    pub span: Span,
}

/// `from(a, b)`, `from(it.rest)` and `from(dest: origin)`.
#[derive(Debug, Clone)]
pub struct Origins {
    /// The places the result may refer to.
    pub result: Vec<FromPath>,
    /// The references a call may store: `dest` may hold `origin`.
    pub stores: Vec<(FromPath, FromPath)>,
    pub span: Span,
}

/// An attribute, `@name` or `@name(arguments)`, on the lines before an item.
#[derive(Debug, Clone)]
pub struct Attr {
    pub name: String,
    /// The argument when it is one name, as `bounds` in `@trap(bounds)`.
    pub arg: Option<(String, Span)>,
    /// The argument when it is one number, as in `@at(0x14)`.
    pub number: Option<(u128, Span)>,
    /// The arguments when they are numbers separated by commas, as in
    /// `@bits(16, 10)`.
    pub numbers: Vec<(u128, Span)>,
    /// The argument when it is one text, as in `@named("temp_c")`.
    pub text: Option<String>,
    /// The arguments when they are names separated by commas, as
    /// `data, count` in `@sequence(data, count)`. A name of another module
    /// has its module, `sched.Tasks`.
    pub names: Vec<(String, Span)>,
    /// Whether it was written with parentheses at all.
    pub has_args: bool,
    /// The argument of `@after`, a condition over the parameters.
    pub cond: Option<Box<Expr>>,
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
    /// Where `const ref` is written, for the fix of `E0505`.
    pub mode_span: Option<Span>,
}

pub use crate::types::ParamMode;

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub is_pub: bool,
    /// `pub ref struct`: a public struct that holds references (Chapter 14).
    pub is_ref: bool,
    pub name: String,
    pub name_span: Span,
    /// The parameters between `<` and `>` after the name (Chapter 17).
    pub generics: Vec<GenericParam>,
    /// The interfaces after `:`, as `Zero` in `struct Ring : Zero`, with the
    /// condition of `if T: I` when there is one (Chapter 18).
    pub ifaces: Vec<IfaceDecl>,
    /// The `where` conditions on the parameters: on values, as `N > 0`.
    pub conds: Vec<Expr>,
    /// The `where T: I` conditions on its type parameters.
    pub bounds: Vec<Bound>,
    pub fields: Vec<FieldDecl>,
    /// The pools declared inside the struct, one for each value of it. Each
    /// one is a field too, of the type `Struct.Pool`.
    pub pools: Vec<PoolDecl>,
    /// The functions written inside the struct, after the fields.
    pub fns: Vec<FnDecl>,
    /// The attributes written before it; only the standard library has
    /// any (`@sequence`).
    pub attrs: Vec<Attr>,
}

/// A parameter of a template: a type, `T`, or a value, `usize N`.
#[derive(Debug, Clone)]
pub struct GenericParam {
    pub name: String,
    pub span: Span,
    /// The type of a value parameter; `None` for a type parameter.
    pub value_ty: Option<TypeExpr>,
    /// `T: Eq + Show`, written in the list.
    pub bounds: Vec<BoundTy>,
}

/// What a type parameter must be: an interface, `Show` or `Iterator<T>`, or
/// a function, `bool fn(u8)` (Chapters 18 and 22).
#[derive(Debug, Clone)]
pub struct BoundTy {
    /// The interface, as `Show` or `mem.Allocator`; empty for a function.
    pub name: String,
    pub span: Span,
    /// The arguments of an interface with parameters.
    pub args: Vec<TypeExpr>,
    pub func: Option<Box<TypeExpr>>,
}

/// `T: Eq + Show`, in a `where` or a conditional interface.
#[derive(Debug, Clone)]
pub struct Bound {
    pub param: String,
    pub span: Span,
    pub ifaces: Vec<BoundTy>,
}

/// An interface a struct declares: `Show`, or `Show if T: Show`.
#[derive(Debug, Clone)]
pub struct IfaceDecl {
    pub module: Option<String>,
    pub name: String,
    pub span: Span,
    /// The arguments of an interface with parameters.
    pub args: Vec<TypeExpr>,
    pub cond: Vec<Bound>,
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub is_pub: bool,
    pub ty: TypeExpr,
    pub name: String,
    pub span: Span,
    /// `ref` or `const ref` before a `dyn` type; `Value` otherwise.
    pub mode: ParamMode,
    /// `@cell`, only in the standard library.
    pub attrs: Vec<Attr>,
}

#[derive(Debug, Clone)]
pub struct ConstDecl {
    pub is_pub: bool,
    /// A variable of the module, written without `const` (Chapter 26).
    pub global: bool,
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
    /// A template with its arguments: `Queue<u8, 4>`, `list.List<u32>`.
    Generic(Option<String>, String, Vec<TypeExpr>),
    /// A value written as an argument of a template, as `4` in `Queue<u8, 4>`
    /// (a name, such as `N`, is parsed as a type and told apart later).
    Value(Box<Expr>),
    Array(Box<TypeExpr>, ArrayLen),
    /// `T[]`: a slice.
    Slice(Box<TypeExpr>),
    /// `const T[]`, also `const T[]?` and `const T[]!E`: the slice is read
    /// only, as `str` is (Chapter 6).
    Const(Box<TypeExpr>),
    /// `T?`: a `T` or `none`.
    Opt(Box<TypeExpr>),
    /// `T!E`: a `T`, or an error `E`.
    Res(Box<TypeExpr>, Box<TypeExpr>),
    /// `dyn Sensor`: a value of any type that is a `Sensor`, behind a
    /// reference (Chapter 18).
    Dyn(Option<String>, String, Vec<TypeExpr>),
    /// `bool fn(u8)`: a function (Chapter 22).
    Fn(Box<FnTypeExpr>),
    /// `ref T` (`true`: it writes) or `const ref T`, and `ref? T` and
    /// `const ref? T` (`true`: it may be `none`): a reference to one value,
    /// as a result or a local (Chapters 6 and 10).
    Ref(Box<TypeExpr>, bool, bool),
}

/// The type of a function: its result and the types of its parameters.
#[derive(Debug, Clone)]
pub struct FnTypeExpr {
    pub ret: TypeExpr,
    pub params: Vec<(ParamMode, TypeExpr)>,
}

/// The length of an array type: a number, or a constant expression over the
/// value parameters of a template, as `N` in `T[N]`.
#[derive(Debug, Clone)]
pub enum ArrayLen {
    Lit(u64),
    Expr(Box<Expr>),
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
    /// `try e else { ... }` or `try e else value;` as a statement: the error
    /// of `e` is handled in place (Chapter 15).
    TryElse(Expr, OrElse, Span),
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
    /// `select { case ... { ... } else { ... } default { ... } }`.
    Select {
        cases: Vec<SelectCase>,
        default: Option<Block>,
        span: Span,
    },
}

/// One `case` of a `select`: what it waits for, and what runs then
/// (Chapter 26).
#[derive(Debug, Clone)]
pub struct SelectCase {
    pub cond: Expr,
    pub body: Block,
    /// When the channel is over.
    pub els: Option<Block>,
    pub span: Span,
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
    /// A fixed integer.
    Int(i128),
    /// A fixed letter: a `rune`, or a number when it is of ASCII.
    Char(char),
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
    Char(char),
    Str(Vec<u8>),
    Name(String),
    Field(Box<Expr>, String, Span),
    Index(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    /// `name<T, ...>`, the arguments of a generic function written before
    /// its call (Chapter 18).
    Generic(Box<Expr>, Vec<TypeExpr>),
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
    /// `b => b == 10`, `(a, b) => { ... }` or `[n] x => x + n`: a closure
    /// (Chapter 22).
    Closure(Box<Closure>),
    /// Stands in for an expression that failed to parse.
    Error,
}

#[derive(Debug, Clone)]
pub struct Closure {
    /// The names in brackets, copied into the closure.
    pub carried: Option<Vec<(String, Span)>>,
    pub params: Vec<(String, Span)>,
    pub body: ClosureBody,
}

#[derive(Debug, Clone)]
pub enum ClosureBody {
    Expr(Expr),
    Block(Block),
}

#[derive(Debug, Clone)]
pub enum InitItem {
    Positional(Expr),
    Named(String, Span, Expr),
}
