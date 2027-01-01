//! Runs functions while the program is compiled (Chapter 32): the value of a
//! constant, the condition of an `assert` outside functions, and the
//! conditions that leave code out.
//!
//! It walks the typed tree, where the types and the kinds of arithmetic are
//! already decided, and gives what the generated C would give for the target
//! (research.md R1 of `specs/038-at-compile-time`). It reaches nothing
//! outside the program: an operation that would is a reason to stop, as a
//! trap is, and so is too much work.

mod allowed;
mod answers;
mod asserts;
mod numbers;
mod places;
mod room;
mod text;
mod value;

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::ast::{ArithMode, BinOp, ParamMode, UnOp};
use crate::sigs::Sigs;
use crate::span::Span;
use crate::tast::*;
use crate::types::{FloatTy, IntTy, Ty, View};

pub use allowed::contracts;
pub use answers::{answer, Answers, Question};
pub use asserts::check as asserts;
pub use room::{unless_deep, with_room};
use value::*;
pub use value::{from_const, Value};

/// How many calls may be inside one another.
const MAX_DEPTH: usize = 1000;

/// Why there is no value.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// A trap, with its kind.
    Trap(&'static str),
    /// Something that cannot run in the compiler.
    Cannot,
    /// A value that a constant cannot hold.
    Holds,
    /// A constant that needs its own value.
    Cycle,
    /// More steps than the limit.
    Steps,
    /// Too many calls inside one another.
    Deep,
    /// A body that is not known yet, or has an error of its own.
    Unknown,
}

/// Where the evaluation stopped, in the code of the program, and what
/// happened there.
#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    pub why: Why,
    pub at: Span,
    pub what: String,
}

/// The bodies of the functions that may be called, by their numbers.
#[derive(Default)]
pub struct Bodies<'a> {
    fns: HashMap<usize, Body<'a>>,
    questions: Vec<Body<'a>>,
    /// The question that gives each constant with no value yet.
    waiting: HashMap<usize, usize>,
    limits: Vec<u64>,
    done: RefCell<HashMap<usize, answers::State>>,
    /// How many expressions are being computed, each inside another.
    inside: Cell<usize>,
}

/// A body, and the one that keeps in hidden variables what it only lends
/// (`temps.rs`), made when it is first called.
struct Body<'a> {
    checked: &'a TFn,
    kept: OnceCell<Box<TFn>>,
}

impl<'a> Body<'a> {
    fn new(checked: &'a TFn) -> Body<'a> {
        Body {
            checked,
            kept: OnceCell::new(),
        }
    }

    fn get(&'a self, sigs: &Sigs) -> &'a TFn {
        self.kept.get_or_init(|| {
            let mut f = Box::new(self.checked.clone());
            crate::temps::keep(sigs, std::slice::from_mut(&mut *f));
            f
        })
    }
}

impl<'a> Bodies<'a> {
    pub fn new(fns: &'a [TFn]) -> Bodies<'a> {
        Bodies {
            fns: fns.iter().map(|f| (f.id, Body::new(f))).collect(),
            ..Bodies::default()
        }
    }
}

/// How a statement ended.
enum Flow {
    Next,
    Break,
    Continue,
    Return(Value),
}

/// What interrupts an expression.
enum Exit {
    Stop(Stop),
    /// The way out of a block after `else`, or of a `try`.
    Leave(Flow),
    /// An error that the `else` of a `try` handles.
    Caught,
}

type Eval<T> = Result<T, Box<Exit>>;

/// What the end of a block does.
#[derive(Clone, Copy)]
enum Ending<'a> {
    Drop(LocalId),
    Defer(&'a TStmt),
}

/// A call that is running.
struct Frame<'a> {
    locals: &'a [Local],
    /// The function, or none for an expression outside one.
    f: Option<usize>,
    vals: Vec<Value>,
    blocks: Vec<Vec<Ending<'a>>>,
    /// The `try`s around: whether each has an `else`.
    tries: Vec<bool>,
    /// The `checked`s around: whether something did not fit.
    checked: Vec<bool>,
    shared: HashMap<u32, Value>,
    /// Where the function was called.
    called: Span,
}

pub struct Evaluator<'a> {
    sigs: &'a Sigs,
    bodies: &'a Bodies<'a>,
    frames: Vec<Frame<'a>>,
    globals: HashMap<usize, Rc<Value>>,
    texts: HashMap<*const u8, Value>,
    /// The texts being written, the innermost last.
    sinks: Vec<Vec<u8>>,
    steps: u64,
    limit: u64,
}

/// The value of an expression whose variables are `locals`.
pub fn run<'a>(
    sigs: &'a Sigs,
    bodies: &'a Bodies<'a>,
    (e, locals): (&'a TExpr, &'a [Local]),
    limit: u64,
) -> (Result<Value, Stop>, u64) {
    let mut ev = Evaluator::new(sigs, bodies, limit);
    ev.enter(None, locals, e.span);
    let got = ev.expr(e).map_err(|x| match *x {
        Exit::Stop(s) => s,
        // Only a function has a way out.
        _ => Stop {
            why: Why::Unknown,
            at: e.span,
            what: String::new(),
        },
    });
    (got, ev.steps)
}

/// Whether one of the patterns takes the value.
pub fn matches(sigs: &Sigs, pats: &[TPat], v: &Value) -> bool {
    let bodies = Bodies::default();
    let mut ev = Evaluator::new(sigs, &bodies, u64::MAX);
    ev.enter(None, &[], Span::default());
    pats.iter()
        .any(|p| ev.matches(p, v, Span::default()).unwrap_or(false))
}

/// The calls that an expression makes may be of functions whose bodies are
/// not checked yet; without one, its value is known at once.
pub fn calls(e: &TExpr) -> bool {
    let mut found = false;
    each_part(e, &mut |x| {
        found |= matches!(
            x.kind,
            TExprKind::Call(..)
                | TExprKind::CallSwap(..)
                | TExprKind::DynCall(..)
                | TExprKind::CallFn(..)
                | TExprKind::FormatInto(..)
        );
    });
    found
}

fn leave<T>(flow: Flow) -> Eval<T> {
    Err(Box::new(Exit::Leave(flow)))
}

impl<'a> Evaluator<'a> {
    fn new(sigs: &'a Sigs, bodies: &'a Bodies<'a>, limit: u64) -> Evaluator<'a> {
        Evaluator {
            sigs,
            bodies,
            frames: Vec::new(),
            globals: HashMap::new(),
            texts: HashMap::new(),
            sinks: Vec::new(),
            steps: 0,
            limit,
        }
    }

    fn enter(&mut self, f: Option<usize>, locals: &'a [Local], called: Span) {
        self.frames.push(Frame {
            locals,
            f,
            vals: vec![Value::Void; locals.len()],
            blocks: vec![Vec::new()],
            tries: Vec::new(),
            checked: Vec::new(),
            shared: HashMap::new(),
            called,
        });
    }

    fn frame(&mut self) -> &mut Frame<'a> {
        self.frames.last_mut().expect("a call is running")
    }

    /// Whether the call at this depth is of a function of the library.
    fn in_library(&self, depth: usize) -> bool {
        self.frames[depth]
            .f
            .is_some_and(|f| self.sigs.in_library(f))
    }

    /// Where something is, in the code of the program: a defect found inside
    /// the library is of who called it.
    fn place_of_defect(&self, span: Span) -> Span {
        let mut at = span;
        for depth in (0..self.frames.len()).rev() {
            if !self.in_library(depth) {
                break;
            }
            at = self.frames[depth].called;
        }
        at
    }

    fn stop<T>(&self, why: Why, span: Span, what: impl Into<String>) -> Eval<T> {
        Err(Box::new(Exit::Stop(Stop {
            why,
            at: self.place_of_defect(span),
            what: what.into(),
        })))
    }

    fn trap<T>(&self, (kind, what): numbers::Trap, span: Span) -> Eval<T> {
        self.stop(Why::Trap(kind), span, what)
    }

    /// What cannot run in the compiler: `what` tells what it reaches.
    fn cannot<T>(&self, span: Span, what: &str) -> Eval<T> {
        self.stop(Why::Cannot, span, what)
    }

    /// A tree that the checks refused, or do not know yet.
    fn unknown<T>(&self, span: Span) -> Eval<T> {
        self.stop(Why::Unknown, span, "")
    }

    /// Counts work: a statement or an expression is one, and so is each
    /// element that is made or copied.
    fn work(&mut self, n: u64, span: Span) -> Eval<()> {
        self.steps = self.steps.saturating_add(n);
        if self.steps > self.limit {
            return self.stop(Why::Steps, span, "");
        }
        Ok(())
    }

    fn zero(&mut self, ty: &Ty, span: Span) -> Eval<Value> {
        let left = self.limit.saturating_sub(self.steps);
        let mut most = left;
        let got = zero(self.sigs, ty, &mut most);
        self.work(left - most, span)?;
        match got {
            Some(v) => Ok(v),
            None if most == 0 => self.stop(Why::Steps, span, ""),
            None => self.unknown(span),
        }
    }

    // ---- statements

    /// The statements of a block, and what its end does on every way out.
    fn block(&mut self, list: &'a [TStmt]) -> Eval<Flow> {
        self.frame().blocks.push(Vec::new());
        self.finish(list)
    }

    /// The same, in a block that is already open.
    fn finish(&mut self, list: &'a [TStmt]) -> Eval<Flow> {
        let mut flow = Flow::Next;
        let mut caught = None;
        for s in list {
            match self.stmt(s) {
                Ok(Flow::Next) => continue,
                Ok(f) => flow = f,
                Err(x) => match *x {
                    Exit::Leave(f) => flow = f,
                    Exit::Caught => caught = Some(Exit::Caught),
                    stop => return Err(Box::new(stop)),
                },
            }
            break;
        }
        self.end_block()?;
        match caught {
            Some(x) => Err(Box::new(x)),
            None => Ok(flow),
        }
    }

    fn end_block(&mut self) -> Eval<()> {
        while let Some(e) = self.frame().blocks.last_mut().and_then(Vec::pop) {
            match e {
                Ending::Defer(s) => {
                    self.stmt(s)?;
                }
                Ending::Drop(id) => {
                    let span = self.frame().locals[id].span;
                    let ty = &self.frame().locals[id].ty;
                    self.end_value(ty, &self.local_place(id), span)?;
                }
            }
        }
        self.frame().blocks.pop();
        Ok(())
    }

    /// Gives a variable its value, which its block ends.
    fn declare(&mut self, id: LocalId, v: Value) {
        let frame = self.frame();
        frame.vals[id] = v;
        let l = &frame.locals[id];
        if !l.by_ref && self.sigs.is_resource(&l.ty) {
            self.ends(Ending::Drop(id));
        }
    }

    fn ends(&mut self, e: Ending<'a>) {
        let blocks = &mut self.frame().blocks;
        blocks.last_mut().expect("a block is open").push(e);
    }

    /// The body of a loop. Whether the loop goes on, or the way out of it.
    fn turn(&mut self, body: &'a [TStmt]) -> Eval<Option<Flow>> {
        Ok(match self.block(body)? {
            Flow::Next | Flow::Continue => None,
            Flow::Break => Some(Flow::Next),
            out => Some(out),
        })
    }

    fn stmt(&mut self, s: &'a TStmt) -> Eval<Flow> {
        match s {
            TStmt::Let(id, e, span) => {
                self.work(1, *span)?;
                let v = self.expr(e)?;
                self.declare(*id, v);
            }
            TStmt::Assign(place, op, value, span) => {
                self.work(1, *span)?;
                let v = self.expr(value)?;
                let p = self.place(place)?;
                let v = match op {
                    Some((op, mode)) => {
                        let old = self.read(&p, *span)?;
                        self.binary_of(*op, *mode, (&place.ty, old), (&value.ty, v), *span)?
                    }
                    None => {
                        if self.sigs.is_resource(&place.ty) {
                            self.end_value(&place.ty, &p, *span)?;
                        }
                        v
                    }
                };
                self.write(&p, v, *span)?;
            }
            TStmt::Expr(e, span) => {
                self.work(1, *span)?;
                self.expr(e)?;
            }
            TStmt::Discard(e, span) => {
                self.work(1, *span)?;
                let v = self.expr(e)?;
                self.end_lent(&e.ty, v, *span)?;
            }
            TStmt::If(c, then, els, span) => {
                self.work(1, *span)?;
                let side = if self.test(c)? { then } else { els };
                return self.block(side);
            }
            TStmt::While(c, body, span) => loop {
                self.work(1, *span)?;
                if !self.test(c)? {
                    break;
                }
                if let Some(out) = self.turn(body)? {
                    return Ok(out);
                }
            },
            TStmt::For {
                var,
                rev,
                start,
                end,
                step,
                body,
                span,
                ..
            } => {
                let lo = self.int(start)?;
                let hi = self.int(end)?;
                let step = i128::from(*step);
                let turns = if lo < hi { (hi - lo - 1) / step + 1 } else { 0 };
                for k in 0..turns {
                    self.work(1, *span)?;
                    let k = if *rev { turns - 1 - k } else { k };
                    self.frame().vals[*var] = Value::Int(lo + k * step);
                    if let Some(out) = self.turn(body)? {
                        return Ok(out);
                    }
                }
            }
            TStmt::ForEach {
                var,
                iter,
                holes,
                body,
                span,
            } => {
                if let Ty::Struct(s) = &iter.ty {
                    return self.letters(*var, s.0, iter, body, *span);
                }
                let of = self.run_of(iter)?;
                for k in 0..of.len {
                    self.work(1, *span)?;
                    if let Some(h) = holes {
                        let words =
                            self.slice(&self.frames.last().expect("a call").vals[*h], *span)?;
                        let word = self.element(&words, k / 32, *span)?.int().unwrap_or(0);
                        if word >> (k % 32) & 1 == 1 {
                            continue;
                        }
                    }
                    self.frame().vals[*var] = self.element(&of, k, *span)?;
                    if let Some(out) = self.turn(body)? {
                        return Ok(out);
                    }
                }
            }
            TStmt::Hold(ids, span) => {
                for id in ids {
                    let ty = &self.frame().locals[*id].ty;
                    let zero = if self.sigs.is_resource(ty) {
                        self.zero(ty, *span)?
                    } else {
                        Value::Void
                    };
                    self.declare(*id, zero);
                }
            }
            TStmt::Break(_) => return Ok(Flow::Break),
            TStmt::Continue(_) => return Ok(Flow::Continue),
            TStmt::Return(e, span) => {
                self.work(1, *span)?;
                let v = match e {
                    Some(e) => self.expr(e)?,
                    None => Value::Void,
                };
                return Ok(Flow::Return(v));
            }
            TStmt::Defer(s, _) => self.ends(Ending::Defer(s)),
            TStmt::Block(b, _) => return self.block(b),
            TStmt::Switch {
                scrutinee,
                cases,
                moved,
                span,
            } => return self.switch(scrutinee, cases, *moved, *span),
        }
        Ok(Flow::Next)
    }

    fn switch(
        &mut self,
        scrutinee: &'a TExpr,
        cases: &'a [TCase],
        moved: bool,
        span: Span,
    ) -> Eval<Flow> {
        self.work(1, span)?;
        let v = self.expr(scrutinee)?;
        for c in cases {
            self.work(1, c.span)?;
            let mut hit = false;
            for p in &c.pats {
                hit = hit || self.matches(p, &v, span)?;
            }
            if !hit {
                continue;
            }
            let mut binds = Vec::new();
            if let Some(p) = c.pats.first() {
                bind(p, &v, &mut binds);
            }
            self.frame().blocks.push(Vec::new());
            let taken = !binds.is_empty();
            for (id, v) in binds {
                self.declare(id, v);
            }
            let flow = self.finish(&c.body)?;
            if moved && !taken {
                self.end_lent(&scrutinee.ty, v, span)?;
            }
            return Ok(flow);
        }
        // The cases handle every value (`E0601`).
        self.unknown(span)
    }

    /// Whether a value matches a pattern.
    fn matches(&mut self, p: &TPat, v: &Value, span: Span) -> Eval<bool> {
        let inside = |v: &Value| v.part(0).cloned();
        Ok(match (p, v) {
            (TPat::Wild | TPat::Bind(_), _) => true,
            (TPat::Int(n), Value::Int(v)) => n == v,
            (TPat::Int(n), Value::Bool(v)) => (*n != 0) == *v,
            (TPat::Str(b), Value::Slice(s)) => self.bytes(s, span)? == *b,
            (TPat::Variant(_, i, subs), Value::Enum(j, data)) => {
                if i != j {
                    return Ok(false);
                }
                for (p, v) in subs.iter().zip(data) {
                    if !self.matches(p, v, span)? {
                        return Ok(false);
                    }
                }
                true
            }
            (TPat::Some(p), Value::Some(_))
            | (TPat::Ok(p), Value::Ok(_))
            | (TPat::Err(p), Value::Err(_)) => match inside(v) {
                Some(v) => self.matches(p, &v, span)?,
                None => false,
            },
            (TPat::None, Value::None) => true,
            (TPat::Some(_) | TPat::None, Value::Some(_) | Value::None)
            | (TPat::Ok(_) | TPat::Err(_), Value::Ok(_) | Value::Err(_)) => false,
            _ => return self.unknown(span),
        })
    }

    // ---- expressions

    fn test(&mut self, e: &'a TExpr) -> Eval<bool> {
        match self.expr(e)? {
            Value::Bool(b) => Ok(b),
            _ => self.unknown(e.span),
        }
    }

    fn int(&mut self, e: &'a TExpr) -> Eval<i128> {
        match self.expr(e)? {
            Value::Int(v) => Ok(v),
            Value::Bool(b) => Ok(i128::from(b)),
            _ => self.unknown(e.span),
        }
    }

    fn all(&mut self, list: &'a [TExpr]) -> Eval<Vec<Value>> {
        list.iter().map(|e| self.expr(e)).collect()
    }

    /// The integer a number, a letter, a `bool` or an enum is.
    fn number(&self, ty: &Ty, v: &Value) -> Option<i128> {
        match (ty, v) {
            (_, Value::Int(v)) => Some(*v),
            (_, Value::Bool(b)) => Some(i128::from(*b)),
            (Ty::Enum(e), Value::Enum(i, _)) => {
                self.sigs.enums[e.0].variants.get(*i).map(|v| v.value)
            }
            _ => None,
        }
    }

    fn expr(&mut self, e: &'a TExpr) -> Eval<Value> {
        let inside = self.bodies.inside.get();
        if !room::fits(inside) {
            let what = format!("{inside} expressions were waiting for another");
            return self.stop(Why::Deep, e.span, what);
        }
        self.bodies.inside.set(inside + 1);
        let v = self.value(e);
        self.bodies.inside.set(inside);
        v
    }

    fn value(&mut self, e: &'a TExpr) -> Eval<Value> {
        self.work(1, e.span)?;
        if let (Some(v), Ty::Int(_) | Ty::Ranged(_)) = (e.cval, &e.ty) {
            return Ok(Value::Int(v));
        }
        let span = e.span;
        Ok(match &e.kind {
            TExprKind::Int(v) => Value::Int(*v),
            TExprKind::Float(v) => Value::Float(round(&e.ty, *v)),
            TExprKind::Bool(b) => Value::Bool(*b),
            TExprKind::Str(b) => self
                .texts
                .entry(b.as_ptr())
                .or_insert_with(|| text(b))
                .clone(),
            TExprKind::Local(_)
            | TExprKind::Global(_)
            | TExprKind::Stored(..)
            | TExprKind::Deref(_) => {
                let p = self.place(e)?;
                self.read(&p, span)?
            }
            TExprKind::Field(b, i) => {
                if is_place(b) {
                    let p = self.place(e)?;
                    return self.read(&p, span);
                }
                let v = self.expr(b)?;
                match v.part(*i) {
                    Some(v) => v.clone(),
                    None => return self.unknown(span),
                }
            }
            TExprKind::Index { .. } => {
                let p = self.place(e)?;
                self.read(&p, span)?
            }
            TExprKind::Len(b) => {
                let v = self.expr(b)?;
                Value::Int(self.slice(&v, span)?.len as i128)
            }
            TExprKind::SliceOf {
                base, range, cut, ..
            } => self.cut(base, range.as_ref(), *cut, span)?,
            TExprKind::Borrow(p) => {
                let at = self.place(p)?;
                self.not_empty(p, &at, span)?;
                Value::Ref(Box::new(at))
            }
            TExprKind::ToDyn(p) => {
                let at = self.place(p)?;
                self.not_empty(p, &at, span)?;
                Value::Dyn(Box::new((at, p.ty.clone())))
            }
            TExprKind::Within(i, count, inclusive) => {
                let n = self.int(count)? + i128::from(*inclusive);
                let i = self.int(i)?;
                Value::Int(self.within(i, n, span)? as i128)
            }
            TExprKind::Shared(n, v) => {
                let v = self.expr(v)?;
                self.frame().shared.insert(*n, v.clone());
                v
            }
            TExprKind::SharedAgain(n) => match self.frame().shared.get(n) {
                Some(v) => v.clone(),
                None => return self.unknown(span),
            },
            TExprKind::Move(id) => {
                let zero = self.zero(&e.ty, span)?;
                std::mem::replace(&mut self.frame().vals[*id], zero)
            }
            TExprKind::Take(p) => {
                let at = self.place(p)?;
                self.not_empty(p, &at, span)?;
                let v = self.read(&at, span)?;
                let zero = self.zero(&e.ty, span)?;
                self.write(&at, zero, span)?;
                v
            }
            TExprKind::Call(f, args) => {
                let args = self.all(args)?;
                self.call(*f, args, span)?
            }
            TExprKind::CallSwap(f, args) => {
                let mut args = self.all(args)?;
                args.reverse();
                self.call(*f, args, span)?
            }
            TExprKind::DynCall(i, k, recv, args) => {
                let Value::Dyn(me) = self.expr(recv)? else {
                    return self.unknown(span);
                };
                let args = self.all(args)?;
                self.call_dyn(*i, *k, *me, args, span)?
            }
            TExprKind::CallFn(f, args) => {
                let (id, env) = self.function(f)?;
                let args = self.all(args)?;
                self.call_closure(id, env, args, span)?
            }
            TExprKind::ToFn(f) => {
                let (id, env) = self.function(f)?;
                Value::Fn(id, env.map(Box::new))
            }
            TExprKind::Keep(c) => match &c.ty {
                Ty::Struct(s) => {
                    let v = self.expr(c)?;
                    Value::Kept(s.0, Box::new(v))
                }
                _ => return self.unknown(span),
            },
            TExprKind::Builtin(b, args) => self.builtin(*b, args, e)?,
            TExprKind::Unary(op, x, mode) => {
                let v = self.expr(x)?;
                match (op, v, &x.ty) {
                    (UnOp::Not, Value::Bool(b), _) => Value::Bool(!b),
                    (UnOp::Neg, Value::Float(v), _) => Value::Float(-v),
                    (UnOp::Neg, Value::Int(v), Ty::Int(it)) => {
                        let mut over = false;
                        let r = numbers::negate(*it, *mode, v, &mut over);
                        self.number_of(r, over, span)?
                    }
                    (UnOp::BitNot, Value::Int(v), Ty::Int(it)) => {
                        Value::Int(numbers::wrap(*it, !v))
                    }
                    _ => return self.unknown(span),
                }
            }
            TExprKind::Binary(op @ (BinOp::And | BinOp::Or), a, b, _) => {
                let a = self.test(a)?;
                let decided = a == (*op == BinOp::Or);
                Value::Bool(if decided { a } else { self.test(b)? })
            }
            TExprKind::Binary(op, a, b, mode) => {
                let x = self.expr(a)?;
                let y = self.expr(b)?;
                self.binary_of(*op, *mode, (&a.ty, x), (&b.ty, y), span)?
            }
            TExprKind::Widen(x) => match (self.expr(x)?, &e.ty) {
                (Value::Int(v), Ty::Float(_)) => Value::Float(round(&e.ty, v as f64)),
                (Value::Float(v), _) => Value::Float(round(&e.ty, v)),
                (v, _) => v,
            },
            TExprKind::Convert(kind, x) => self.convert(*kind, x, e)?,
            TExprKind::InitStruct(sid, fields) => {
                let info = &self.sigs.structs[sid.0];
                let mut vals = Vec::with_capacity(fields.len());
                for (i, x) in fields {
                    vals.push((*i, self.expr(x)?));
                }
                let mut parts = match self.zero(&e.ty, span)? {
                    Value::Parts(p) => p,
                    _ => return self.unknown(span),
                };
                for (i, v) in vals {
                    parts[i] = v;
                }
                if info.drops {
                    parts[info.fields.len()] = Value::Bool(true);
                }
                Value::Parts(parts)
            }
            TExprKind::InitArray(items) => {
                let mut vals = self.all(items)?;
                if let Ty::Array(t, n) = &e.ty {
                    // The elements not written are zeros.
                    while (vals.len() as u64) < *n {
                        let zero = self.zero(t, span)?;
                        vals.push(zero);
                    }
                }
                Value::Parts(vals)
            }
            TExprKind::Zero => self.zero(&e.ty, span)?,
            TExprKind::NoneValue => Value::None,
            TExprKind::BitMethod(op, x, args) => {
                let Ty::Int(it) = &x.ty else {
                    return self.unknown(span);
                };
                let x = self.int(x)?;
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.int(a)?);
                }
                match numbers::bits(*op, *it, x, &vals) {
                    Ok(v) if *op == BitOp::Bit => Value::Bool(v != 0),
                    Ok(v) => Value::Int(v),
                    Err(t) => return self.trap(t, span),
                }
            }
            TExprKind::EnumValue(_, i, args) => Value::Enum(*i, self.all(args)?),
            TExprKind::EnumNumber(x) => {
                let v = self.expr(x)?;
                match self.number(&x.ty, &v) {
                    Some(v) => Value::Int(v),
                    None => return self.unknown(span),
                }
            }
            TExprKind::EnumFrom(id, n) => {
                let n = self.int(n)?;
                let info = &self.sigs.enums[id.0];
                match info.variants.iter().position(|v| v.value == n) {
                    Some(i) => {
                        let mut data = Vec::new();
                        for f in &info.variants[i].fields {
                            data.push(self.zero(&f.ty, span)?);
                        }
                        Value::Some(Box::new(Value::Enum(i, data)))
                    }
                    None => Value::None,
                }
            }
            TExprKind::WrapSome(x) => Value::Some(Box::new(self.expr(x)?)),
            TExprKind::WrapOk(x) => Value::Ok(Box::new(self.expr(x)?)),
            TExprKind::WrapErr(x) => Value::Err(Box::new(self.expr(x)?)),
            TExprKind::OkVoid => Value::Ok(Box::new(Value::Void)),
            TExprKind::Is(x, p) => {
                let v = self.expr(x)?;
                let hit = self.matches(p, &v, span)?;
                if hit {
                    let mut binds = Vec::new();
                    bind(p, &v, &mut binds);
                    for (id, v) in binds {
                        self.frame().vals[id] = v;
                    }
                }
                Value::Bool(hit)
            }
            TExprKind::OrElse(opt, other) => match self.expr(opt)? {
                Value::Some(v) => *v,
                Value::None => self.expr(other)?,
                _ => return self.unknown(span),
            },
            TExprKind::OrElseBlock(opt, body) => match self.expr(opt)? {
                Value::Some(v) => *v,
                Value::None => {
                    let flow = self.block(body)?;
                    return leave(flow);
                }
                _ => return self.unknown(span),
            },
            TExprKind::Try(x) => {
                self.frame().tries.push(false);
                let v = self.expr(x)?;
                self.frame().tries.pop();
                v
            }
            TExprKind::TryElse(x, other) => match self.tried(x)? {
                Some(v) => v,
                None => self.expr(other)?,
            },
            TExprKind::TryElseBlock(x, body) => match self.tried(x)? {
                Some(v) => v,
                None => {
                    let flow = self.block(body)?;
                    return leave(flow);
                }
            },
            TExprKind::Unwrap(x, wrap) => match self.expr(x)? {
                Value::Ok(v) => *v,
                Value::Err(err) => {
                    if self.frame().tries.last() == Some(&true) {
                        return Err(Box::new(Exit::Caught));
                    }
                    let err = match wrap {
                        Some(i) => Value::Enum(*i, vec![*err]),
                        None => *err,
                    };
                    return leave(Flow::Return(Value::Err(Box::new(err))));
                }
                _ => return self.unknown(span),
            },
            TExprKind::Checked(x) => {
                self.frame().checked.push(false);
                let v = self.expr(x)?;
                match self.frame().checked.pop() {
                    Some(true) => Value::None,
                    _ => Value::Some(Box::new(v)),
                }
            }
            TExprKind::Panic(text) => {
                let v = self.expr(text)?;
                let v = self.slice(&v, span)?;
                let said = String::from_utf8_lossy(&self.bytes(&v, span)?).into_owned();
                return self.trap(("panic", said), span);
            }
            TExprKind::Assert { cond, text, msg } => {
                if self.test(cond)? {
                    return Ok(Value::Void);
                }
                let mut said = format!("`{}` is false", String::from_utf8_lossy(text));
                if !msg.is_empty() {
                    let text = self.written(|ev| ev.write_parts(msg, span))?;
                    said += &format!(": {}", String::from_utf8_lossy(&text));
                }
                return self.trap(("assert", said), span);
            }
            TExprKind::Print { newline, parts } => {
                if self.sinks.is_empty() {
                    return self.cannot(span, "writes to the screen");
                }
                self.write_parts(parts, span)?;
                if *newline {
                    self.put(b"\n");
                }
                Value::Void
            }
            TExprKind::FormatInto(to, print, fail) => self.format_into(to, print, fail, span)?,
            TExprKind::ParseNum(x, range) => match self.expr(x)? {
                Value::Ok(v) => match (range, &e.ty) {
                    (Some(range), Ty::Res(t, _)) => {
                        let s = self.slice(&v, span)?;
                        let s = self.bytes(&s, span)?;
                        match text::float(&String::from_utf8_lossy(&s), t) {
                            Some(v) => Value::Ok(Box::new(Value::Float(v))),
                            None => Value::Err(Box::new(self.expr(range)?)),
                        }
                    }
                    _ => Value::Ok(v),
                },
                v => v,
            },
            TExprKind::ParseRange(r, x, range) => match self.expr(x)? {
                Value::Ok(v) => {
                    if self.sigs.ranges[r.0].holds(v.int().unwrap_or(i128::MIN)) {
                        return Ok(Value::Ok(v));
                    }
                    Value::Err(Box::new(self.expr(range)?))
                }
                v => v,
            },
            TExprKind::Ask(..) => return self.cannot(span, "asks a question on the screen"),
            TExprKind::ValueParam(_) | TExprKind::Error => return self.unknown(span),
        })
    }

    /// The expression of a `try` with an `else`: none when it fails.
    fn tried(&mut self, x: &'a TExpr) -> Eval<Option<Value>> {
        let (tries, checked) = (self.frame().tries.len(), self.frame().checked.len());
        self.frame().tries.push(true);
        let got = self.expr(x);
        self.frame().tries.truncate(tries);
        match got {
            Ok(v) => Ok(Some(v)),
            Err(e) if matches!(*e, Exit::Caught) => {
                self.frame().checked.truncate(checked);
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    /// The result of an operation, noting for `checked` that it did not fit.
    fn number_of(&mut self, r: Result<i128, numbers::Trap>, over: bool, span: Span) -> Eval<Value> {
        if let (true, Some(c)) = (over, self.frame().checked.last_mut()) {
            *c = true;
        }
        match r {
            Ok(v) => Ok(Value::Int(v)),
            Err(t) => self.trap(t, span),
        }
    }

    fn binary_of(
        &mut self,
        op: BinOp,
        mode: ArithMode,
        (ta, a): (&Ty, Value),
        (_, b): (&Ty, Value),
        span: Span,
    ) -> Eval<Value> {
        if op.is_comparison() {
            return self.compare(op, ta, &a, &b, span).map(Value::Bool);
        }
        match (&a, &b, ta) {
            (Value::Int(x), Value::Int(y), Ty::Int(it)) => {
                let mut over = false;
                let r = numbers::arith(op, *it, mode, *x, *y, &mut over);
                self.number_of(r, over, span)
            }
            (Value::Float(x), Value::Float(y), _) => {
                let v = match op {
                    BinOp::Add => x + y,
                    BinOp::Sub => x - y,
                    BinOp::Mul => x * y,
                    BinOp::Div => x / y,
                    _ => return self.unknown(span),
                };
                Ok(Value::Float(round(ta, v)))
            }
            (Value::Parts(x), Value::Parts(y), _) => {
                let Some((t, _)) = self.sigs.lanes_of(ta) else {
                    return self.unknown(span);
                };
                let (Some(Value::Parts(x)), Some(Value::Parts(y))) = (x.first(), y.first()) else {
                    return self.unknown(span);
                };
                self.work(x.len() as u64, span)?;
                let mut lanes = Vec::with_capacity(x.len());
                for (x, y) in x.iter().zip(y) {
                    lanes.push(self.binary_of(op, mode, (&t, x.clone()), (&t, y.clone()), span)?);
                }
                Ok(Value::Parts(vec![Value::Parts(lanes)]))
            }
            (Value::Bool(x), Value::Bool(y), _) => Ok(Value::Bool(match op {
                BinOp::BitAnd => x & y,
                BinOp::BitOr => x | y,
                BinOp::BitXor => x ^ y,
                _ => return self.unknown(span),
            })),
            _ => self.unknown(span),
        }
    }

    fn compare(&mut self, op: BinOp, ty: &Ty, a: &Value, b: &Value, span: Span) -> Eval<bool> {
        if matches!(op, BinOp::Eq | BinOp::Ne) {
            return Ok(self.equal(ty, a, b, span)? == (op == BinOp::Eq));
        }
        let order = match (a, b) {
            (Value::Float(x), Value::Float(y)) => x.partial_cmp(y),
            (Value::Slice(x), Value::Slice(y)) => {
                Some(self.bytes(x, span)?.cmp(&self.bytes(y, span)?))
            }
            _ => match (self.number(ty, a), self.number(ty, b)) {
                (Some(x), Some(y)) => Some(x.cmp(&y)),
                _ => return self.unknown(span),
            },
        };
        Ok(order.is_some_and(|o| match op {
            BinOp::Lt => o.is_lt(),
            BinOp::Le => o.is_le(),
            BinOp::Gt => o.is_gt(),
            _ => o.is_ge(),
        }))
    }

    fn convert(&mut self, kind: ConvKind, x: &'a TExpr, e: &TExpr) -> Eval<Value> {
        let v = self.expr(x)?;
        if let Ty::Ranged(r) = &e.ty {
            let info = &self.sigs.ranges[r.0];
            return match v.int() {
                Some(n) if info.holds(n) => Ok(v),
                Some(n) if kind == ConvKind::Sat => Ok(Value::Int(n.clamp(info.lo, info.max))),
                Some(n) => {
                    let what = format!(
                        "{n} is not one: a `{}` holds {} to {}",
                        info.name, info.lo, info.max
                    );
                    self.trap(("convert", what), e.span)
                }
                None => self.unknown(e.span),
            };
        }
        let Ty::Int(to) = &e.ty else {
            let v = match (&v, self.number(&x.ty, &v)) {
                (Value::Float(v), _) => Value::Float(round(&e.ty, *v)),
                (_, Some(n)) if matches!(e.ty, Ty::Float(_)) => Value::Float(match e.ty {
                    // One rounding, as C does it.
                    Ty::Float(FloatTy::F32) => f64::from(n as f32),
                    _ => n as f64,
                }),
                _ => v,
            };
            return Ok(v);
        };
        if let Value::Float(v) = v {
            let r = numbers::from_float(*to, kind, v);
            return self.number_of(r, false, e.span);
        }
        let Some(n) = self.number(&x.ty, &v) else {
            return self.unknown(e.span);
        };
        let mut over = false;
        let r = numbers::convert(*to, kind, n, &mut over);
        self.number_of(r, over, e.span)
    }

    // ---- calls

    /// The closure a value is, and the place of what it captured.
    fn function(&mut self, f: &'a TExpr) -> Eval<(usize, Option<Place>)> {
        match &f.ty {
            Ty::Fn(_) => match self.expr(f)? {
                Value::Fn(id, env) => Ok((id, env.map(|p| *p))),
                _ => self.unknown(f.span),
            },
            ty @ Ty::Struct(s) => {
                let at = self.place(f)?;
                if self.sigs.kept(ty).is_none() {
                    return Ok((s.0, Some(at)));
                }
                match self.at(&at) {
                    Some(Value::Kept(id, _)) => Ok((*id, Some(at.then(0)))),
                    _ => self.unknown(f.span),
                }
            }
            _ => self.unknown(f.span),
        }
    }

    fn call_closure(
        &mut self,
        id: usize,
        env: Option<Place>,
        args: Vec<Value>,
        span: Span,
    ) -> Eval<Value> {
        let info = &self.sigs.structs[id];
        let Some(c) = &info.closure else {
            return self.unknown(span);
        };
        let mut all = Vec::with_capacity(info.fields.len() + args.len());
        for (i, f) in info.fields.iter().enumerate() {
            let Some(env) = &env else {
                return self.unknown(span);
            };
            let at = env.clone().then(i);
            all.push(match f.ty {
                Ty::Ref(..) => self.read(&at, span)?,
                _ => Value::Ref(Box::new(at)),
            });
        }
        all.extend(args);
        self.call(c.f, all, span)
    }

    fn call_dyn(
        &mut self,
        i: usize,
        k: usize,
        (at, ty): (Place, Ty),
        args: Vec<Value>,
        span: Span,
    ) -> Eval<Value> {
        let f = &self.sigs.table_fns(i)[k];
        let Some(m) = self.sigs.table_fn(&ty, i, f) else {
            // `Show` of a value that the language writes by itself.
            let v = self.read(&at, span)?;
            self.show(&ty, &v, Form::Plain, span)?;
            return Ok(Value::Void);
        };
        let by_pointer = self.sigs.fns[m]
            .params
            .first()
            .is_some_and(|p| p.by_pointer());
        let me = match by_pointer {
            true => Value::Ref(Box::new(at)),
            false => self.read(&at, span)?,
        };
        let mut all = vec![me];
        all.extend(args);
        self.call(m, all, span)
    }

    fn call(&mut self, f: usize, args: Vec<Value>, span: Span) -> Eval<Value> {
        self.work(1, span)?;
        let info = &self.sigs.fns[f];
        let Some(body) = self.bodies.fns.get(&f) else {
            return self.unknown(span);
        };
        let body = body.get(self.sigs);
        if info.is_unsafe {
            return self.cannot(span, "is `unsafe`");
        }
        if self.frames.len() >= MAX_DEPTH {
            return self.stop(Why::Deep, span, format!("{MAX_DEPTH} calls were running"));
        }
        self.enter(Some(f), &body.locals, span);
        for ((id, p), v) in body.params.iter().zip(&info.params).zip(args) {
            self.frame().vals[*id] = v;
            let l = &body.locals[*id];
            if !l.by_ref && p.mode == ParamMode::Value && self.sigs.is_resource(&l.ty) {
                self.ends(Ending::Drop(*id));
            }
        }
        if let Some(c) = &body.contract {
            if !self.test(c)? {
                self.frames.pop();
                let what = format!("the contract of `{}` is not met", info.name);
                return self.trap(("contract", what), span);
            }
        }
        let flow = self.finish(&body.body)?;
        self.frames.pop();
        Ok(match flow {
            Flow::Return(v) => v,
            _ => match &info.ret {
                Ty::Res(..) => Value::Ok(Box::new(Value::Void)),
                _ => Value::Void,
            },
        })
    }
}

/// Whether an expression names a place in memory, and not a value just made.
fn is_place(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Local(_)
        | TExprKind::Global(_)
        | TExprKind::Stored(..)
        | TExprKind::Deref(_) => true,
        TExprKind::Field(b, _) => is_place(b),
        TExprKind::Index { base, .. } => base.ty.is_slice() || is_place(base),
        _ => false,
    }
}

/// A result as its type keeps it.
fn round(ty: &Ty, v: f64) -> f64 {
    match ty {
        Ty::Float(FloatTy::F32) => f64::from(v as f32),
        _ => v,
    }
}

/// The names that a pattern gives to the parts of a value it matches.
fn bind(p: &TPat, v: &Value, out: &mut Vec<(LocalId, Value)>) {
    match p {
        TPat::Bind(id) => out.push((*id, v.clone())),
        TPat::Variant(_, _, subs) => {
            for (i, p) in subs.iter().enumerate() {
                if let Some(v) = v.part(i) {
                    bind(p, v, out);
                }
            }
        }
        TPat::Some(p) | TPat::Ok(p) | TPat::Err(p) => {
            if let Some(v) = v.part(0) {
                bind(p, v, out);
            }
        }
        _ => {}
    }
}

/// The most a `usize` of the target holds, which the library gives for "no
/// position".
fn nowhere() -> i128 {
    IntTy::Usize.max()
}
