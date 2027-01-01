//! Expressions: names, operators, fields and constants.

use super::*;

/// The value of a condition or a number over the arguments of a call that
/// are known at compile time (`env`, by parameter); `None` when it depends on
/// something else. `true` is 1.
pub(super) fn eval_known(e: &TExpr, env: &[Option<i128>]) -> Option<i128> {
    if let Some(v) = e.cval {
        return Some(v);
    }
    match &e.kind {
        TExprKind::Bool(b) => Some(i128::from(*b)),
        TExprKind::Int(v) => Some(*v),
        TExprKind::Local(id) => env.get(*id).copied().flatten(),
        TExprKind::Widen(x) => eval_known(x, env),
        TExprKind::Unary(UnOp::Not, x, _) => eval_known(x, env).map(|v| i128::from(v == 0)),
        TExprKind::Unary(UnOp::Neg, x, _) => eval_known(x, env).map(|v| -v),
        TExprKind::Binary(op @ (BinOp::And | BinOp::Or), a, b, _) => {
            // One side that decides is enough.
            let stop = i128::from(*op == BinOp::Or);
            let (x, y) = (eval_known(a, env), eval_known(b, env));
            if x == Some(stop) || y == Some(stop) {
                return Some(stop);
            }
            // Both known and neither decides: `true && true`, `false || false`.
            x?;
            y?;
            Some(1 - stop)
        }
        TExprKind::Binary(op, a, b, _) => {
            let (x, y) = (eval_known(a, env)?, eval_known(b, env)?);
            let v = match op {
                BinOp::Eq => i128::from(x == y),
                BinOp::Ne => i128::from(x != y),
                BinOp::Lt => i128::from(x < y),
                BinOp::Le => i128::from(x <= y),
                BinOp::Gt => i128::from(x > y),
                BinOp::Ge => i128::from(x >= y),
                BinOp::Add => x.checked_add(y)?,
                BinOp::Sub => x.checked_sub(y)?,
                BinOp::Mul => x.checked_mul(y)?,
                BinOp::Div if y != 0 => x / y,
                BinOp::Rem if y != 0 => x % y,
                _ => return None,
            };
            // A result that does not fit its type would trap first.
            match e.ty.as_int() {
                Some(it) if !it.fits(v) => None,
                _ => Some(v),
            }
        }
        _ => None,
    }
}

pub(super) fn private_diag(name: &str, module: &str, span: Span) -> Diagnostic {
    Diagnostic::new(
        "E0302",
        span,
        format!("`{name}` is private to module `{module}`"),
    )
    .help(format!("mark it `pub` in `{module}` to use it here"))
}

impl Checker<'_> {
    /// Checks an expression. A value of a type with a range is used as its
    /// base type, unless that same type is expected (Chapter 12).
    pub(super) fn expr(&mut self, e: &Expr, expected: Option<&Ty>) -> TExpr {
        if let Some(t) = expected.and_then(|t| self.called_by_c(e, t)) {
            return t;
        }
        let t = self.expr_raw(e, expected);
        let keep = match expected {
            Some(Ty::Opt(t) | Ty::Res(t, _)) => Some(&**t),
            other => other,
        };
        if matches!(t.ty, Ty::Ranged(_)) && keep != Some(&t.ty) {
            return self.decay(t);
        }
        t
    }

    /// The program's text from `lo` to the start of `end`, on one line.
    pub(super) fn source_text(&self, lo: u32, end: Span) -> String {
        self.sources.file(end.file).text[lo as usize..end.lo as usize]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// A value of a type with a range as a value of its base type.
    pub(super) fn decay(&self, e: TExpr) -> TExpr {
        let Ty::Ranged(r) = e.ty else {
            return e;
        };
        let base = self.sigs.ranges[r.0].base;
        let (span, cval) = (e.span, e.cval);
        let mut w = texpr(TExprKind::Widen(Box::new(e)), Ty::Int(base), span);
        w.cval = cval;
        w
    }

    pub(super) fn expr_raw(&mut self, e: &Expr, expected: Option<&Ty>) -> TExpr {
        let made = matches!(e.kind, ExprKind::Field(..) | ExprKind::Call(..));
        if made && root(e).is_none_or(|n| self.find_local(n).is_none()) {
            if let Some(plain) = self.sigs.plain(self.module, e) {
                return self.expr_raw(&plain, expected);
            }
        }
        // Only the operands of `&&` keep the right to declare names.
        let allow = std::mem::replace(&mut self.allow_bind, false);
        let t = match &e.kind {
            ExprKind::Binary(BinOp::And, ..) => {
                self.allow_bind = allow;
                let t = self.expr_kind(e, expected);
                self.allow_bind = false;
                t
            }
            ExprKind::Is(x, p) => self.is_expr(x, p, allow, e.span),
            _ => self.expr_kind(e, expected),
        };
        self.allow_bind = allow;
        if self.try_ctx.is_some() && matches!(t.ty, Ty::Res(..)) {
            return self.unwrap(t);
        }
        // A call that returns a reference names the value it points to.
        if let Ty::Ref(inner, _) = &t.ty {
            let (ty, span) = ((**inner).clone(), t.span);
            return texpr(TExprKind::Deref(Box::new(t)), ty, span);
        }
        t
    }

    pub(super) fn expr_kind(&mut self, e: &Expr, expected: Option<&Ty>) -> TExpr {
        // A value where an optional is expected is checked as its inside,
        // and `coerce` gives it the optional's type.
        let expected = match (expected, &e.kind) {
            (Some(Ty::Opt(_)), ExprKind::None) => expected,
            (Some(Ty::Opt(_)), ExprKind::InitList(items)) if items.is_empty() => expected,
            (Some(Ty::Opt(t)), _) => Some(&**t),
            (Some(Ty::Res(t, _)), _) => Some(&**t),
            _ => expected,
        };
        // A literal where a type with a range is expected is of its base
        // type; `coerce` checks the range. A `try` passes the type on to the
        // error union it unwraps, whose value already has the range.
        let ranged_base;
        let expected = match expected {
            Some(Ty::Ranged(r)) if !matches!(e.kind, ExprKind::InitList(_) | ExprKind::Try(_)) => {
                ranged_base = Ty::Int(self.sigs.ranges[r.0].base);
                Some(&ranged_base)
            }
            _ => expected,
        };
        match self.option(e) {
            Some(Ok(value)) => return self.expr(&value, expected),
            Some(Err(d)) => {
                self.diags.push(*d);
                return error_expr(e.span);
            }
            None => {}
        }
        if let ExprKind::Name(_) | ExprKind::Field(..) | ExprKind::Generic(..) = &e.kind {
            if let Some(t) = self.fn_named(e, expected) {
                return t;
            }
        }
        match &e.kind {
            ExprKind::Closure(c) => self.closure(c, expected, e.span),
            ExprKind::Error => error_expr(e.span),
            ExprKind::Is(x, p) => self.is_expr(x, p, false, e.span),
            ExprKind::None => match expected {
                Some(t @ Ty::Opt(_)) => texpr(TExprKind::NoneValue, t.clone(), e.span),
                Some(Ty::Error) => error_expr(e.span),
                _ => {
                    self.diags.push(
                        Diagnostic::new("E0201", e.span, "`none` needs an optional type here")
                            .label("the type of this `none` is not known")
                            .help("`none` goes where a `T?` is expected"),
                    );
                    error_expr(e.span)
                }
            },
            ExprKind::Int(v) => self.int_literal(*v as i128, expected, e.span),
            ExprKind::Char(c) => {
                // A letter of ASCII is a number, unless a `rune` goes here.
                let ty = match expected {
                    Some(Ty::Rune) => Ty::Rune,
                    _ if !c.is_ascii() => Ty::Rune,
                    _ => Ty::Int(IntTy::U8),
                };
                let mut t = texpr(TExprKind::Int(*c as i128), ty, e.span);
                t.cval = Some(*c as i128);
                t
            }
            ExprKind::Float(f) => {
                let ty = match expected {
                    Some(Ty::Float(ft)) => Ty::Float(*ft),
                    _ => Ty::Float(FloatTy::F64),
                };
                texpr(TExprKind::Float(*f), ty, e.span)
            }
            ExprKind::Bool(b) => texpr(TExprKind::Bool(*b), Ty::Bool, e.span),
            ExprKind::Str(s) => texpr(TExprKind::Str(s.clone()), Ty::str(), e.span),
            ExprKind::Borrow(inner) => match &inner.kind {
                // `&a[i..j]`: a slice that changes the elements, and never one
                // that only reads them.
                ExprKind::Slice(..)
                    if matches!(expected, Some(Ty::Slice(_, View::Const | View::Text))) =>
                {
                    self.diags.push(
                        Diagnostic::new(
                            "E0502",
                            e.span,
                            "a slice that only reads the elements takes no `&`",
                        )
                        .label("write it without `&`"),
                    );
                    self.expr(inner, None);
                    error_expr(e.span)
                }
                ExprKind::Slice(base, lo, hi) => self.slice(base, lo, hi, true, e.span),
                // The type has an error of its own.
                _ if matches!(expected, Some(Ty::Error)) => {
                    self.expr(inner, None);
                    error_expr(e.span)
                }
                _ => {
                    self.diags.push(
                        Diagnostic::new(
                            "E0502",
                            e.span,
                            "`&` only marks an argument that the function changes",
                        )
                        .label("not an argument of a `ref` parameter")
                        .help("for a slice that changes the elements, write `&a[i..j]`"),
                    );
                    self.expr(inner, None);
                    error_expr(e.span)
                }
            },
            ExprKind::Slice(base, lo, hi) => self.slice(base, lo, hi, false, e.span),
            ExprKind::NamedArg(name, nspan, inner) => {
                self.diags.error(
                    "E0002",
                    *nspan,
                    format!("`.{name} = ...` names an argument, and only goes inside a call"),
                );
                self.expr(inner, None);
                error_expr(e.span)
            }
            ExprKind::Name(n) => self.name(n, e.span),
            ExprKind::Try(inner) => {
                if self.defer_at.is_some() {
                    self.defer_leaves("try", e.span);
                }
                let t = self.try_operand(inner, e.span, true, expected);
                if t.ty.is_error() {
                    return t;
                }
                let ty = t.ty.clone();
                texpr(TExprKind::Try(Box::new(t)), ty, e.span)
            }
            ExprKind::Mode(ArithMode::Report, inner) => {
                let saved = self.mode;
                self.mode = ArithMode::Report;
                let t = self.expr(inner, expected);
                self.mode = saved;
                if t.ty.is_error() {
                    return t;
                }
                let lanes = self.sigs.lanes_of(&t.ty);
                if !matches!(lanes.map_or(t.ty.clone(), |(elem, _)| elem), Ty::Int(_)) {
                    self.diags.push(
                        Diagnostic::new(
                            "E0201",
                            inner.span,
                            format!(
                                "`checked` needs an integer calculation, found `{}`",
                                self.tyname(&t.ty)
                            ),
                        )
                        .label("not an integer"),
                    );
                    return error_expr(e.span);
                }
                let ty = Ty::Opt(Box::new(t.ty.clone()));
                texpr(TExprKind::Checked(Box::new(t)), ty, e.span)
            }
            ExprKind::Mode(m, inner) => {
                let saved = self.mode;
                self.mode = *m;
                let t = self.expr(inner, expected);
                self.mode = saved;
                t
            }
            ExprKind::Unary(op, inner) => self.unary(*op, inner, expected, e.span),
            ExprKind::Binary(op, l, r, op_span) => {
                self.binary(*op, l, r, expected, e.span, *op_span)
            }
            ExprKind::Field(base, field, _) if crate::names::is_cursor(field) => {
                self.cursor_after(base, matches!(expected, Some(Ty::Fn(_))), e.span)
            }
            ExprKind::Field(base, field, fspan) => self.field(base, field, *fspan, e.span),
            ExprKind::Index(base, idx) => self.index(base, idx, e.span),
            ExprKind::Call(callee, args) => {
                let saved = std::mem::replace(&mut self.want, expected.cloned());
                let t = self.call(callee, args, e.span);
                self.want = saved;
                t
            }
            ExprKind::InitList(items) => self.init_list(items, expected, e.span),
            ExprKind::Generic(..) => {
                self.diags.push(
                    Diagnostic::new(
                        "E0201",
                        e.span,
                        "the arguments of a template are written before a call",
                    )
                    .label("not called"),
                );
                error_expr(e.span)
            }
        }
    }

    pub(super) fn name(&mut self, n: &str, span: Span) -> TExpr {
        if crate::names::is_cursor(n) {
            let names = self.visible();
            return self.at_cursor(Place::Names(names), span);
        }
        if let Some(id) = self.find_local(n) {
            if let Some(p) = self.locals[id].part.clone() {
                return self.part_alone(n, &p, span);
            }
            return self.local_value(id, span);
        }
        // A value parameter of the template: a constant of the instance, or
        // an unknown while the template is checked on its own (Chapter 17).
        if let Some((i, a)) = self.env.get(n) {
            let ty = self.env.val_tys[i].clone();
            if let Some(t) = self.env.template {
                let decl = self.sigs.templates[t].params[i].span;
                crate::names::record(span, crate::names::Def::Generic(decl));
            }
            return match (a, ty) {
                (GenArg::Val(Some(v)), Some(ty)) => {
                    let kind = match ty {
                        Ty::Bool => TExprKind::Bool(*v != 0),
                        _ => TExprKind::Int(*v),
                    };
                    let mut t = texpr(kind, ty, span);
                    t.cval = Some(*v);
                    t
                }
                (GenArg::Val(None), Some(ty)) => texpr(TExprKind::ValueParam(i), ty, span),
                _ => {
                    self.diags.push(
                        Diagnostic::new("E0201", span, format!("`{n}` is a type, not a value"))
                            .label("a type parameter"),
                    );
                    error_expr(span)
                }
            };
        }
        match self.sigs.lookup(self.module, n) {
            Some(ItemRef::Const(c)) => {
                crate::names::record(span, crate::names::Def::Const(c));
                self.const_value(c, span)
            }
            Some(ItemRef::Struct(s)) if self.sigs.structs[s.0].pool => self.pool_value(s, span),
            Some(_) => {
                self.diags
                    .error("E0201", span, format!("`{n}` is not a value"));
                error_expr(span)
            }
            None => {
                self.diags.push(
                    Diagnostic::new("E0101", span, format!("cannot find `{n}` in this scope"))
                        .label("not declared"),
                );
                error_expr(span)
            }
        }
    }

    /// A variable read by its name. In a closure, one of the function around
    /// it is captured.
    pub(super) fn local_value(&mut self, id: LocalId, span: Span) -> TExpr {
        let l = &self.locals[id];
        let ty = l.ty.clone();
        if crate::names::is_on() {
            let (decl, ty) = (l.span, ty.clone());
            crate::names::record(span, crate::names::Def::Local { decl, ty });
        }
        if let Some(c) = &mut self.closure {
            if let Some(s) = c.seen.get_mut(id) {
                if c.carries && !s.carried {
                    if !ty.is_error() {
                        self.diags.push(
                            Diagnostic::new(
                                "E0504",
                                span,
                                format!("`{}` is not in the brackets of this closure", s.name),
                            )
                            .label("a variable of the function around it")
                            .help(format!(
                                "a closure with brackets uses only what it carries: add `{}` to them",
                                s.name
                            )),
                        );
                    }
                    return error_expr(span);
                }
                if !s.used {
                    s.at = span;
                }
                s.used = true;
            }
        }
        texpr(TExprKind::Local(id), ty, span)
    }

    pub(super) fn const_value(&mut self, c: usize, span: Span) -> TExpr {
        let info = &self.sigs.consts[c];
        match &info.value {
            // Its value comes in a later round, and its type is known.
            ConstVal::Error if info.waits && !info.global => {
                texpr(TExprKind::Global(c), info.ty.clone(), span)
            }
            ConstVal::Error => error_expr(span),
            _ if info.global => self.global_local(c, span),
            ConstVal::Int(v) => {
                let mut t = texpr(TExprKind::Int(*v), info.ty.clone(), span);
                t.cval = Some(*v);
                t
            }
            ConstVal::Float(f) => texpr(TExprKind::Float(*f), info.ty.clone(), span),
            ConstVal::Bool(b) => texpr(TExprKind::Bool(*b), Ty::Bool, span),
            _ => texpr(TExprKind::Global(c), info.ty.clone(), span),
        }
    }

    pub(super) fn unary(
        &mut self,
        op: UnOp,
        inner: &Expr,
        expected: Option<&Ty>,
        span: Span,
    ) -> TExpr {
        if let (UnOp::Neg, ExprKind::Int(v)) = (op, &inner.kind) {
            return match expected {
                Some(Ty::Int(it)) if !it.signed() && *v != 0 && self.mode == ArithMode::Checked => {
                    self.out_of_range(-(*v as i128), *it, span);
                    error_expr(span)
                }
                _ => {
                    let mut t = self.int_literal(-(*v as i128), expected, span);
                    if let TExprKind::Float(f) = t.kind {
                        t.kind = TExprKind::Float(-f.abs());
                    }
                    t
                }
            };
        }
        let hint = if self.flexible(inner) { expected } else { None };
        let t = self.expr(inner, hint);
        if t.ty.is_error() {
            return t;
        }
        if matches!(t.ty, Ty::Opt(_) | Ty::Res(..)) {
            self.maybe_none(&t);
            return error_expr(span);
        }
        let mode = self.mode;
        let ok = match op {
            UnOp::Neg => t.ty.is_numeric(),
            UnOp::Not => t.ty == Ty::Bool,
            UnOp::BitNot => matches!(t.ty, Ty::Int(_)),
        };
        if !ok {
            self.diags.error(
                "E0201",
                span,
                format!(
                    "`{}` does not apply to `{}`",
                    match op {
                        UnOp::Neg => "-",
                        UnOp::Not => "!",
                        UnOp::BitNot => "~",
                    },
                    self.tyname(&t.ty)
                ),
            );
            return error_expr(span);
        }
        let ty = t.ty.clone();
        let cval = match (op, t.cval, &ty) {
            (UnOp::Neg, Some(v), Ty::Int(it)) => self.const_result(-v, *it, mode, span),
            (UnOp::BitNot, Some(v), Ty::Int(it)) => {
                Some(if it.signed() { !v } else { it.max() - v })
            }
            _ => None,
        };
        let mut r = texpr(TExprKind::Unary(op, Box::new(t), mode), ty, span);
        r.cval = cval;
        if r.cval == Some(i128::MIN) {
            return error_expr(span);
        }
        r
    }

    /// The value of an operation over constants. Outside `wrap` and `sat` a
    /// result that does not fit is `E0214` (D26).
    pub(super) fn const_result(
        &mut self,
        v: i128,
        it: IntTy,
        mode: ArithMode,
        span: Span,
    ) -> Option<i128> {
        if it.fits(v) {
            return Some(v);
        }
        match mode {
            ArithMode::Checked => {
                self.out_of_range(v, it, span);
                Some(i128::MIN)
            }
            ArithMode::Wrap => Some(wrap_value(v, it)),
            ArithMode::Sat => Some(v.clamp(it.min(), it.max())),
            // Not a constant: computed when the program runs, and `none`.
            ArithMode::Report => None,
        }
    }

    pub(super) fn binary(
        &mut self,
        op: BinOp,
        l: &Expr,
        r: &Expr,
        expected: Option<&Ty>,
        span: Span,
        op_span: Span,
    ) -> TExpr {
        let mode = self.mode;
        if op.is_logic() {
            let a = self.expr(l, Some(&Ty::Bool));
            let b = self.expr(r, Some(&Ty::Bool));
            for (x, src) in [(&a, l), (&b, r)] {
                if x.ty != Ty::Bool && !x.ty.is_error() {
                    self.diags.error(
                        "E0201",
                        src.span,
                        format!(
                            "`{}` needs `bool` operands, found `{}`",
                            op.symbol(),
                            self.tyname(&x.ty)
                        ),
                    );
                }
            }
            return texpr(
                TExprKind::Binary(op, Box::new(a), Box::new(b), mode),
                Ty::Bool,
                span,
            );
        }
        if op.is_shift() {
            let hint = if self.flexible(l) { expected } else { None };
            let a = self.expr(l, hint.filter(|t| matches!(t, Ty::Int(_))));
            let b = self.expr(r, None);
            if a.ty.is_error() || b.ty.is_error() {
                return error_expr(span);
            }
            let (Ty::Int(it), Ty::Int(_)) = (&a.ty, &b.ty) else {
                self.diags
                    .error("E0201", op_span, "shifts work on integers");
                return error_expr(span);
            };
            let it = *it;
            let ty = a.ty.clone();
            let cval = match (a.cval, b.cval) {
                (Some(x), Some(c)) if c >= 0 && c < it.bits() as i128 => {
                    if op == BinOp::Shr {
                        Some(x >> c)
                    } else {
                        Some(wrap_value(x << c, it))
                    }
                }
                _ => None,
            };
            let mut t = texpr(
                TExprKind::Binary(op, Box::new(a), Box::new(b), mode),
                ty,
                span,
            );
            t.cval = cval;
            return t;
        }
        if matches!(op, BinOp::Eq | BinOp::Ne) {
            // `x == none` and `x != none` (FR-011).
            let other = match (&l.kind, &r.kind) {
                (_, ExprKind::None) => Some(l),
                (ExprKind::None, _) => Some(r),
                _ => None,
            };
            if let Some(x) = other {
                let t = self.expr(x, None);
                if t.ty.is_error() {
                    return error_expr(span);
                }
                if !matches!(t.ty, Ty::Opt(_)) {
                    self.diags.push(
                        Diagnostic::new(
                            "E0201",
                            op_span,
                            format!("a `{}` is never `none`", self.tyname(&t.ty)),
                        )
                        .label("only an optional can be `none`"),
                    );
                    return error_expr(span);
                }
                let is = texpr(TExprKind::Is(Box::new(t), TPat::None), Ty::Bool, span);
                if op == BinOp::Eq {
                    return is;
                }
                return texpr(
                    TExprKind::Unary(UnOp::Not, Box::new(is), mode),
                    Ty::Bool,
                    span,
                );
            }
        }
        let hint = if op.is_comparison() { None } else { expected };
        let (a, b) = self.pair(l, r, hint);
        if a.ty.is_error() || b.ty.is_error() {
            return error_expr(span);
        }
        for x in [&a, &b] {
            if matches!(x.ty, Ty::Opt(_) | Ty::Res(..)) {
                self.maybe_none(x);
                return error_expr(span);
            }
        }
        // `text == "caixa"`: two texts of any kind compare the bytes in use,
        // and their order is that of the bytes (Chapter 16).
        if op.is_comparison() && self.textual(&a.ty) && self.textual(&b.ty) {
            let view = |me: &Self, x: TExpr| {
                if me.is_text(&x.ty) {
                    me.seq_view(x, false)
                } else {
                    x
                }
            };
            let (a, b) = (view(self, a), view(self, b));
            return texpr(
                TExprKind::Binary(op, Box::new(a), Box::new(b), mode),
                Ty::Bool,
                span,
            );
        }
        if let Some(t) = self.operator_call(op, &a, &b, span, op_span) {
            return t;
        }
        let ty = a.ty.clone();
        let ok = if op.is_comparison() {
            match op {
                BinOp::Eq | BinOp::Ne => {
                    ty.is_numeric()
                        || matches!(ty, Ty::Bool | Ty::Rune)
                        || (matches!(ty, Ty::Struct(_) | Ty::Enum(_)) && self.comparable(&ty))
                }
                _ => ty.is_numeric() || ty == Ty::Rune,
            }
        } else if op.is_bitwise() || op == BinOp::Rem {
            matches!(ty, Ty::Int(_))
        } else {
            // The lanes of two vectors, one by one.
            ty.is_numeric() || (op != BinOp::Div && self.sigs.lanes_of(&ty).is_some())
        };
        if !ok {
            let msg = format!("`{}` does not apply to `{}`", op.symbol(), self.tyname(&ty));
            let d = Diagnostic::new("E0201", op_span, msg);
            self.diags.push(self.not_in_halves(d, &ty));
            return error_expr(span);
        }
        if op.is_comparison() {
            return texpr(
                TExprKind::Binary(op, Box::new(a), Box::new(b), mode),
                Ty::Bool,
                span,
            );
        }
        let cval = match (a.cval, b.cval, &ty) {
            (Some(x), Some(y), Ty::Int(it)) => {
                let v = match op {
                    BinOp::Add => Some(x + y),
                    BinOp::Sub => Some(x - y),
                    BinOp::Mul => x.checked_mul(y),
                    BinOp::Div if y != 0 && !(x == it.min() && y == -1) => Some(x / y),
                    BinOp::Rem if y != 0 && !(x == it.min() && y == -1) => Some(x % y),
                    BinOp::BitAnd => Some(x & y),
                    BinOp::BitOr => Some(x | y),
                    BinOp::BitXor => Some(x ^ y),
                    _ => None,
                };
                match v {
                    Some(v) => self.const_result(v, *it, mode, span),
                    None => None,
                }
            }
            _ => None,
        };
        if cval == Some(i128::MIN) {
            return error_expr(span);
        }
        let mut t = texpr(
            TExprKind::Binary(op, Box::new(a), Box::new(b), mode),
            ty,
            span,
        );
        t.cval = cval;
        t
    }

    pub(super) fn field(&mut self, base: &Expr, field: &str, fspan: Span, span: Span) -> TExpr {
        let t = self.field_of(base, field, fspan, span);
        match &t.kind {
            TExprKind::Field(b, idx) => {
                if let Ty::Struct(sid) = &b.ty {
                    crate::names::record(fspan, crate::names::Def::Field(*sid, *idx));
                }
            }
            TExprKind::EnumValue(e, v, _) => {
                crate::names::record(fspan, crate::names::Def::Variant(*e, *v));
            }
            _ => {}
        }
        t
    }

    pub(super) fn field_of(&mut self, base: &Expr, field: &str, fspan: Span, span: Span) -> TExpr {
        if let Some(t) = self.of_type(base, field, fspan, span) {
            return t;
        }
        if let Some(e) = self.enum_path(base) {
            return self.enum_value(e, field, fspan, span);
        }
        // `T.min` and `T.max`.
        if let ExprKind::Name(n) = &base.kind {
            if self.find_local(n).is_none() {
                if let Some(prim) = Ty::from_primitive(n) {
                    let word = crate::names::Def::Member(prim.clone(), false, field.into());
                    crate::names::record(fspan, word);
                    return match (&prim, field) {
                        (Ty::Int(it), "min" | "max") => {
                            let v = if field == "min" { it.min() } else { it.max() };
                            let mut t = texpr(TExprKind::Int(v), prim.clone(), span);
                            t.cval = Some(v);
                            t
                        }
                        (Ty::Float(ft), "min" | "max") => {
                            let m = match ft {
                                FloatTy::F32 => f32::MAX as f64,
                                FloatTy::F64 => f64::MAX,
                            };
                            let v = if field == "min" { -m } else { m };
                            texpr(TExprKind::Float(v), prim.clone(), span)
                        }
                        _ => {
                            self.diags
                                .error("E0207", fspan, format!("`{n}` has no `{field}`"));
                            error_expr(span)
                        }
                    };
                }
            }
        }
        if let Some((alias, target)) = self.module_alias(base) {
            let Target::Module(m) = target else {
                self.diags
                    .error("E0101", fspan, format!("`{alias}.{field}` is not a value"));
                return error_expr(span);
            };
            return match self.sigs.lookup(m, field) {
                Some(ItemRef::Struct(s)) if self.sigs.structs[s.0].pool => self.pool_value(s, span),
                Some(ItemRef::Const(c)) => {
                    if !self.sigs.consts[c].is_pub {
                        self.private(field, &alias, span);
                    }
                    crate::names::record(fspan, crate::names::Def::Const(c));
                    self.const_value(c, span)
                }
                Some(ItemRef::Fn(f)) if self.sigs.is_c_var(f) => {
                    crate::names::record(fspan, crate::names::Def::Fn(f));
                    self.call_fn(f, None, &[], span)
                }
                Some(_) => {
                    self.diags
                        .error("E0201", span, format!("`{alias}.{field}` is not a value"));
                    error_expr(span)
                }
                None => {
                    let d = self.sigs.refusal(m, field, fspan);
                    self.diags.push(d.unwrap_or_else(|| {
                        let what = format!("module `{alias}` has no `{field}`");
                        Diagnostic::new("E0101", fspan, what)
                    }));
                    error_expr(span)
                }
            };
        }
        let b = match field.starts_with('#').then(|| self.pool_place(base)) {
            Some(Some(b)) => b,
            _ => self.expr(base, None),
        };
        if b.ty.is_error() {
            return error_expr(span);
        }
        if matches!(b.ty, Ty::Opt(_) | Ty::Res(..)) {
            self.maybe_none(&b);
            return error_expr(span);
        }
        let Ty::Struct(sid) = b.ty else {
            self.diags.error(
                "E0207",
                fspan,
                format!("`{}` has no field `{field}`", self.tyname(&b.ty)),
            );
            return error_expr(span);
        };
        let info = &self.sigs.structs[sid.0];
        let Some(idx) = info.fields.iter().position(|f| f.name == field) else {
            let d = info.no_field(field, fspan);
            self.diags.push(d);
            return error_expr(span);
        };
        let f = &info.fields[idx];
        // A name of the compiler, for a part of a pool.
        let made = crate::chain::is_made(base) || field.starts_with('#');
        // The modules of the library see the fields of one another.
        let library = crate::modules::is_std(&self.sigs.modules[self.module].key)
            && crate::modules::is_std(&self.sigs.modules[info.module].key);
        if info.module != self.module && !f.is_pub && !made && !library {
            self.diags.push(
                Diagnostic::new(
                    "E0303",
                    fspan,
                    format!("field `{field}` of `{}` is private", info.name),
                )
                .label(format!(
                    "only module `{}` can use it",
                    self.sigs.modules[info.module].key
                )),
            );
        }
        let ty = f.ty.clone();
        texpr(TExprKind::Field(Box::new(b), idx), ty, span)
    }

    pub(super) fn private(&mut self, name: &str, module: &str, span: Span) {
        self.diags.push(private_diag(name, module, span));
    }

    /// `E0302` for a private function; when the function is in the package
    /// being built, the fix writes `pub` before its declaration.
    pub(super) fn private_fn(&mut self, f: usize, name: &str, module: &str, span: Span) {
        let mut d = private_diag(name, module, span);
        let info = &self.sigs.fns[f];
        let m = &self.sigs.modules[info.module];
        if m.package == 0 && !crate::modules::is_std(&m.key) && info.decl != Span::default() {
            d = d.edit(
                Span {
                    hi: info.decl.lo,
                    ..info.decl
                },
                "pub ",
            );
        }
        self.diags.push(d);
    }

    /// Whether `==` applies to values of the type (FR-038): every field
    /// compares, and none is a resource.
    /// An operator on a `T` of a template, or on a struct that gives the
    /// operator's interface its own function: a call to that function
    /// (Chapter 18, research.md R6). `None` for the operators of the language.
    pub(super) fn operator_call(
        &mut self,
        op: BinOp,
        a: &TExpr,
        b: &TExpr,
        span: Span,
        op_span: Span,
    ) -> Option<TExpr> {
        use crate::ifaces::{core_id, Core};
        let (core, fname) = match op {
            BinOp::Eq | BinOp::Ne => (Core::Eq, "eq"),
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => (Core::Ord, "less"),
            BinOp::Add => (Core::Add, "add"),
            BinOp::Sub => (Core::Sub, "sub"),
            BinOp::Mul => (Core::Mul, "mul"),
            _ => (Core::Linear, ""),
        };
        let ty = a.ty.clone();
        if self.sigs.lanes_of(&ty).is_some() {
            return None;
        }
        let param = matches!(ty, Ty::Param(..));
        if param && fname.is_empty() {
            self.diags.push(
                Diagnostic::new(
                    "E0701",
                    op_span,
                    format!(
                        "`{}` is used on a `{}`, and no interface gives it",
                        op.symbol(),
                        self.tyname(&ty)
                    ),
                )
                .label(format!(
                    "`{}` may not have `{}`",
                    self.tyname(&ty),
                    op.symbol()
                )),
            );
            return Some(error_expr(span));
        }
        if fname.is_empty() {
            return None;
        }
        let iface = core_id(core);
        if param && !self.sigs.implements(&ty, iface, &self.env) {
            let (what, verb) = match core {
                Core::Eq => ("compared", "compared"),
                Core::Ord => ("ordered", "ordered"),
                _ => ("combined", "combined"),
            };
            let tn = self.tyname(&ty);
            let iname = self.sigs.iface_name(iface);
            self.diags.push(
                Diagnostic::new(
                    "E0701",
                    op_span,
                    format!(
                        "`{}` is used on a `{tn}`, and not every type can be {what}",
                        op.symbol()
                    ),
                )
                .label(format!("`{tn}` may not have `{}`", op.symbol()))
                .help(format!(
                    "add `where {tn}: {iname}` to accept only types that can be {verb}"
                )),
            );
            return Some(error_expr(span));
        }
        // A struct that declares the interface gives the operator with its
        // own function; one that only has it derived keeps the language's.
        let declared = match &ty {
            Ty::Struct(s) => {
                self.sigs.structs[s.0]
                    .ifaces
                    .iter()
                    .any(|d| d.iface == iface)
                    && self.sigs.implements(&ty, iface, &self.env)
            }
            _ => false,
        } || self
            .sigs
            .extends
            .iter()
            .any(|x| x.ty == ty && x.iface == iface);
        if !param && !declared {
            return None;
        }
        let f = self.sigs.method_of(&ty, fname)?;
        if !param && self.sigs.fns[f].params.len() != 2 {
            return None;
        }
        let modes: Vec<ParamMode> = self.sigs.fns[f].params.iter().map(|p| p.mode).collect();
        let ret = self.sigs.fns[f].ret.clone();
        // `a > b` and `a <= b` pass `b` first, but `a` is still evaluated
        // first (Chapter 4).
        let swap = matches!(op, BinOp::Gt | BinOp::Le);
        let (x, y) = (a.clone(), b.clone());
        let arg = |me: &mut Self, v: TExpr, mode: ParamMode| -> TExpr {
            if mode == ParamMode::Value {
                me.consume(v)
            } else {
                let (vt, vs) = (v.ty.clone(), v.span);
                texpr(TExprKind::Borrow(Box::new(v)), vt, vs)
            }
        };
        let (mx, my) = (
            modes.first().copied().unwrap_or(ParamMode::Value),
            modes.get(1).copied().unwrap_or(ParamMode::Value),
        );
        let (mx, my) = if swap { (my, mx) } else { (mx, my) };
        let args = vec![arg(self, x, mx), arg(self, y, my)];
        let call = if swap {
            texpr(TExprKind::CallSwap(f, args), ret, span)
        } else {
            texpr(TExprKind::Call(f, args), ret, span)
        };
        Some(match op {
            BinOp::Ne | BinOp::Le | BinOp::Ge => texpr(
                TExprKind::Unary(UnOp::Not, Box::new(call), self.mode),
                Ty::Bool,
                span,
            ),
            _ => call,
        })
    }

    pub(super) fn comparable(&self, ty: &Ty) -> bool {
        self.compares(ty, &mut Vec::new())
    }

    /// `comparable`, with the structs and enums already walked: each is
    /// looked at once, however many times it is inside (BUG-049).
    pub(super) fn compares(&self, ty: &Ty, seen: &mut Vec<Ty>) -> bool {
        match ty {
            Ty::Int(_) | Ty::Float(_) | Ty::Bool | Ty::Rune => true,
            Ty::Slice(t, _) | Ty::Array(t, _) => self.compares(t, seen),
            Ty::Struct(_) | Ty::Enum(_) if seen.contains(ty) => true,
            Ty::Struct(s) => {
                seen.push(ty.clone());
                let info = &self.sigs.structs[s.0];
                let mut fields = info.fields.iter();
                !info.inner && fields.all(|f| self.compares(&f.ty, seen))
            }
            Ty::Enum(e) => {
                seen.push(ty.clone());
                let variants = &self.sigs.enums[e.0].variants;
                let mut fields = variants.iter().flat_map(|v| &v.fields);
                fields.all(|f| self.compares(&f.ty, seen))
            }
            _ => false,
        }
    }
}

/// The first name of `a.b.c(x)`.
fn root(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Name(n) => Some(n),
        ExprKind::Field(b, ..) | ExprKind::Call(b, _) => root(b),
        _ => None,
    }
}
