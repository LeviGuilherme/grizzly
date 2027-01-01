//! The statements of a body: declarations, blocks, `if`, loops, `try` and `defer`.

use super::*;
use crate::evaluate::Value;

/// Whether a list of statements returns on every path (FR-037).
pub(super) fn returns(stmts: &[TStmt]) -> bool {
    stmts.iter().any(|s| match s {
        TStmt::Return(..) => true,
        TStmt::Expr(e, _) => e.ends_program(),
        TStmt::Block(b, _) => returns(b),
        TStmt::If(_, t, e, _) => returns(t) && returns(e),
        TStmt::While(cond, body, _) => matches!(cond.kind, TExprKind::Bool(true)) && !breaks(body),
        TStmt::Switch { cases, .. } => cases.iter().all(|c| returns(&c.body)),
        _ => false,
    })
}

/// Whether a list of statements always leaves the place it is in: with
/// `return`, or with `break` or `continue` of an enclosing loop (FR-012).
pub(super) fn leaves(stmts: &[TStmt]) -> bool {
    stmts.iter().any(|s| match s {
        TStmt::Return(..) | TStmt::Break(_) | TStmt::Continue(_) => true,
        TStmt::Expr(e, _) => e.ends_program(),
        TStmt::Block(b, _) => leaves(b),
        TStmt::If(_, t, e, _) => leaves(t) && leaves(e),
        TStmt::While(cond, body, _) => matches!(cond.kind, TExprKind::Bool(true)) && !breaks(body),
        TStmt::Switch { cases, .. } => cases.iter().all(|c| leaves(&c.body)),
        _ => false,
    })
}

pub(super) fn breaks(stmts: &[TStmt]) -> bool {
    stmts.iter().any(|s| match s {
        TStmt::Break(_) => true,
        TStmt::Block(b, _) => breaks(b),
        TStmt::If(_, t, e, _) => breaks(t) || breaks(e),
        TStmt::Switch { cases, .. } => cases.iter().any(|c| breaks(&c.body)),
        _ => false,
    })
}

/// The first `return` of a body.
pub(super) fn returned(stmts: &[TStmt]) -> Option<Span> {
    stmts.iter().find_map(|s| match s {
        TStmt::Return(_, at) => Some(*at),
        TStmt::Block(b, _) | TStmt::While(_, b, _) => returned(b),
        TStmt::For { body, .. } | TStmt::ForEach { body, .. } => returned(body),
        TStmt::If(_, t, e, _) => returned(t).or_else(|| returned(e)),
        TStmt::Switch { cases, .. } => cases.iter().find_map(|c| returned(&c.body)),
        _ => None,
    })
}

/// `Text<auto> t = "abc";` and `List<u32, auto> xs = { 1, 2 };`: the type
/// with `auto` replaced by the size of the initial value, a byte string's
/// length or the number of elements of `{ ... }`. Anything else is left as
/// written, and resolving it refuses the `auto` with `E0216`.
pub(super) fn auto_counted(t: &crate::ast::TypeExpr, init: Option<&Expr>) -> crate::ast::TypeExpr {
    use crate::ast::{TypeExpr, TypeKind};
    let TypeKind::Generic(m, name, args) = &t.kind else {
        return t.clone();
    };
    let size = match init.map(|e| &e.kind) {
        Some(ExprKind::Str(b)) => Some(b.len()),
        Some(ExprKind::InitList(items)) => Some(items.len()),
        _ => None,
    };
    // An empty value gives no capacity: the `auto` stays, and is refused.
    let Some(size) = size.filter(|n| *n > 0) else {
        return t.clone();
    };
    let args = args
        .iter()
        .map(|a| match &a.kind {
            TypeKind::Named(None, n) if n == "auto" => TypeExpr {
                kind: TypeKind::Value(Box::new(Expr {
                    kind: ExprKind::Int(size as u128),
                    span: a.span,
                    paren: false,
                })),
                span: a.span,
            },
            _ => a.clone(),
        })
        .collect();
    TypeExpr {
        kind: TypeKind::Generic(m.clone(), name.clone(), args),
        span: t.span,
    }
}

impl Checker<'_> {
    pub(super) fn declare(&mut self, name: &str, ty: Ty, mutable: bool, span: Span) -> LocalId {
        let base = match name.strip_prefix('#') {
            Some(made) => format!("grz_{made}"),
            None => c_ident(name),
        };
        let n = self.c_names.entry(base.clone()).or_insert(0);
        let c_name = if *n == 0 {
            base.clone()
        } else {
            format!("{base}_{n}")
        };
        *n += 1;
        if crate::names::is_on() {
            let ty = ty.clone();
            crate::names::record(span, crate::names::Def::Local { decl: span, ty });
        }
        self.locals.push(Local {
            name: name.to_string(),
            ty,
            mutable,
            c_name,
            by_ref: false,
            read_only: false,
            span,
            pool: false,
            global: false,
            part: None,
        });
        let id = self.locals.len() - 1;
        self.scopes
            .last_mut()
            .expect("a scope is always open")
            .push((name.to_string(), id));
        id
    }

    pub(super) fn declare_checked(
        &mut self,
        name: &str,
        span: Span,
        ty: Ty,
        mutable: bool,
    ) -> LocalId {
        if self
            .scopes
            .last()
            .is_some_and(|s| s.iter().any(|(n, _)| n == name))
        {
            self.diags.push(
                Diagnostic::new("E0102", span, format!("`{name}` is declared twice"))
                    .label("a second declaration in the same block"),
            );
        }
        self.declare(name, ty, mutable, span)
    }

    /// `declare_checked` for a name that may be bound to a reference to one
    /// value: the variable holds the value behind a pointer, as a `ref`
    /// parameter does, and names the place for its whole life (Chapter 6).
    pub(super) fn declare_bound(
        &mut self,
        name: &str,
        span: Span,
        ty: Ty,
        mutable: bool,
    ) -> LocalId {
        let Ty::Ref(inner, write) = ty else {
            return self.declare_checked(name, span, ty, mutable);
        };
        let id = self.declare_checked(name, span, *inner, true);
        let l = &mut self.locals[id];
        l.by_ref = true;
        l.read_only = !write;
        id
    }

    pub(super) fn block(&mut self, b: &ast::Block, new_scope: bool) -> Vec<TStmt> {
        if new_scope {
            self.scopes.push(Vec::new());
        }
        let outer = std::mem::take(&mut self.held);
        let mut out: Vec<TStmt> = b.stmts.iter().filter_map(|s| self.stmt(s)).collect();
        let held = std::mem::replace(&mut self.held, outer);
        if !held.is_empty() {
            out.insert(0, TStmt::Hold(held, b.span));
        }
        if new_scope {
            self.scopes.pop();
        }
        out
    }

    pub(super) fn scoped_block(&mut self, b: &ast::Block) -> Vec<TStmt> {
        self.block(b, true)
    }

    /// The condition of `if` or `while`. Its patterns may declare names,
    /// which the caller has opened a scope for.
    pub(super) fn cond(&mut self, e: &Expr) -> TExpr {
        self.allow_bind = true;
        let t = self.expr(e, Some(&Ty::Bool));
        self.allow_bind = false;
        if t.ty != Ty::Bool && !t.ty.is_error() {
            self.diags.push(
                Diagnostic::new(
                    "E0204",
                    e.span,
                    format!("a condition must be `bool`, found `{}`", self.tyname(&t.ty)),
                )
                .help("compare it explicitly, as in `n != 0`"),
            );
        }
        t
    }

    pub(super) fn stmt(&mut self, s: &Stmt) -> Option<TStmt> {
        let before = self.diags.list.len();
        let t = self.stmt_of(s);
        self.told_at_use(s, before);
        t
    }

    fn stmt_of(&mut self, s: &Stmt) -> Option<TStmt> {
        Some(match s {
            Stmt::Let {
                ty,
                is_const,
                name,
                name_span,
                init,
                els,
                span,
            } => {
                let kept = ty.as_ref().zip(init.as_ref());
                let kept = kept.and_then(|(t, e)| self.counted_closure(t, e, els.as_ref()));
                if let Some(v) = kept {
                    let v = self.consume(v);
                    let id = self.declare_checked(name, *name_span, v.ty.clone(), !*is_const);
                    return Some(TStmt::Let(id, v, *span));
                }
                let counted = ty.as_ref().map(|t| auto_counted(t, init.as_ref()));
                let declared = counted.as_ref().map(|t| {
                    let r = crate::sigs::resolve_held_type(
                        self.sigs,
                        self.module,
                        self.owner.as_ref(),
                        &self.env,
                        t,
                        false,
                        &mut self.diags,
                    );
                    // `const T[] x`: a slice that only reads.
                    if *is_const {
                        r.read_only()
                    } else {
                        r
                    }
                });
                let Some(init) = init else {
                    let label = match &declared {
                        None => "give it a value: `auto` takes the type from it".to_string(),
                        Some(t) => match self.starting_value(t) {
                            Some(v) => {
                                // The type as it was written, unless a length
                                // after the name, as in C, is part of it.
                                let written = ty
                                    .as_ref()
                                    .filter(|w| w.span.hi <= name_span.lo)
                                    .map(|_| self.source_text(span.lo, *name_span))
                                    .unwrap_or_else(|| self.tyname(t));
                                format!("give it a value, as in `{written} {name} = {v};`")
                            }
                            None => "give it a value".to_string(),
                        },
                    };
                    self.diags.push(
                        Diagnostic::new(
                            "E0209",
                            *name_span,
                            format!("variable `{name}` has no initial value"),
                        )
                        .label(label),
                    );
                    let t = declared.unwrap_or(Ty::Error);
                    self.declare_checked(name, *name_span, t, !*is_const);
                    return None;
                };
                // A reference to one value, bound once (Chapter 6, rule 4).
                if let Some(rt) = declared.as_ref().filter(|t| is_ref_ty(t)) {
                    let rt = rt.clone();
                    let value = match els {
                        Some(els) => self.or_else(init, els, Some(&rt)),
                        None => self.ref_value(init, &rt),
                    };
                    let id = self.declare_bound(name, *name_span, rt.clone(), false);
                    return Some(TStmt::Let(id, value, *span));
                }
                let value = match (&declared, els) {
                    (_, Some(els)) => {
                        let v = self.or_else(init, els, declared.as_ref());
                        self.consume(v)
                    }
                    (Some(t), None) => {
                        let v = self.expr(init, Some(t));
                        let v = self.coerce(v, t, init.span);
                        self.consume(v)
                    }
                    (None, None) => {
                        let v = self.expr(init, None);
                        if v.ty == Ty::Void {
                            self.diags.error(
                                "E0201",
                                init.span,
                                "this expression has no value to store",
                            );
                        }
                        self.consume(v)
                    }
                };
                let t = declared.unwrap_or_else(|| value.ty.clone());
                let is_str = t == Ty::str();
                let id = self.declare_checked(name, *name_span, t, !*is_const);
                if let (true, TExprKind::Str(text)) = (is_str, &value.kind) {
                    self.literals.insert(id, text.clone());
                }
                TStmt::Let(id, value, *span)
            }
            Stmt::Assign {
                target,
                op,
                value,
                els,
                span,
            } => {
                let mut place = self.place(target);
                let ty = place.ty.clone();
                if let (Some(op), None) = (op, els) {
                    if matches!(ty, Ty::Struct(_) | Ty::Enum(_) | Ty::Param(..)) {
                        let v = self.combined(*op, &mut place, value, *span);
                        return Some(TStmt::Assign(place, None, v, *span));
                    }
                }
                let v = match op {
                    None if els.is_some() => {
                        let els = els.as_ref().expect("checked above");
                        let v = self.or_else(value, els, Some(&ty));
                        self.consume(v)
                    }
                    Some(_) if els.is_some() => {
                        self.diags.error(
                            "E0201",
                            value.span,
                            "`else` goes after `=`, not after a compound assignment",
                        );
                        self.expr(value, None)
                    }
                    None => {
                        let v = self.expr(value, Some(&ty));
                        let v = self.coerce(v, &ty, value.span);
                        self.consume(v)
                    }
                    Some(op) => {
                        let v = self.compound(*op, &place, value);
                        match self.narrow(&place) {
                            // The result is any number of the type.
                            Some((owner, i)) if !v.ty.is_error() => {
                                let mut any = place.clone();
                                any.kind = TExprKind::Error;
                                any.span = *span;
                                match self.for_field(any, &owner, i, *span).ty.is_error() {
                                    true => error_expr(*span),
                                    false => v,
                                }
                            }
                            _ => v,
                        }
                    }
                };
                let v = match self.narrow(&place) {
                    Some((owner, i)) if op.is_none() => self.for_field(v, &owner, i, value.span),
                    _ => v,
                };
                TStmt::Assign(place, op.map(|o| (o, ArithMode::Checked)), v, *span)
            }
            Stmt::Expr(e) => {
                if let Some(set) = self.set_part(e) {
                    return self.stmt_of(&set);
                }
                let t = self.expr(e, None);
                if t.ty != Ty::Void && !t.ty.is_error() {
                    self.unused(&t, e.span);
                }
                TStmt::Expr(t, e.span)
            }
            Stmt::TryElse(inner, els, span) => {
                let t = self.try_else_stmt(inner, *span, els);
                if t.ty != Ty::Void && !t.ty.is_error() {
                    self.unused(&t, *span);
                }
                TStmt::Expr(t, *span)
            }
            Stmt::Discard(e, span) => {
                let t = self.expr(e, None);
                if t.ty == Ty::Void {
                    self.diags
                        .error("E0201", e.span, "this expression has no value to discard");
                }
                let t = self.consume(t);
                self.forgotten(&t, e.span);
                TStmt::Discard(t, *span)
            }
            Stmt::ForEach {
                var,
                var_span,
                iter,
                body,
                span,
            } => {
                if let Some(all) = self.parts(iter, (var, *var_span), body, *span) {
                    return Some(all);
                }
                let it = self.expr(iter, None);
                if let Some(elem) = self.item_of(&it.ty) {
                    return self.for_items((var, *var_span), it, elem, body, *span);
                }
                // A `for` over a list walks a view of it that a hidden
                // variable holds until the loop ends, so the list is frozen
                // for the whole loop (Chapter 16).
                let mut hidden = None;
                // Any other slice that is not a variable, and an array
                // inside an element of a slice, are held the same way: what
                // they point into is frozen for the whole loop too. A slice
                // of a variable's own array needs no hold: its memory lives
                // as long as the variable.
                let held = match (&it.ty, &it.kind) {
                    (Ty::Slice(..), TExprKind::Local(_)) => false,
                    (Ty::Slice(..), TExprKind::SliceOf { base, .. }) => {
                        !matches!(base.ty, Ty::Array(..)) || in_slice_element(base)
                    }
                    (Ty::Slice(..), _) => true,
                    (Ty::Array(..), _) => in_slice_element(&it),
                    _ => false,
                };
                // A map that is not a place, such as a call, is computed once
                // for its pairs and for the places to go over.
                let has_holes = matches!(&it.ty,
                    Ty::Struct(s) if self.sigs.structs[s.0].holes.is_some());
                let (it, again) = if has_holes && !is_place_expr(&it) {
                    let n = self.shared.get();
                    self.shared.set(n + 1);
                    let (ty, at) = (it.ty.clone(), it.span);
                    (
                        texpr(TExprKind::Shared(n, Box::new(it)), ty.clone(), at),
                        texpr(TExprKind::SharedAgain(n), ty, at),
                    )
                } else {
                    (it.clone(), it)
                };
                let view = if self.walk_elem(&it.ty).is_some() {
                    Some(self.seq_view(it.clone(), false))
                } else if held {
                    Some(match it.ty.clone() {
                        Ty::Array(t, _) => texpr(
                            TExprKind::SliceOf {
                                base: Box::new(it.clone()),
                                range: None,
                                mutable: false,
                                cut: false,
                            },
                            Ty::Slice(t, View::Const),
                            it.span,
                        ),
                        _ => it.clone(),
                    })
                } else {
                    None
                };
                let gone = self.holes_view(&again);
                let mut holes = None;
                let it = match view {
                    Some(view) => {
                        self.scopes.push(Vec::new());
                        if let Some(view) = gone {
                            let id = self.declare("#holes", view.ty.clone(), false, *span);
                            self.locals[id].c_name = format!("grz_holes{id}");
                            holes = Some((id, view));
                        }
                        let id = self.declare("#for", view.ty.clone(), false, *span);
                        self.locals[id].c_name = format!("grz_for{id}");
                        let (ty, vspan) = (view.ty.clone(), view.span);
                        hidden = Some((id, view));
                        texpr(TExprKind::Local(id), ty, vspan)
                    }
                    None => it,
                };
                let elem = match &it.ty {
                    Ty::Array(t, _) | Ty::Slice(t, _) => (**t).clone(),
                    Ty::Error => Ty::Error,
                    other => {
                        self.diags.push(
                            Diagnostic::new(
                                "E0201",
                                iter.span,
                                format!(
                                    "`for` goes through an array, a slice or an iterator, found `{}`",
                                    self.tyname(other)
                                ),
                            )
                            .help("for a range of numbers, write `for (i in 0..n)`"),
                        );
                        Ty::Error
                    }
                };
                if self.sigs.is_resource(&elem) {
                    self.diags.error(
                        "E0201",
                        iter.span,
                        "`for` cannot copy the elements of an array of resources",
                    );
                }
                self.scopes.push(Vec::new());
                let id = self.declare(var, elem, false, *var_span);
                self.loops += 1;
                let b = self.scoped_block(body);
                self.loops -= 1;
                self.scopes.pop();
                let each = TStmt::ForEach {
                    var: id,
                    iter: it,
                    holes: holes.as_ref().map(|(id, _)| *id),
                    body: b,
                    span: *span,
                };
                match hidden {
                    Some((h, view)) => {
                        self.scopes.pop();
                        let mut all = vec![TStmt::Let(h, view, *span)];
                        all.extend(holes.map(|(id, view)| TStmt::Let(id, view, *span)));
                        all.push(each);
                        TStmt::Block(all, *span)
                    }
                    None => each,
                }
            }
            Stmt::If {
                cond,
                then,
                els,
                span,
            } => {
                self.scopes.push(Vec::new());
                let (c, late) = self.asking(|s| s.cond(cond));
                match self.known(&c) {
                    Some(Value::Bool(true)) => {
                        self.keeps(then.span);
                        let t = self.late(late, |s| s.scoped_block(then));
                        self.scopes.pop();
                        els.iter().for_each(|s| self.leaves_out_else(s));
                        // `is some x` gives `x` its value where it runs.
                        return Some(match binds(&c) {
                            true => TStmt::If(c, t, Vec::new(), *span),
                            false => TStmt::Block(t, *span),
                        });
                    }
                    Some(Value::Bool(false)) => {
                        self.leaves_out(then, &[]);
                        self.scopes.pop();
                        let e = match els.as_deref() {
                            None => Vec::new(),
                            Some(Stmt::Block(b)) => {
                                self.keeps(b.span);
                                self.late(late, |s| s.scoped_block(b))
                            }
                            Some(other) => {
                                if let Stmt::If { span, .. } = other {
                                    self.keeps(*span);
                                }
                                let e = self.late(late, |s| s.stmt(other));
                                e.into_iter().collect()
                            }
                        };
                        return Some(TStmt::Block(e, *span));
                    }
                    None if late && self.waits() => {
                        self.where_it_is(cond, |s| s.waits_for_copy(then, &[]));
                        self.scopes.pop();
                        els.iter().for_each(|s| self.waits_for_copy_else(s));
                        return Some(TStmt::Block(Vec::new(), *span));
                    }
                    _ => {}
                }
                let t = self.late(late, |s| s.scoped_block(then));
                self.scopes.pop();
                let e = match els {
                    None => Vec::new(),
                    Some(s) => match s.as_ref() {
                        Stmt::Block(b) => self.late(late, |s| s.scoped_block(b)),
                        other => {
                            let e = self.late(late, |s| s.stmt(other));
                            e.into_iter().collect()
                        }
                    },
                };
                TStmt::If(c, t, e, *span)
            }
            Stmt::While { cond, body, span } => {
                self.scopes.push(Vec::new());
                let c = self.cond(cond);
                self.loops += 1;
                let b = self.scoped_block(body);
                self.loops -= 1;
                self.scopes.pop();
                TStmt::While(c, b, *span)
            }
            Stmt::Switch {
                scrutinee,
                cases,
                span,
            } => self.switch(scrutinee, cases, *span),
            Stmt::Select {
                cases,
                default,
                span,
            } => self.select(cases, default.as_ref(), *span),
            Stmt::For {
                var,
                var_span,
                rev,
                start,
                end,
                step,
                body,
                span,
            } => {
                let (s, e) = self.pair(start, end, None);
                let ty = match &s.ty {
                    Ty::Int(i) => *i,
                    Ty::Error => IntTy::I32,
                    other => {
                        self.diags.error(
                            "E0201",
                            start.span,
                            format!(
                                "the bounds of `for` must be integers, found `{}`",
                                self.tyname(other)
                            ),
                        );
                        IntTy::I32
                    }
                };
                let step_v = match step {
                    None => 1,
                    Some(st) => {
                        let t = self.expr(st, Some(&Ty::Int(ty)));
                        match t.cval {
                            Some(v) if v > 0 && t.ty == Ty::Int(ty) => v as u64,
                            _ => {
                                self.diags.push(
                                    Diagnostic::new(
                                        "E0201",
                                        st.span,
                                        "the step of `by` must be a positive integer constant",
                                    )
                                    .label(format!(
                                        "expected a constant `{}` above zero",
                                        ty.name()
                                    )),
                                );
                                1
                            }
                        }
                    }
                };
                self.scopes.push(Vec::new());
                let id = self.declare(var, Ty::Int(ty), false, *var_span);
                self.loops += 1;
                let b = self.scoped_block(body);
                self.loops -= 1;
                self.scopes.pop();
                TStmt::For {
                    var: id,
                    ty,
                    rev: *rev,
                    start: s,
                    end: e,
                    step: step_v,
                    body: b,
                    span: *span,
                }
            }
            Stmt::Break(sp) | Stmt::Continue(sp) => {
                if self.defer_at == Some(self.loops) {
                    let what = if matches!(s, Stmt::Break(_)) {
                        "break"
                    } else {
                        "continue"
                    };
                    self.defer_leaves(what, *sp);
                } else if self.loops == 0 {
                    let what = if matches!(s, Stmt::Break(_)) {
                        "break"
                    } else {
                        "continue"
                    };
                    if self.leaves_closure(what, *sp) {
                        return None;
                    }
                    self.diags
                        .error("E0002", *sp, "`break` and `continue` only go inside a loop");
                }
                if matches!(s, Stmt::Break(_)) {
                    TStmt::Break(*sp)
                } else {
                    TStmt::Continue(*sp)
                }
            }
            Stmt::Return(value, sp) => {
                if self.defer_at.is_some() {
                    self.defer_leaves("return", *sp);
                }
                let ret = self.ret.clone();
                match value {
                    None if matches!(&ret, Ty::Res(t, _) if **t == Ty::Void) => {
                        TStmt::Return(Some(texpr(TExprKind::OkVoid, ret.clone(), *sp)), *sp)
                    }
                    None => {
                        if ret != Ty::Void && !ret.is_error() {
                            self.diags.error(
                                "E0201",
                                *sp,
                                format!(
                                    "this function returns `{}`: give a value",
                                    self.tyname(&ret)
                                ),
                            );
                        }
                        TStmt::Return(None, *sp)
                    }
                    Some(v) if self.closure.as_ref().is_some_and(|c| c.infer) => {
                        let t = self.expr(v, None);
                        if let Some(c) = &mut self.closure {
                            c.infer = false;
                        }
                        self.ret = t.ty.clone();
                        let t = self.consume(t);
                        TStmt::Return(Some(t), *sp)
                    }
                    Some(v) if self.counts.is_some() => {
                        let t = self.count_returned(v);
                        TStmt::Return(Some(t), *sp)
                    }
                    Some(v) => {
                        // In a template, what gives nothing for this `T`.
                        if ret == Ty::Void && self.env.template.is_some() {
                            let t = self.expr(v, None);
                            if t.ty != Ty::Void && !t.ty.is_error() {
                                self.unused(&t, v.span);
                            }
                            let stmts = vec![TStmt::Expr(t, v.span), TStmt::Return(None, *sp)];
                            return Some(TStmt::Block(stmts, *sp));
                        }
                        if ret == Ty::Void {
                            self.diags
                                .error("E0201", v.span, "a `void` function returns no value");
                            return Some(TStmt::Return(None, *sp));
                        }
                        if is_ref_ty(&ret) {
                            let t = self.ref_value(v, &ret);
                            return Some(TStmt::Return(Some(t), *sp));
                        }
                        let t = self.expr(v, Some(&ret));
                        let t = self.coerce(t, &ret, v.span);
                        let t = self.consume(t);
                        TStmt::Return(Some(t), *sp)
                    }
                }
            }
            Stmt::Block(b) => {
                let body = self.scoped_block(b);
                TStmt::Block(body, b.span)
            }
            Stmt::Defer(inner, sp) => {
                if matches!(**inner, Stmt::Let { .. } | Stmt::Defer(..)) {
                    self.diags.error(
                        "E0201",
                        *sp,
                        "a `defer` runs a statement that does something, not a declaration",
                    );
                }
                let saved = self.defer_at.replace(self.loops);
                let t = self.stmt(inner);
                self.defer_at = saved;
                TStmt::Defer(Box::new(t?), *sp)
            }
        })
    }

    /// A `defer` whose statement would leave the block it runs in.
    pub(super) fn defer_leaves(&mut self, what: &str, span: Span) {
        self.diags.push(
            Diagnostic::new(
                "E0201",
                span,
                format!("a `defer` cannot leave with `{what}`"),
            )
            .label("it runs while the block is already leaving"),
        );
    }

    /// Whether `{}` writes a value of the type by itself, with no `show`.
    pub(super) fn printable_plain(&self, ty: &Ty) -> bool {
        ty.is_numeric() || *ty == Ty::str() || self.printable(ty)
    }

    /// Whether `{}` can write a value of the type: numbers, `bool`, letters,
    /// text, and enums whose data is all of these.
    pub(super) fn printable(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Int(_) | Ty::Float(_) | Ty::Bool | Ty::Rune => true,
            Ty::Slice(..) => *ty == Ty::str(),
            Ty::Enum(e) => self.sigs.enums[e.0]
                .variants
                .iter()
                .all(|v| v.fields.iter().all(|f| self.printable(&f.ty))),
            _ => false,
        }
    }

    /// `value else fallback` and `value else { ... }`, where `value` is an
    /// optional (FR-012). `want` is the type declared for the result.
    pub(super) fn or_else(&mut self, value: &Expr, els: &OrElse, want: Option<&Ty>) -> TExpr {
        if let ExprKind::Try(inner) = &value.kind {
            return self.try_else(inner, value.span, els, want);
        }
        let hint = want.map(|t| Ty::Opt(Box::new(t.clone())));
        let v = self.expr(value, hint.as_ref());
        if v.ty.is_error() {
            if let OrElse::Block(b) = els {
                self.scoped_block(b);
            }
            return error_expr(value.span);
        }
        let Ty::Opt(inner) = v.ty.clone() else {
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    value.span,
                    format!("a `{}` is never missing", self.tyname(&v.ty)),
                )
                .label("`else` follows an optional")
                .help("remove the `else`"),
            );
            if let OrElse::Block(b) = els {
                self.scoped_block(b);
            }
            return error_expr(value.span);
        };
        let ty = want.cloned().unwrap_or_else(|| (*inner).clone());
        let span = value.span;
        if *inner != ty {
            // The value inside must widen to the declared type.
            let probe = texpr(TExprKind::Error, (*inner).clone(), span);
            if self.coerce(probe, &ty, span).ty.is_error() {
                return error_expr(span);
            }
        }
        let opt = v;
        match els {
            OrElse::Value(fallback) => {
                let f = if is_ref_ty(&ty) {
                    self.ref_value(fallback, &ty)
                } else {
                    let f = self.expr(fallback, Some(&ty));
                    self.coerce(f, &ty, fallback.span)
                };
                texpr(TExprKind::OrElse(Box::new(opt), Box::new(f)), ty, span)
            }
            OrElse::Block(b) => {
                let body = self.scoped_block(b);
                if !leaves(&body) {
                    self.diags.push(
                        Diagnostic::new("E0201", b.span, "this `else` block reaches its end")
                            .label("it must leave with `return`, `break`, `continue` or `panic`")
                            .help("or give a value instead: `else value;`"),
                    );
                }
                texpr(TExprKind::OrElseBlock(Box::new(opt), body), ty, span)
            }
        }
    }

    /// `try e`, `try e else value` and `try e else { ... }`: the error
    /// unions inside `e` are unwrapped. `returns` when the error leaves the
    /// function (research.md R7).
    pub(super) fn try_operand(
        &mut self,
        inner: &Expr,
        span: Span,
        returns: bool,
        want: Option<&Ty>,
    ) -> TExpr {
        let kw = Span::new(span.file, span.lo as usize, span.lo as usize + 3);
        let saved = self.try_ctx.replace(TryCtx {
            returns,
            count: 0,
            kw,
            reported: false,
        });
        let t = self.expr(inner, want);
        let ctx = std::mem::replace(&mut self.try_ctx, saved).expect("set above");
        if ctx.count == 0 && !t.ty.is_error() {
            self.diags.push(
                Diagnostic::new("E0201", kw, "nothing in this `try` can fail")
                    .label(format!("`{}` is not an error union", self.tyname(&t.ty)))
                    .help("remove the `try`"),
            );
            return error_expr(span);
        }
        t
    }

    /// `try e else { ... }` as a statement: when `e` gives no value, the
    /// block may also reach its end, and the statement after it runs
    /// (Chapter 17).
    pub(super) fn try_else_stmt(&mut self, inner: &Expr, span: Span, els: &OrElse) -> TExpr {
        let v = self.try_operand(inner, span, false, None);
        if let OrElse::Block(b) = els {
            if v.ty == Ty::Void {
                let body = self.scoped_block(b);
                return texpr(TExprKind::TryElseBlock(Box::new(v), body), Ty::Void, span);
            }
        }
        self.try_else_with(v, span, els, None)
    }

    pub(super) fn try_else(
        &mut self,
        inner: &Expr,
        span: Span,
        els: &OrElse,
        want: Option<&Ty>,
    ) -> TExpr {
        let v = self.try_operand(inner, span, false, want);
        self.try_else_with(v, span, els, want)
    }

    pub(super) fn try_else_with(
        &mut self,
        v: TExpr,
        span: Span,
        els: &OrElse,
        want: Option<&Ty>,
    ) -> TExpr {
        if v.ty.is_error() {
            if let OrElse::Block(b) = els {
                self.scoped_block(b);
            }
            return error_expr(span);
        }
        let ty = want.cloned().unwrap_or_else(|| v.ty.clone());
        let v = self.coerce(v, &ty, span);
        match els {
            OrElse::Value(fallback) => {
                let f = self.expr(fallback, Some(&ty));
                let f = self.coerce(f, &ty, fallback.span);
                texpr(TExprKind::TryElse(Box::new(v), Box::new(f)), ty, span)
            }
            OrElse::Block(b) => {
                let body = self.scoped_block(b);
                if !leaves(&body) {
                    self.diags.push(
                        Diagnostic::new("E0201", b.span, "this `else` block reaches its end")
                            .label("it must leave with `return`, `break`, `continue` or `panic`")
                            .help("or give a value instead: `else value;`"),
                    );
                }
                texpr(TExprKind::TryElseBlock(Box::new(v), body), ty, span)
            }
        }
    }

    /// An error union met inside a `try`: its value, and its error handled
    /// as the `try` says.
    pub(super) fn unwrap(&mut self, t: TExpr) -> TExpr {
        let Ty::Res(ok, err) = t.ty.clone() else {
            return t;
        };
        let span = t.span;
        let ctx = self.try_ctx.as_mut().expect("inside a try");
        ctx.count += 1;
        let (returns, kw, reported) = (ctx.returns, ctx.kw, ctx.reported);
        let mut wrap = None;
        if returns {
            let fname = match self.around() {
                Some(f) => self.sigs.fns[f].name.clone(),
                None => "a constant".into(),
            };
            match self.ret.clone() {
                Ty::Res(_, mine) if mine == err => {}
                Ty::Res(_, mine) => {
                    let Ty::Enum(e) = *mine else {
                        return error_expr(span);
                    };
                    let info = &self.sigs.enums[e.0];
                    let carriers: Vec<usize> = info
                        .variants
                        .iter()
                        .enumerate()
                        .filter(|(_, v)| v.fields.len() == 1 && v.fields[0].ty == *err)
                        .map(|(i, _)| i)
                        .collect();
                    if carriers.len() == 1 {
                        wrap = Some(carriers[0]);
                    } else if !reported {
                        let names: Vec<String> = carriers
                            .iter()
                            .map(|i| format!("`{}.{}`", info.name, info.variants[*i].name))
                            .collect();
                        let note = if names.is_empty() {
                            format!(
                                "no variant of `{}` carries a `{}`",
                                info.name,
                                self.tyname(&err)
                            )
                        } else {
                            format!("more than one variant carries it: {}", names.join(", "))
                        };
                        let d = Diagnostic::new(
                            "E0605",
                            kw,
                            format!(
                                "`try` needs a function that returns `{}`, and `{fname}` returns `{}`",
                                self.tyname(&err),
                                self.tyname(&mine)
                            ),
                        )
                        .label(format!("`{fname}` cannot pass this error on as it is"))
                        .note(note)
                        .help("give the error type one variant that carries it, or convert it with `try ... else` or `switch`");
                        self.diags.push(d);
                        self.try_ctx.as_mut().expect("inside a try").reported = true;
                    }
                }
                other => {
                    if !reported && !other.is_error() {
                        let d = Diagnostic::new(
                            "E0605",
                            kw,
                            format!(
                                "`try` needs a function that returns `{}`, and `{fname}` returns `{}`",
                                self.tyname(&err),
                                self.tyname(&other)
                            ),
                        )
                        .label(format!("`{fname}` has nowhere to pass the error"))
                        .help(format!(
                            "declare `{}!{} {fname}()`, or handle the error with `try ... else`",
                            self.tyname(&other),
                            self.tyname(&err)
                        ));
                        self.diags.push(d);
                        self.try_ctx.as_mut().expect("inside a try").reported = true;
                    }
                }
            }
        }
        texpr(TExprKind::Unwrap(Box::new(t), wrap), *ok, span)
    }

    /// `panic(text)`: a trap for a defect only the program recognizes
    /// (Chapter 12).
    pub(super) fn panic(&mut self, args: &[Expr], span: Span) -> TExpr {
        if args.len() != 1 {
            self.diags
                .error("E0205", span, "`panic` takes one text, the message");
            self.args_only(args);
            return error_expr(span);
        }
        let t = self.expr(&args[0], Some(&Ty::str()));
        let t = self.coerce(t, &Ty::str(), args[0].span);
        if t.ty.is_error() {
            return error_expr(span);
        }
        texpr(TExprKind::Panic(Box::new(t)), Ty::Void, span)
    }

    /// `assert(cond)` or `assert(cond, format, values...)`: a `panic` with the
    /// condition as written in place of the message (Chapter 20). Names that
    /// the condition's patterns declare are seen only inside the condition.
    pub(super) fn assert(&mut self, args: &[Expr], span: Span) -> TExpr {
        let Some(first) = args.first() else {
            self.diags.error(
                "E0205",
                span,
                "`assert` takes a condition, then an optional format and its values",
            );
            return error_expr(span);
        };
        self.scopes.push(Vec::new());
        let cond = self.cond(first);
        self.scopes.pop();
        let msg = if args.len() > 1 {
            let m = self.print(true, &args[1..], span);
            match m.kind {
                TExprKind::Print { parts, .. } => Some(parts),
                _ => None,
            }
        } else {
            Some(Vec::new())
        };
        let (Some(msg), false) = (msg, cond.ty.is_error()) else {
            return error_expr(span);
        };
        let file = self.sources.file(first.span.file);
        let text = file.text[first.span.lo as usize..first.span.hi as usize]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        texpr(
            TExprKind::Assert {
                cond: Box::new(cond),
                text: text.into_bytes(),
                msg,
            },
            Ty::Void,
            span,
        )
    }

    /// The struct and the number of a field of bits.
    fn narrow(&self, place: &TExpr) -> Option<(Ty, usize)> {
        let TExprKind::Field(b, i) = &place.kind else {
            return None;
        };
        self.sigs.field_bits(&b.ty, *i).map(|_| (b.ty.clone(), *i))
    }

    /// `a op= b` on a type that declares `Add`, `Sub` or `Mul`: `a = a op b`,
    /// with the positions inside `a` computed once.
    fn combined(&mut self, op: BinOp, place: &mut TExpr, value: &Expr, span: Span) -> TExpr {
        let ty = place.ty.clone();
        let v = self.expr(value, Some(&ty));
        if v.ty.is_error() {
            return v;
        }
        let mut read = place.clone();
        self.share_positions(&mut read, place);
        if self.sigs.lanes_of(&ty).is_some()
            && v.ty == ty
            && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul)
        {
            let kind = TExprKind::Binary(op, Box::new(read), Box::new(v), self.mode);
            return texpr(kind, ty, span);
        }
        let call = match v.ty == ty {
            true => self.operator_call(op, &read, &v, span, value.span),
            false => None,
        };
        if let Some(t) = call {
            return t;
        }
        let msg = match v.ty == ty {
            true => format!(
                "`{}=` does not apply to `{}`",
                op.symbol(),
                self.tyname(&ty)
            ),
            false => format!(
                "`{}=` needs a `{}` on its right, found `{}`",
                op.symbol(),
                self.tyname(&ty),
                self.tyname(&v.ty)
            ),
        };
        let d = Diagnostic::new("E0201", value.span, msg);
        self.diags.push(self.not_in_halves(d, &ty));
        error_expr(span)
    }

    /// The positions of a place that is read and then written: each one that
    /// calls something is computed where the place is read.
    fn share_positions(&self, read: &mut TExpr, write: &mut TExpr) {
        if is_place_expr(read) || pure_index(read) {
            return;
        }
        match (&mut read.kind, &mut write.kind) {
            (TExprKind::Field(a, _), TExprKind::Field(b, _))
            | (TExprKind::Deref(a), TExprKind::Deref(b)) => self.share_positions(a, b),
            (
                TExprKind::Index {
                    base: a, idx: i, ..
                },
                TExprKind::Index {
                    base: b, idx: j, ..
                },
            ) => {
                self.share_positions(a, b);
                self.share_positions(i, j);
            }
            (TExprKind::Within(a, ..), TExprKind::Within(b, ..)) => self.share_positions(a, b),
            _ => {
                let n = self.shared.get();
                self.shared.set(n + 1);
                let (ty, span) = (read.ty.clone(), read.span);
                write.kind = TExprKind::SharedAgain(n);
                let first = std::mem::replace(read, error_expr(span));
                *read = texpr(TExprKind::Shared(n, Box::new(first)), ty, span);
            }
        }
    }

    pub(super) fn compound(&mut self, op: BinOp, place: &TExpr, value: &Expr) -> TExpr {
        let ty = place.ty.clone();
        if ty.is_error() {
            return self.expr(value, None);
        }
        if op.is_shift() {
            let v = self.expr(value, None);
            if !matches!(ty, Ty::Int(_)) || !(matches!(v.ty, Ty::Int(_)) || v.ty.is_error()) {
                self.diags
                    .error("E0201", value.span, "shifts work on integers");
            }
            return v;
        }
        let v = self.expr(value, Some(&ty));
        let ok = match op {
            _ if op.is_bitwise() => matches!(ty, Ty::Int(_)),
            _ => ty.is_numeric(),
        };
        if !ok {
            let msg = format!(
                "`{}=` does not apply to `{}`",
                op.symbol(),
                self.tyname(&ty)
            );
            let d = Diagnostic::new("E0201", value.span, msg);
            self.diags.push(self.not_in_halves(d, &ty));
            return v;
        }
        self.coerce(v, &ty, value.span)
    }

    /// What the iterator gives, when the type is one.
    pub(super) fn item_of(&self, ty: &Ty) -> Option<Ty> {
        let base = self.sigs.iterator()?;
        let args = match ty {
            Ty::Dyn(i, true) => {
                let (b, args) = self.sigs.iface_parts(*i);
                (b == base).then(|| args.to_vec())?
            }
            _ => self.sigs.declared_args(ty, base, &self.env)?,
        };
        match args.into_iter().next()? {
            GenArg::Ty(t) => Some(t),
            GenArg::Val(_) => None,
        }
    }

    /// What an array, a slice, a text or a list has inside.
    pub(super) fn elem_of(&self, ty: &Ty) -> Option<Ty> {
        match ty {
            Ty::Array(t, _) | Ty::Slice(t, _) => Some((**t).clone()),
            _ => self.walk_elem(ty),
        }
    }

    /// `items.iter()`: the function of `std.iter` that walks a slice, for
    /// what is accepted as one. An element that is not copied is `E0701`.
    pub(super) fn iter_of(&mut self, base: &Expr, ty: &Ty, at: Span, span: Span) -> TExpr {
        let elem = self.elem_of(ty).expect("a type with elements");
        let copy = crate::ifaces::core_id(crate::ifaces::Core::Copy);
        if !self.sigs.implements(&elem, copy, &self.env) {
            let shown = self.tyname(&elem);
            self.diags.push(
                Diagnostic::new(
                    "E0701",
                    at,
                    format!("`iter` gives a copy of each element, and `{shown}` is not copied"),
                )
                .label(format!("elements of type `{shown}`"))
                .help("walk the positions, with `for (i in 0..n)`"),
            );
            return error_expr(span);
        }
        let m = self.sigs.modules.iter().find(|m| m.key == "std.iter");
        let Some(ItemRef::Template(t)) = m.and_then(|m| m.items.get("iter")).copied() else {
            unreachable!("the loader brings `std.iter` in for a call of `iter`")
        };
        let made = self.sigs.instance(t, &[GenArg::Ty(elem)], span);
        match made.and_then(|i| self.sigs.instances[i].fid) {
            Some(f) => self.call_fn(f, None, std::slice::from_ref(base), span),
            // Made in the next round (research.md R1).
            None => error_expr(span),
        }
    }

    /// `for (x in it)` over an iterator, as the book writes it: a variable
    /// that keeps the iterator, and `while (it.next() is some x) { ... }`.
    /// An item that may be a resource is taken by a `switch`, which keeps
    /// it. A chain of the library is one loop instead (`chain`).
    pub(super) fn for_items(
        &mut self,
        (var, var_span): (&str, Span),
        it: TExpr,
        elem: Ty,
        body: &ast::Block,
        span: Span,
    ) -> Option<TStmt> {
        let at = it.span;
        let chain = self.chain_of(&it.ty);
        if let (Some((_, crate::chain::Source::Runes)), TExprKind::Local(_)) = (&chain, &it.kind) {
            return Some(self.for_runes((var, var_span), it, elem, body, span));
        }
        let node = |kind: ExprKind| Expr {
            kind,
            span: at,
            paren: false,
        };
        self.scopes.push(Vec::new());
        let ty = it.ty.clone();
        let it = self.consume(it);
        let id = self.declare("#for", ty, true, span);
        self.locals[id].c_name = format!("grz_for{id}");
        if let Some((steps, source)) = chain {
            let made = crate::chain::as_loop(&steps, source, (var, var_span), body, (at, span));
            let mut all = vec![TStmt::Let(id, it, span)];
            all.extend(made.iter().filter_map(|s| self.stmt(s)));
            self.scopes.pop();
            return Some(TStmt::Block(all, span));
        }
        let name = node(ExprKind::Name("#for".into()));
        let next = node(ExprKind::Field(Box::new(name), "next".into(), at));
        let next = node(ExprKind::Call(Box::new(next), Vec::new()));
        let pat = |kind: ast::PatKind| ast::Pattern {
            kind,
            span: var_span,
        };
        let some = pat(ast::PatKind::Some(Some(Box::new(pat(match var {
            "_" => ast::PatKind::Wild,
            _ => ast::PatKind::Bind(var.into()),
        })))));
        let walk = if self.sigs.is_resource(&elem) {
            let case = |p: ast::Pattern, body: ast::Block| ast::Case {
                patterns: vec![p],
                body,
                span: var_span,
            };
            let end = ast::Block {
                stmts: vec![Stmt::Break(at)],
                span: at,
            };
            let pick = Stmt::Switch {
                scrutinee: next,
                cases: vec![case(some, body.clone()), case(pat(ast::PatKind::None), end)],
                span,
            };
            Stmt::While {
                cond: node(ExprKind::Bool(true)),
                body: ast::Block {
                    stmts: vec![pick],
                    span: body.span,
                },
                span,
            }
        } else {
            Stmt::While {
                cond: node(ExprKind::Is(Box::new(next), Box::new(some))),
                body: body.clone(),
                span,
            }
        };
        let walk = self.stmt(&walk);
        self.scopes.pop();
        let mut all = vec![TStmt::Let(id, it, span)];
        all.extend(walk);
        Some(TStmt::Block(all, span))
    }

    /// The steps of a chain of the library, from the outside in, and its
    /// source, when a `for` over it is written as one loop. None for an
    /// iterator that is not of the library, and when a value on the way is a
    /// resource or a reference.
    pub(super) fn chain_of(
        &self,
        ty: &Ty,
    ) -> Option<(Vec<crate::chain::Step>, crate::chain::Source)> {
        use crate::chain::{Source, Step};
        if self.sigs.abstract_inst(self.fn_id) {
            return None;
        }
        let mut steps = Vec::new();
        let mut ty = ty;
        loop {
            let elem = self.item_of(ty)?;
            if self.sigs.is_resource(&elem) || matches!(elem, Ty::Ref(..)) {
                return None;
            }
            let of_library = match ty {
                Ty::Struct(s) => {
                    let info = &self.sigs.structs[s.0];
                    let name = match info.inst {
                        Some(i) => &self.sigs.templates[self.sigs.instances[i].template].name,
                        None => &info.name,
                    };
                    match (self.sigs.modules[info.module].key.as_str(), name.as_str()) {
                        ("std.iter", "Items") => return Some((steps, Source::Items)),
                        ("std.rune", "Runes") => return Some((steps, Source::Runes)),
                        ("std.iter", name) => Step::named(name).map(|step| (step, info)),
                        _ => None,
                    }
                }
                _ => None,
            };
            let Some((step, info)) = of_library else {
                return (!steps.is_empty()).then_some((steps, Source::Asked));
            };
            steps.push(step);
            let inner = info.fields.iter().find(|f| f.name == "source");
            ty = &inner.expect("a step keeps its source").ty;
        }
    }

    /// `for` over the letters of a text that a variable keeps.
    pub(super) fn for_runes(
        &mut self,
        (var, var_span): (&str, Span),
        it: TExpr,
        elem: Ty,
        body: &ast::Block,
        span: Span,
    ) -> TStmt {
        self.scopes.push(Vec::new());
        let var = self.declare(var, elem, false, var_span);
        self.loops += 1;
        let body = self.scoped_block(body);
        self.loops -= 1;
        self.scopes.pop();
        TStmt::ForEach {
            var,
            iter: it,
            holes: None,
            body,
            span,
        }
    }

    /// The element type of a struct with `@sequence`.
    pub(super) fn seq_elem(&self, ty: &Ty) -> Option<Ty> {
        let Ty::Struct(s) = ty else { return None };
        if self.sigs.structs[s.0].walk_only {
            return None;
        }
        self.walk_elem(ty)
    }

    /// The element type of a struct with `@sequence` or `@walk`.
    pub(super) fn walk_elem(&self, ty: &Ty) -> Option<Ty> {
        let Ty::Struct(s) = ty else { return None };
        let info = &self.sigs.structs[s.0];
        let (d, _) = info.sequence?;
        match &info.fields[d].ty {
            Ty::Array(e, _) | Ty::Slice(e, _) => Some((**e).clone()),
            _ => None,
        }
    }

    /// The array field of a struct with `@sequence`, and its count.
    pub(super) fn seq_parts(&self, b: &TExpr) -> (TExpr, TExpr) {
        let Ty::Struct(s) = &b.ty else {
            unreachable!("a sequence is a struct")
        };
        let info = &self.sigs.structs[s.0];
        self.field_pair(b, info.sequence.expect("a struct with `@sequence`"))
    }

    /// The bits of the elements a `for` goes over, for a struct whose
    /// `@walk` names them.
    pub(super) fn holes_view(&self, b: &TExpr) -> Option<TExpr> {
        let Ty::Struct(s) = &b.ty else { return None };
        let (table, homes) = self.field_pair(b, self.sigs.structs[s.0].holes?);
        let ty = Ty::Slice(Box::new(Ty::Int(IntTy::U32)), View::Const);
        Some(first_of(table, homes, ty, false, b.span))
    }

    /// An array field of a struct, and the field that counts its elements.
    pub(super) fn field_pair(&self, b: &TExpr, (d, c): (usize, usize)) -> (TExpr, TExpr) {
        let Ty::Struct(s) = &b.ty else {
            unreachable!("only a struct has fields")
        };
        let info = &self.sigs.structs[s.0];
        // A value that is not a place, such as a call, is computed once.
        let (first, again) = if is_place_expr(b) {
            (b.clone(), b.clone())
        } else {
            let n = self.shared.get();
            self.shared.set(n + 1);
            (
                texpr(
                    TExprKind::Shared(n, Box::new(b.clone())),
                    b.ty.clone(),
                    b.span,
                ),
                texpr(TExprKind::SharedAgain(n), b.ty.clone(), b.span),
            )
        };
        let data = texpr(
            TExprKind::Field(Box::new(first), d),
            info.fields[d].ty.clone(),
            b.span,
        );
        let count = texpr(
            TExprKind::Field(Box::new(again), c),
            Ty::Int(IntTy::Usize),
            b.span,
        );
        (data, count)
    }

    /// The elements in use of a sequence, as a slice: `data[0..count]`.
    pub(super) fn seq_view(&self, b: TExpr, mutable: bool) -> TExpr {
        // An instance with an error in the array, as `Text<0>`, has been
        // refused where it was made.
        let Some(elem) = self.walk_elem(&b.ty) else {
            return error_expr(b.span);
        };
        let view = if self.is_text(&b.ty) && !mutable {
            Ty::str()
        } else {
            Ty::Slice(Box::new(elem), View::of(mutable))
        };
        let (data, count) = self.seq_parts(&b);
        first_of(data, count, view, mutable, b.span)
    }
}
