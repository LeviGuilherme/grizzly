//! Values with no name (Chapter 6). A value made in the middle of an
//! expression and only lent there, as `make()` in `size(make())` and in
//! `make()[0..2]`, is kept in a hidden variable of its block (`Stored`):
//! it ends with the block, as any variable does, so what it owns is
//! released, and `borrow` refuses a reference that outlives it.

use crate::ast::BinOp;
use crate::sigs::Sigs;
use crate::tast::{Builtin, FmtPart, Local, LocalId, TExpr, TExprKind, TFn, TStmt, TaskFn};
use crate::types::Ty;
use std::collections::HashMap;

/// The name the hidden variables have, which no program can write.
pub const NAME: &str = "#value";

/// Gives a hidden variable to every value the functions only lend.
pub fn keep(sigs: &Sigs, fns: &mut [TFn]) {
    for f in fns {
        let mut k = Keeper {
            sigs,
            locals: &mut f.locals,
            held: Vec::new(),
            shared: HashMap::new(),
        };
        k.block(&mut f.body);
    }
}

struct Keeper<'a> {
    sigs: &'a Sigs,
    locals: &'a mut Vec<Local>,
    /// The hidden variables of the block being walked.
    held: Vec<LocalId>,
    /// What each `Shared` value is read from the second time.
    shared: HashMap<u32, TExpr>,
}

/// Whether an expression names memory that outlives it.
fn is_place(e: &TExpr) -> bool {
    matches!(
        e.kind,
        TExprKind::Local(_)
            | TExprKind::Global(_)
            | TExprKind::Deref(_)
            | TExprKind::Stored(..)
            | TExprKind::Borrow(_)
            | TExprKind::ToDyn(_)
            | TExprKind::Error
            | TExprKind::Index { len: None, .. }
    )
}

/// Turns a value into its second reading: what the first one kept is there,
/// and the positions it checked are not checked again.
pub(crate) fn read_again(e: &mut TExpr) {
    match &mut e.kind {
        TExprKind::Stored(id, _) => e.kind = TExprKind::Local(*id),
        TExprKind::Field(b, _) | TExprKind::Deref(b) | TExprKind::Widen(b) => read_again(b),
        TExprKind::Index {
            base, idx, proven, ..
        } => {
            read_again(base);
            if let TExprKind::Within(x, ..) = &mut idx.kind {
                let x = std::mem::replace(&mut x.kind, TExprKind::Zero);
                idx.kind = x;
            }
            read_again(idx);
            *proven = true;
        }
        _ => {}
    }
}

/// The value whose memory a path of fields and positions is in.
fn root(e: &mut TExpr) -> &mut TExpr {
    let inside = matches!(
        e.kind,
        TExprKind::Field(..) | TExprKind::Index { len: Some(_), .. }
    );
    if !inside {
        return e;
    }
    match &mut e.kind {
        TExprKind::Field(b, _) | TExprKind::Index { base: b, .. } => root(b),
        _ => unreachable!("only a field and a position are inside a value"),
    }
}

impl Keeper<'_> {
    fn block(&mut self, stmts: &mut Vec<TStmt>) {
        let outer = std::mem::take(&mut self.held);
        stmts.iter_mut().for_each(|s| self.stmt(s));
        let held = std::mem::replace(&mut self.held, outer);
        if let Some(first) = held.first() {
            let span = self.locals[*first].span;
            stmts.insert(0, TStmt::Hold(held, span));
        }
    }

    fn stmt(&mut self, s: &mut TStmt) {
        match s {
            TStmt::Let(_, e, _)
            | TStmt::Expr(e, _)
            | TStmt::Discard(e, _)
            | TStmt::Return(Some(e), _) => self.expr(e),
            // The value is computed before the place is found.
            TStmt::Assign(p, _, v, _) => {
                self.expr(v);
                self.expr(p);
            }
            TStmt::If(c, then, els, _) => {
                self.expr(c);
                self.block(then);
                self.block(els);
            }
            TStmt::While(c, body, _) => {
                self.expr(c);
                self.block(body);
            }
            TStmt::For {
                start, end, body, ..
            } => {
                self.expr(start);
                self.expr(end);
                self.block(body);
            }
            TStmt::ForEach { iter, body, .. } => {
                self.expr(iter);
                self.block(body);
            }
            TStmt::Defer(inner, _) => self.stmt(inner),
            TStmt::Block(b, _) => self.block(b),
            TStmt::Switch {
                scrutinee, cases, ..
            } => {
                self.expr(scrutinee);
                cases.iter_mut().for_each(|c| self.block(&mut c.body));
            }
            TStmt::Return(None, _) | TStmt::Break(_) | TStmt::Continue(_) | TStmt::Hold(..) => {}
        }
    }

    /// A new hidden variable for the value of `e`.
    fn store(&mut self, e: &mut TExpr) -> LocalId {
        let id = self.locals.len();
        self.locals.push(Local {
            name: NAME.into(),
            ty: e.ty.clone(),
            mutable: false,
            c_name: format!("grz_v{id}"),
            by_ref: false,
            read_only: false,
            span: e.span,
            pool: false,
            global: false,
            part: None,
        });
        self.held.push(id);
        let value = std::mem::replace(
            e,
            TExpr {
                kind: TExprKind::Error,
                ty: e.ty.clone(),
                span: e.span,
                cval: None,
            },
        );
        e.kind = TExprKind::Stored(id, Box::new(value));
        id
    }

    /// Makes a value that can be read twice: what is not a variable, or a
    /// part of one at a position that has no effect, gets a variable.
    fn once(&mut self, e: &mut TExpr) {
        match &mut e.kind {
            TExprKind::Local(_) | TExprKind::Global(_) | TExprKind::Stored(..) => {}
            TExprKind::Field(b, _) => self.once(b),
            TExprKind::Index { base, idx, .. } => {
                self.once(base);
                self.once_position(idx);
            }
            TExprKind::Deref(b) => self.once(b),
            _ => {
                self.store(e);
            }
        }
    }

    fn once_position(&mut self, i: &mut TExpr) {
        match &mut i.kind {
            TExprKind::Int(_) => {}
            TExprKind::Widen(x) => self.once_position(x),
            TExprKind::Within(x, n, _) => {
                self.once_position(x);
                self.once(n);
            }
            _ => self.once(i),
        }
    }

    /// A value something will refer to.
    fn lend(&mut self, e: &mut TExpr) {
        let r = root(e);
        if !is_place(r) && r.ty != Ty::Void {
            self.store(r);
        }
    }

    /// A value only read, which nobody would release.
    fn read(&mut self, e: &mut TExpr) {
        let r = root(e);
        if self.sigs.is_resource(&r.ty) {
            self.lend(r);
        }
    }

    fn parts(&mut self, parts: &mut [FmtPart]) {
        for p in parts {
            if let FmtPart::Value(v, _) = p {
                self.expr(v);
                self.read(v);
            }
        }
    }

    fn expr(&mut self, e: &mut TExpr) {
        match &mut e.kind {
            TExprKind::Shared(n, b) => {
                let n = *n;
                self.expr(b);
                self.once(b);
                let first = (**b).clone();
                let mut again = first.clone();
                read_again(&mut again);
                self.shared.insert(n, again);
                *e = first;
            }
            TExprKind::SharedAgain(n) => {
                if let Some(again) = self.shared.get(n) {
                    *e = again.clone();
                }
            }
            TExprKind::Borrow(b) | TExprKind::ToDyn(b) => {
                self.expr(b);
                self.lend(b);
            }
            TExprKind::SliceOf { base, range, .. } => {
                self.expr(base);
                if matches!(base.ty, Ty::Array(..)) {
                    self.lend(base);
                } else {
                    self.read(base);
                }
                if let Some((l, h)) = range {
                    self.expr(l);
                    self.expr(h);
                }
            }
            TExprKind::Field(b, _)
            | TExprKind::Len(b)
            | TExprKind::EnumNumber(b)
            | TExprKind::Is(b, _) => {
                self.expr(b);
                self.read(b);
            }
            TExprKind::Index { base, idx, .. } => {
                self.expr(base);
                self.read(base);
                self.expr(idx);
            }
            TExprKind::Binary(op, a, b, _) => {
                self.expr(a);
                self.expr(b);
                if matches!(op, BinOp::Eq | BinOp::Ne) {
                    self.read(a);
                    self.read(b);
                }
            }
            // The task owns the value it is given.
            TExprKind::Builtin(
                Builtin::Task(TaskFn::Start | TaskFn::Interrupt | TaskFn::Sent),
                args,
            ) => {
                args.iter_mut().for_each(|a| self.expr(a));
            }
            TExprKind::Builtin(_, args) => {
                for a in args {
                    self.expr(a);
                    self.read(a);
                }
            }
            TExprKind::CallFn(f, args) => {
                self.expr(f);
                self.read(f);
                args.iter_mut().for_each(|a| self.expr(a));
            }
            TExprKind::Call(_, args)
            | TExprKind::CallSwap(_, args)
            | TExprKind::InitArray(args)
            | TExprKind::EnumValue(_, _, args) => args.iter_mut().for_each(|a| self.expr(a)),
            TExprKind::BitMethod(_, r, args) | TExprKind::DynCall(_, _, r, args) => {
                self.expr(r);
                args.iter_mut().for_each(|a| self.expr(a));
            }
            TExprKind::FormatInto(t, p, f) => {
                self.expr(t);
                self.expr(p);
                self.expr(f);
            }
            TExprKind::Within(a, b, _)
            | TExprKind::OrElse(a, b)
            | TExprKind::TryElse(a, b)
            | TExprKind::ParseNum(a, Some(b))
            | TExprKind::ParseRange(_, a, b) => {
                self.expr(a);
                self.expr(b);
            }
            TExprKind::OrElseBlock(a, body) | TExprKind::TryElseBlock(a, body) => {
                self.expr(a);
                self.block(body);
            }
            TExprKind::InitStruct(_, fields) => fields.iter_mut().for_each(|(_, x)| self.expr(x)),
            TExprKind::Print { parts, .. } => self.parts(parts),
            TExprKind::Assert { cond, msg, .. } => {
                self.expr(cond);
                self.parts(msg);
            }
            TExprKind::Deref(b)
            | TExprKind::ToFn(b)
            | TExprKind::Keep(b)
            | TExprKind::Stored(_, b)
            | TExprKind::Unary(_, b, _)
            | TExprKind::Widen(b)
            | TExprKind::Convert(_, b)
            | TExprKind::EnumFrom(_, b)
            | TExprKind::WrapSome(b)
            | TExprKind::WrapOk(b)
            | TExprKind::WrapErr(b)
            | TExprKind::Try(b)
            | TExprKind::Unwrap(b, _)
            | TExprKind::Checked(b)
            | TExprKind::Panic(b)
            | TExprKind::Take(b)
            | TExprKind::ParseNum(b, None) => self.expr(b),
            TExprKind::Int(_)
            | TExprKind::Float(_)
            | TExprKind::Bool(_)
            | TExprKind::Local(_)
            | TExprKind::Str(_)
            | TExprKind::Global(_)
            | TExprKind::Move(_)
            | TExprKind::Zero
            | TExprKind::Ask(..)
            | TExprKind::NoneValue
            | TExprKind::OkVoid
            | TExprKind::ValueParam(_)
            | TExprKind::Error => {}
        }
    }
}
