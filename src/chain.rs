//! A chain of iterators of the library written as one loop (Chapter 22;
//! specs/026-performance, R3). A pure module: it builds the statements of
//! the loop, and the checks read them as if the program had them.
//!
//! `for (x in items.iter().filter(f).map(g))` asks the chain for each value,
//! and the chain asks what is inside it. Written from the inside out, the
//! loop goes through `items`, and each step is a statement of its body. The
//! program sees the same: the same calls, in the same order, and no more of
//! them.

use crate::ast::{self, BinOp, Expr, ExprKind, Stmt, UnOp};
use crate::span::Span;

/// The variable that keeps the chain.
pub const CHAIN: &str = "#for";
/// What the source gives, walked by itself.
const SOURCE: &str = "#from";
/// Set when the source ended before the values to skip did.
const ENDED: &str = "#ended";

/// One iterator around another, named by its struct in `std.iter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Filter,
    Map,
    Limit,
    Skip,
}

impl Step {
    pub fn named(name: &str) -> Option<Step> {
        match name {
            "Filter" => Some(Step::Filter),
            "Map" => Some(Step::Map),
            "Limit" => Some(Step::Limit),
            "Skip" => Some(Step::Skip),
            _ => None,
        }
    }
}

/// Where the values come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The `Items` of a slice, walked by `for`.
    Items,
    /// The `Runes` of a text, walked by `for`.
    Runes,
    /// Any other iterator, asked with `next`.
    Asked,
}

/// Whether an expression names what this module made: it may use the private
/// fields of the library.
pub fn is_made(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Name(n) => n.starts_with('#'),
        ExprKind::Field(b, ..) => is_made(b),
        _ => false,
    }
}

/// The loop of a chain kept in `CHAIN`, with `steps` from the outside in.
/// `at` is where the chain is written.
pub fn as_loop(
    steps: &[Step],
    source: Source,
    (var, var_span): (&str, Span),
    body: &ast::Block,
    (at, span): (Span, Span),
) -> Vec<Stmt> {
    let w = Writer { at };
    let limits: Vec<usize> = (0..steps.len())
        .filter(|i| steps[*i] == Step::Limit)
        .collect();
    let mut out = Vec::new();

    // The values to skip leave before the loop, asked by what is around them.
    let skips = steps.contains(&Step::Skip);
    if skips {
        out.push(w.set(ENDED, at, w.expr(ExprKind::Bool(false))));
    }
    for i in (0..steps.len()).filter(|i| steps[*i] == Step::Skip) {
        let mut cond = w.binary(BinOp::And, w.not(w.name(ENDED)), w.some_left(i));
        for l in limits.iter().filter(|l| **l < i) {
            cond = w.binary(BinOp::And, cond, w.some_left(*l));
        }
        let none = w.expr(ExprKind::None);
        let end = Stmt::Assign {
            target: w.name(ENDED),
            op: None,
            value: w.expr(ExprKind::Bool(true)),
            els: None,
            span: at,
        };
        let ended = w.binary(BinOp::Eq, w.next(i + 1), none);
        let body = w.block(vec![w.take_one(i), w.when(ended, vec![end])]);
        out.push(Stmt::While {
            cond,
            body,
            span: at,
        });
    }

    // What one turn does with the value `#v0` of the source.
    let mut turn = Vec::new();
    let mut last = 0;
    for (i, step) in steps.iter().enumerate().rev() {
        let value = w.name(&format!("#v{last}"));
        match step {
            Step::Filter => {
                let passes = w.call(w.field(w.level(i), "test"), vec![value]);
                turn.push(w.when(w.not(passes), vec![Stmt::Continue(at)]));
            }
            Step::Map => {
                let changed = w.call(w.field(w.level(i), "change"), vec![value]);
                last += 1;
                turn.push(w.set(&format!("#v{last}"), at, changed));
            }
            Step::Limit => turn.push(w.take_one(i)),
            Step::Skip => {}
        }
    }
    let value = w.name(&format!("#v{last}"));
    turn.push(match var {
        "_" => Stmt::Discard(value, var_span),
        _ => w.set(var, var_span, value),
    });
    turn.push(Stmt::Block(body.clone()));

    let level = w.level(steps.len());
    let walk = if source == Source::Asked {
        let value = w.pattern(ast::PatKind::Bind("#v0".into()));
        let some = w.pattern(ast::PatKind::Some(Some(Box::new(value))));
        let mut cond = w.expr(ExprKind::Is(Box::new(w.next(steps.len())), Box::new(some)));
        for l in &limits {
            cond = w.binary(BinOp::And, w.some_left(*l), cond);
        }
        Stmt::While {
            cond,
            body: w.block(turn),
            span,
        }
    } else {
        let from = match source {
            Source::Items => w.field(level, "rest"),
            _ => level,
        };
        out.push(w.set(SOURCE, at, from));
        // The source does nothing the program sees, so it may be asked for
        // one value more than the limit.
        let mut all: Vec<Stmt> = limits
            .iter()
            .map(|l| w.when(w.not(w.some_left(*l)), vec![Stmt::Break(at)]))
            .collect();
        all.append(&mut turn);
        Stmt::ForEach {
            var: "#v0".into(),
            var_span: at,
            iter: w.name(SOURCE),
            body: w.block(all),
            span,
        }
    };
    out.push(match skips {
        true => w.when(w.not(w.name(ENDED)), vec![walk]),
        false => walk,
    });
    out
}

/// Writes nodes at one place of the source.
struct Writer {
    at: Span,
}

impl Writer {
    fn expr(&self, kind: ExprKind) -> Expr {
        Expr {
            kind,
            span: self.at,
            paren: false,
        }
    }

    fn name(&self, name: &str) -> Expr {
        self.expr(ExprKind::Name(name.into()))
    }

    fn field(&self, base: Expr, name: &str) -> Expr {
        self.expr(ExprKind::Field(Box::new(base), name.into(), self.at))
    }

    fn call(&self, callee: Expr, args: Vec<Expr>) -> Expr {
        self.expr(ExprKind::Call(Box::new(callee), args))
    }

    fn not(&self, e: Expr) -> Expr {
        self.expr(ExprKind::Unary(UnOp::Not, Box::new(e)))
    }

    fn binary(&self, op: BinOp, a: Expr, b: Expr) -> Expr {
        self.expr(ExprKind::Binary(op, Box::new(a), Box::new(b), self.at))
    }

    fn pattern(&self, kind: ast::PatKind) -> ast::Pattern {
        ast::Pattern {
            kind,
            span: self.at,
        }
    }

    fn block(&self, stmts: Vec<Stmt>) -> ast::Block {
        ast::Block {
            stmts,
            span: self.at,
        }
    }

    fn when(&self, cond: Expr, then: Vec<Stmt>) -> Stmt {
        Stmt::If {
            cond,
            then: self.block(then),
            els: None,
            span: self.at,
        }
    }

    /// `auto name = value;`
    fn set(&self, name: &str, name_span: Span, value: Expr) -> Stmt {
        Stmt::Let {
            ty: None,
            is_const: false,
            name: name.into(),
            name_span,
            init: Some(value),
            els: None,
            span: self.at,
        }
    }

    /// The iterator `depth` steps inside the chain.
    fn level(&self, depth: usize) -> Expr {
        (0..depth).fold(self.name(CHAIN), |e, _| self.field(e, "source"))
    }

    fn next(&self, depth: usize) -> Expr {
        self.call(self.field(self.level(depth), "next"), Vec::new())
    }

    /// `left > 0`, of a `Limit` or a `Skip`.
    fn some_left(&self, depth: usize) -> Expr {
        let left = self.field(self.level(depth), "left");
        self.binary(BinOp::Gt, left, self.expr(ExprKind::Int(0)))
    }

    /// `left -= 1;`
    fn take_one(&self, depth: usize) -> Stmt {
        Stmt::Assign {
            target: self.field(self.level(depth), "left"),
            op: Some(BinOp::Sub),
            value: self.expr(ExprKind::Int(1)),
            els: None,
            span: self.at,
        }
    }
}
