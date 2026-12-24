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

    // The values to skip leave before the loop, the innermost step first, and
    // only when what is around them would ask for a value.
    let skips = steps.contains(&Step::Skip);
    if skips {
        out.push(w.set(ENDED, at, w.expr(ExprKind::Bool(false))));
    }
    for i in (0..steps.len()).rev().filter(|i| steps[*i] == Step::Skip) {
        let mut cond = w.binary(BinOp::And, w.not(w.name(ENDED)), w.some_left(i));
        for l in limits.iter().filter(|l| **l < i) {
            cond = w.binary(BinOp::And, cond, w.some_left(*l));
        }
        let end = Stmt::Assign {
            target: w.name(ENDED),
            op: None,
            value: w.expr(ExprKind::Bool(true)),
            els: None,
            span: at,
        };
        let mut all: Vec<Stmt> = limits
            .iter()
            .filter(|l| **l > i)
            .map(|l| w.when(w.not(w.some_left(*l)), vec![end.clone(), Stmt::Break(at)]))
            .collect();
        let (mut turn, _) = w.turn(steps, i + 1);
        turn.push(w.take_one(i));
        all.push(Stmt::If {
            cond: w.asked(steps.len()),
            then: w.block(turn),
            els: Some(Box::new(Stmt::Block(w.block(vec![end])))),
            span: at,
        });
        out.push(Stmt::While {
            cond,
            body: w.block(all),
            span: at,
        });
    }

    let (mut turn, value) = w.turn(steps, 0);
    turn.push(match var {
        "_" => Stmt::Discard(value, var_span),
        _ => w.set(var, var_span, value),
    });
    turn.push(Stmt::Block(body.clone()));

    let level = w.level(steps.len());
    let walk = if source == Source::Asked {
        let mut cond = w.asked(steps.len());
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

    /// `source.next() is some #v0`, with the source `depth` steps inside.
    fn asked(&self, depth: usize) -> Expr {
        let value = self.pattern(ast::PatKind::Bind("#v0".into()));
        let some = self.pattern(ast::PatKind::Some(Some(Box::new(value))));
        self.expr(ExprKind::Is(Box::new(self.next(depth)), Box::new(some)))
    }

    /// What one turn does with the value `#v0` of the source, in the steps
    /// from the innermost out to `first`, and the value it ends with.
    fn turn(&self, steps: &[Step], first: usize) -> (Vec<Stmt>, Expr) {
        let mut turn = Vec::new();
        let mut last = 0;
        for i in (first..steps.len()).rev() {
            let value = self.name(&format!("#v{last}"));
            match steps[i] {
                Step::Filter => {
                    let passes = self.call(self.field(self.level(i), "test"), vec![value]);
                    turn.push(self.when(self.not(passes), vec![Stmt::Continue(self.at)]));
                }
                Step::Map => {
                    let changed = self.call(self.field(self.level(i), "change"), vec![value]);
                    last += 1;
                    turn.push(self.set(&format!("#v{last}"), self.at, changed));
                }
                Step::Limit => turn.push(self.take_one(i)),
                Step::Skip => {}
            }
        }
        (turn, self.name(&format!("#v{last}")))
    }

    /// `left > 0`, of a `Limit` or a `Skip`.
    fn some_left(&self, depth: usize) -> Expr {
        let left = self.field(self.level(depth), "left");
        self.binary(BinOp::Gt, left, self.expr(ExprKind::Int(0)))
    }

    /// `left = wrap(left - 1);`, after `left > 0`.
    fn take_one(&self, depth: usize) -> Stmt {
        let left = self.field(self.level(depth), "left");
        let less = self.binary(BinOp::Sub, left.clone(), self.expr(ExprKind::Int(1)));
        Stmt::Assign {
            target: left,
            op: None,
            value: self.expr(ExprKind::Mode(ast::ArithMode::Wrap, Box::new(less))),
            els: None,
            span: self.at,
        }
    }
}
