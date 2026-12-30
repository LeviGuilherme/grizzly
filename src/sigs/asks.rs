//! What a function gives while the program is compiled (Chapter 32): the
//! questions of a round, and the answers of the rounds before.
//!
//! A constant, a length or an argument of a template may call functions,
//! whose bodies are known only after the signatures. The expression is kept
//! as a question, which is checked with the bodies and computed from them,
//! and the next round has its value (research.md R3 of
//! `specs/038-at-compile-time`).

use super::*;

/// The number that stands for the function around an expression that has
/// none.
pub const OUTSIDE: usize = usize::MAX;

/// Where the expression is written, and the arguments of the template it is
/// in.
pub type AskKey = (Span, Vec<GenArg>);

/// The value, or why there is none.
pub type Answer = Result<ConstVal, Box<Diagnostic>>;

#[derive(Debug, Clone)]
pub struct Ask {
    pub key: AskKey,
    pub module: usize,
    pub env: Env,
    pub e: ast::Expr,
    /// The type it goes to, when it is known.
    pub ty: Option<Ty>,
    /// The constant it is the value of.
    pub of: Option<usize>,
}

impl Sigs {
    /// The value of an expression that calls functions, once a round has
    /// found it. It is asked again in each round, as its names and types are
    /// part of the program.
    pub(super) fn ask(&self, ask: Ask) -> Option<Answer> {
        let answer = self.answers.get(&ask.key).cloned();
        let mut asks = self.asks.borrow_mut();
        if !asks.iter().any(|a| a.key == ask.key) {
            asks.push(ask);
        }
        answer
    }

    /// Whether a constant waits for an answer.
    pub fn waits(&self, c: usize) -> bool {
        self.consts[c].waits
    }
}

/// Whether the value of a constant, as it is written, is more than the
/// literals, constants and operators that need no function.
pub(super) fn runs(sigs: &Sigs, module: usize, e: &ast::Expr) -> bool {
    let inner = |e: &ast::Expr| runs(sigs, module, e);
    match &e.kind {
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Char(_)
        | ExprKind::Bool(_)
        | ExprKind::Str(_)
        | ExprKind::Name(_)
        | ExprKind::Closure(_)
        | ExprKind::Error => false,
        ExprKind::InitList(items) => items.iter().any(|i| match i {
            InitItem::Named(_, _, e) | InitItem::Positional(e) => inner(e),
        }),
        // It gives an optional.
        ExprKind::Mode(ArithMode::Report, _) => true,
        ExprKind::Mode(_, x) | ExprKind::Unary(_, x) => inner(x),
        ExprKind::Binary(op, a, b, _) => {
            op.is_comparison() || op.is_logic() || inner(a) || inner(b)
        }
        ExprKind::Field(base, name, _) => match &base.kind {
            ExprKind::Name(b) => {
                (Ty::from_primitive(b).is_none()
                    || matches!(&**name, "size" | "align" | "name" | "kind"))
                    && !sigs.modules[module].imports.contains_key(b)
                    && sigs.lookup(module, b).is_some()
            }
            _ => true,
        },
        _ => true,
    }
}
