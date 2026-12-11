//! Phase 3: checks the body of each function on its own, with only the
//! signature table, and produces the typed tree.

use std::collections::HashMap;

use crate::ast::{self, ArithMode, BinOp, Expr, ExprKind, InitItem, Stmt, UnOp};
use crate::diag::{Diagnostic, Diags};
use crate::modules::{Program, Target};
use crate::sigs::{ConstVal, ItemRef, Sigs};
use crate::span::Span;
use crate::tast::*;
use crate::types::{FloatTy, IntTy, Ty};

/// Checks every function of the program. Each body is checked independently.
pub fn check_program(sigs: &Sigs, prog: &Program) -> (Vec<TFn>, Diags) {
    let mut fns = Vec::new();
    let mut diags = Diags::default();
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            let ast::Item::Fn(f) = item else { continue };
            let Some(ItemRef::Fn(id)) = sigs.lookup(mi, &f.name) else {
                continue;
            };
            if sigs.fns[id].span != f.name_span {
                continue;
            }
            let (tfn, d) = check_fn(sigs, mi, id, f);
            fns.push(tfn);
            diags.extend(d);
        }
    }
    (fns, diags)
}

/// Words that cannot be C identifiers, or that would clash with the C the
/// emitter writes.
#[rustfmt::skip]
const C_RESERVED: &[&str] = &[
    "auto", "break", "case", "char", "const", "continue", "default", "do", "double", "else",
    "enum", "extern", "float", "for", "goto", "if", "inline", "int", "long", "register",
    "restrict", "return", "short", "signed", "sizeof", "static", "struct", "switch", "typedef",
    "union", "unsigned", "void", "volatile", "while", "bool", "true", "false", "main", "errno",
    "stdin", "stdout", "stderr", "assert", "offsetof", "NULL", "EOF", "memset", "memcpy", "exit",
    "printf", "fprintf", "fflush", "fgets", "fputs", "fwrite", "putchar", "getchar", "strlen",
    "feof", "FILE", "BUFSIZ", "FILENAME_MAX", "FOPEN_MAX", "L_tmpnam", "SEEK_CUR", "SEEK_END",
    "SEEK_SET", "TMP_MAX", "EXIT_SUCCESS", "EXIT_FAILURE", "MB_CUR_MAX", "RAND_MAX",
];

/// Prefixes of the macros of the C headers the runtime includes.
#[rustfmt::skip]
const C_RESERVED_PREFIXES: &[&str] = &[
    "grz", "INT", "UINT", "SIZE", "PTRDIFF", "SIG_ATOMIC", "WCHAR", "WINT",
];

pub fn c_ident(name: &str) -> String {
    // C reserves every name that starts with `_` and a capital letter or a
    // second `_`: the suffix would not help, so these get a prefix.
    if name.starts_with('_') {
        return format!("grz_v{name}");
    }
    let clash = C_RESERVED.contains(&name)
        || name.ends_with("_t")
        || C_RESERVED_PREFIXES.iter().any(|p| name.starts_with(p));
    if clash {
        format!("{name}_")
    } else {
        name.to_string()
    }
}

fn check_fn(sigs: &Sigs, module: usize, id: usize, f: &ast::FnDecl) -> (TFn, Diags) {
    let info = &sigs.fns[id];
    let mut c = Checker {
        sigs,
        module,
        ret: info.ret.clone(),
        locals: Vec::new(),
        scopes: vec![Vec::new()],
        loops: 0,
        mode: ArithMode::Checked,
        diags: Diags::default(),
        c_names: HashMap::new(),
    };
    let mut params = Vec::new();
    for (name, ty, _) in &info.params {
        params.push(c.declare(name, ty.clone(), true));
    }
    let body = c.block(&f.body, false);
    if info.ret != Ty::Void && !info.ret.is_error() && !returns(&body) {
        c.diags.push(
            Diagnostic::new(
                "E0206",
                f.name_span,
                format!(
                    "function `{}` does not return a value on every path",
                    f.name
                ),
            )
            .label(format!("returns `{}`", sigs.type_name(&info.ret))),
        );
    }
    (
        TFn {
            id,
            locals: c.locals,
            params,
            body,
        },
        c.diags,
    )
}

/// Whether a list of statements returns on every path (FR-037).
fn returns(stmts: &[TStmt]) -> bool {
    stmts.iter().any(|s| match s {
        TStmt::Return(..) => true,
        TStmt::Block(b, _) => returns(b),
        TStmt::If(_, t, e, _) => returns(t) && returns(e),
        TStmt::While(cond, body, _) => matches!(cond.kind, TExprKind::Bool(true)) && !breaks(body),
        _ => false,
    })
}

fn breaks(stmts: &[TStmt]) -> bool {
    stmts.iter().any(|s| match s {
        TStmt::Break(_) => true,
        TStmt::Block(b, _) => breaks(b),
        TStmt::If(_, t, e, _) => breaks(t) || breaks(e),
        _ => false,
    })
}

/// An expression made only of integer literals and operators takes its type
/// from the context (D5).
fn flexible(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) => true,
        ExprKind::Unary(UnOp::Neg | UnOp::BitNot, x) => flexible(x),
        ExprKind::Binary(op, l, r, _) if op.is_arith() || op.is_bitwise() => {
            if op.is_shift() {
                flexible(l)
            } else {
                flexible(l) && flexible(r)
            }
        }
        ExprKind::Mode(_, x) => flexible(x),
        _ => false,
    }
}

struct Checker<'a> {
    sigs: &'a Sigs,
    module: usize,
    ret: Ty,
    locals: Vec<Local>,
    scopes: Vec<Vec<(String, LocalId)>>,
    loops: u32,
    mode: ArithMode,
    diags: Diags,
    c_names: HashMap<String, usize>,
}

fn texpr(kind: TExprKind, ty: Ty, span: Span) -> TExpr {
    TExpr {
        kind,
        ty,
        span,
        cval: None,
    }
}

fn error_expr(span: Span) -> TExpr {
    texpr(TExprKind::Error, Ty::Error, span)
}

impl Checker<'_> {
    fn tyname(&self, t: &Ty) -> String {
        self.sigs.type_name(t)
    }

    fn declare(&mut self, name: &str, ty: Ty, mutable: bool) -> LocalId {
        let base = c_ident(name);
        let n = self.c_names.entry(base.clone()).or_insert(0);
        let c_name = if *n == 0 {
            base.clone()
        } else {
            format!("{base}_{n}")
        };
        *n += 1;
        self.locals.push(Local {
            name: name.to_string(),
            ty,
            mutable,
            c_name,
        });
        let id = self.locals.len() - 1;
        self.scopes
            .last_mut()
            .expect("a scope is always open")
            .push((name.to_string(), id));
        id
    }

    fn declare_checked(&mut self, name: &str, span: Span, ty: Ty, mutable: bool) -> LocalId {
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
        self.declare(name, ty, mutable)
    }

    fn find_local(&self, name: &str) -> Option<LocalId> {
        self.scopes
            .iter()
            .rev()
            .flat_map(|s| s.iter().rev())
            .find(|(n, _)| n == name)
            .map(|(_, id)| *id)
    }

    fn block(&mut self, b: &ast::Block, new_scope: bool) -> Vec<TStmt> {
        if new_scope {
            self.scopes.push(Vec::new());
        }
        let out = b.stmts.iter().filter_map(|s| self.stmt(s)).collect();
        if new_scope {
            self.scopes.pop();
        }
        out
    }

    fn scoped_block(&mut self, b: &ast::Block) -> Vec<TStmt> {
        self.block(b, true)
    }

    fn cond(&mut self, e: &Expr) -> TExpr {
        let t = self.expr(e, Some(&Ty::Bool));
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

    fn stmt(&mut self, s: &Stmt) -> Option<TStmt> {
        Some(match s {
            Stmt::Let {
                ty,
                is_const,
                name,
                name_span,
                init,
                span,
            } => {
                let declared = ty.as_ref().map(|t| {
                    crate::sigs::resolve_type(self.sigs, self.module, t, false, &mut self.diags)
                });
                let Some(init) = init else {
                    let shown = declared
                        .as_ref()
                        .map(|t| self.tyname(t))
                        .unwrap_or_else(|| "auto".into());
                    self.diags.push(
                        Diagnostic::new(
                            "E0209",
                            *name_span,
                            format!("variable `{name}` has no initial value"),
                        )
                        .label(format!("give it a value, as in `{shown} {name} = 0;`")),
                    );
                    let t = declared.unwrap_or(Ty::Error);
                    self.declare_checked(name, *name_span, t, !*is_const);
                    return None;
                };
                let value = match &declared {
                    Some(t) => {
                        let v = self.expr(init, Some(t));
                        self.coerce(v, t, init.span)
                    }
                    None => {
                        let v = self.expr(init, None);
                        if v.ty == Ty::Void {
                            self.diags.error(
                                "E0201",
                                init.span,
                                "this expression has no value to store",
                            );
                        }
                        v
                    }
                };
                let t = declared.unwrap_or_else(|| value.ty.clone());
                let id = self.declare_checked(name, *name_span, t, !*is_const);
                TStmt::Let(id, value, *span)
            }
            Stmt::Assign {
                target,
                op,
                value,
                span,
            } => {
                let place = self.place(target);
                let ty = place.ty.clone();
                let v = match op {
                    None => {
                        let v = self.expr(value, Some(&ty));
                        self.coerce(v, &ty, value.span)
                    }
                    Some(op) => self.compound(*op, &place, value),
                };
                TStmt::Assign(place, op.map(|o| (o, ArithMode::Checked)), v, *span)
            }
            Stmt::Expr(e) => {
                let t = self.expr(e, None);
                TStmt::Expr(t, e.span)
            }
            Stmt::If {
                cond,
                then,
                els,
                span,
            } => {
                let c = self.cond(cond);
                let t = self.scoped_block(then);
                let e = match els {
                    None => Vec::new(),
                    Some(s) => match s.as_ref() {
                        Stmt::Block(b) => self.scoped_block(b),
                        other => self.stmt(other).into_iter().collect(),
                    },
                };
                TStmt::If(c, t, e, *span)
            }
            Stmt::While { cond, body, span } => {
                let c = self.cond(cond);
                self.loops += 1;
                let b = self.scoped_block(body);
                self.loops -= 1;
                TStmt::While(c, b, *span)
            }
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
                let id = self.declare(var, Ty::Int(ty), false);
                let _ = var_span;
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
                if self.loops == 0 {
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
                let ret = self.ret.clone();
                match value {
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
                    Some(v) => {
                        if ret == Ty::Void {
                            self.diags
                                .error("E0201", v.span, "a `void` function returns no value");
                            return Some(TStmt::Return(None, *sp));
                        }
                        let t = self.expr(v, Some(&ret));
                        let t = self.coerce(t, &ret, v.span);
                        TStmt::Return(Some(t), *sp)
                    }
                }
            }
            Stmt::Block(b) => {
                let body = self.scoped_block(b);
                TStmt::Block(body, b.span)
            }
        })
    }

    /// `place op= value`, with the same rules as `place op value`.
    fn compound(&mut self, op: BinOp, place: &TExpr, value: &Expr) -> TExpr {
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
            self.diags.error(
                "E0201",
                value.span,
                format!(
                    "`{}=` does not apply to `{}`",
                    op.symbol(),
                    self.tyname(&ty)
                ),
            );
            return v;
        }
        self.coerce(v, &ty, value.span)
    }

    /// An expression that can be assigned to.
    fn place(&mut self, e: &Expr) -> TExpr {
        match &e.kind {
            ExprKind::Name(n) => {
                if let Some(id) = self.find_local(n) {
                    let l = &self.locals[id];
                    if !l.mutable {
                        self.diags.push(
                            Diagnostic::new(
                                "E0208",
                                e.span,
                                format!("cannot assign to `{n}`, which is a constant"),
                            )
                            .label(format!("`{n}` cannot change")),
                        );
                    }
                    return texpr(TExprKind::Local(id), l.ty.clone(), e.span);
                }
                if let Some(ItemRef::Const(_)) = self.sigs.lookup(self.module, n) {
                    self.diags.push(
                        Diagnostic::new(
                            "E0208",
                            e.span,
                            format!("cannot assign to `{n}`, which is a constant"),
                        )
                        .label(format!("`{n}` is declared with `const`")),
                    );
                    return error_expr(e.span);
                }
                self.expr(e, None)
            }
            ExprKind::Field(base, _, _) | ExprKind::Index(base, _) => {
                if let ExprKind::Name(n) = &base.kind {
                    if self.find_local(n).is_none() {
                        let t = self.expr(e, None);
                        if !t.ty.is_error() {
                            self.diags.error(
                                "E0201",
                                e.span,
                                "this expression cannot be assigned to",
                            );
                        }
                        return error_expr(e.span);
                    }
                }
                // Check the base as a place first, for the constant check.
                let _ = self.place_root_mutable(base);
                self.expr(e, None)
            }
            _ => {
                let t = self.expr(e, None);
                if !t.ty.is_error() {
                    self.diags
                        .error("E0201", e.span, "this expression cannot be assigned to");
                }
                error_expr(e.span)
            }
        }
    }

    fn place_root_mutable(&mut self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Name(n) => match self.find_local(n) {
                Some(id) => {
                    if !self.locals[id].mutable {
                        self.diags.error(
                            "E0208",
                            e.span,
                            format!("cannot assign to a part of `{n}`, which is a constant"),
                        );
                        return false;
                    }
                    true
                }
                None => true,
            },
            ExprKind::Field(b, _, _) | ExprKind::Index(b, _) => self.place_root_mutable(b),
            _ => true,
        }
    }

    /// Makes `e` fit `target`, widening when every value fits (FR-024).
    fn coerce(&mut self, e: TExpr, target: &Ty, span: Span) -> TExpr {
        if e.ty == *target || e.ty.is_error() || target.is_error() {
            return e;
        }
        if let (Ty::Int(from), Ty::Int(to)) = (&e.ty, target) {
            if from.widens_to(*to) {
                let cval = e.cval;
                let mut w = texpr(TExprKind::Widen(Box::new(e)), target.clone(), span);
                w.cval = cval;
                return w;
            }
            let (code, what) = if from.bits() > to.bits()
                || (from.signed() == to.signed())
                || *from == IntTy::Usize
            {
                ("E0202", "narrowing")
            } else {
                ("E0203", "mixing signed and unsigned")
            };
            self.diags.push(
                Diagnostic::new(
                    code,
                    span,
                    format!(
                        "expected `{}`, found `{}`: {what} is never implicit",
                        to.name(),
                        from.name()
                    ),
                )
                .help(format!(
                    "convert with `{}(...)`, which traps if the value does not fit",
                    to.name()
                )),
            );
            return error_expr(span);
        }
        self.diags.push(Diagnostic::new(
            "E0201",
            span,
            format!(
                "expected `{}`, found `{}`",
                self.tyname(target),
                self.tyname(&e.ty)
            ),
        ));
        error_expr(span)
    }

    /// The common type of two operands (FR-023, FR-026).
    fn unify(&mut self, a: TExpr, b: TExpr, span: Span) -> (TExpr, TExpr) {
        if a.ty == b.ty || a.ty.is_error() || b.ty.is_error() {
            return (a, b);
        }
        if let (Ty::Int(x), Ty::Int(y)) = (&a.ty, &b.ty) {
            let (x, y) = (*x, *y);
            if x.widens_to(y) {
                let t = b.ty.clone();
                return (self.coerce(a, &t, span), b);
            }
            if y.widens_to(x) {
                let t = a.ty.clone();
                return (a, self.coerce(b, &t, span));
            }
            if x.signed() != y.signed() {
                self.diags.push(
                    Diagnostic::new(
                        "E0203",
                        span,
                        format!(
                            "`{}` and `{}` cannot be mixed: neither holds every value of the other",
                            x.name(),
                            y.name()
                        ),
                    )
                    .help("convert one side explicitly"),
                );
                return (error_expr(a.span), error_expr(b.span));
            }
        }
        self.diags.push(Diagnostic::new(
            "E0201",
            span,
            format!(
                "mismatched types `{}` and `{}`",
                self.tyname(&a.ty),
                self.tyname(&b.ty)
            ),
        ));
        (error_expr(a.span), error_expr(b.span))
    }

    /// Checks two operands that must have the same type. A side made only of
    /// literals takes the other side's type, or `hint`, or `i32`.
    fn pair(&mut self, l: &Expr, r: &Expr, hint: Option<&Ty>) -> (TExpr, TExpr) {
        let (lf, rf) = (flexible(l), flexible(r));
        let span = l.span.to(r.span);
        match (lf, rf) {
            (false, false) => {
                let a = self.expr(l, None);
                let b = self.expr(r, None);
                self.unify(a, b, span)
            }
            (false, true) => {
                let a = self.expr(l, None);
                let t = if a.ty.is_numeric() {
                    Some(a.ty.clone())
                } else {
                    None
                };
                let b = self.expr(r, t.as_ref());
                self.unify(a, b, span)
            }
            (true, false) => {
                let b = self.expr(r, None);
                let t = if b.ty.is_numeric() {
                    Some(b.ty.clone())
                } else {
                    None
                };
                let a = self.expr(l, t.as_ref());
                self.unify(a, b, span)
            }
            (true, true) => {
                let t = hint.filter(|t| t.is_numeric()).cloned();
                let a = self.expr(l, t.as_ref());
                let b = self.expr(r, t.as_ref());
                self.unify(a, b, span)
            }
        }
    }

    fn int_literal(&mut self, v: i128, expected: Option<&Ty>, span: Span) -> TExpr {
        match expected {
            Some(Ty::Float(_)) => {
                let t = expected.cloned().unwrap_or(Ty::Error);
                texpr(TExprKind::Float(v as f64), t, span)
            }
            _ => {
                let it = match expected {
                    Some(Ty::Int(i)) => *i,
                    _ => IntTy::I32,
                };
                let v = if it.fits(v) {
                    v
                } else {
                    match self.mode {
                        ArithMode::Checked => {
                            self.out_of_range(v, it, span);
                            return error_expr(span);
                        }
                        ArithMode::Wrap => wrap_value(v, it),
                        ArithMode::Sat => v.clamp(it.min(), it.max()),
                    }
                };
                let mut t = texpr(TExprKind::Int(v), Ty::Int(it), span);
                t.cval = Some(v);
                t
            }
        }
    }

    fn out_of_range(&mut self, v: i128, it: IntTy, span: Span) {
        self.diags.push(
            Diagnostic::new(
                "E0214",
                span,
                format!("the value {v} does not fit in `{}`", it.name()),
            )
            .label(format!(
                "`{}` holds {} to {}",
                it.name(),
                it.min(),
                it.max()
            ))
            .help("use a wider type, or write the calculation inside `wrap(...)` or `sat(...)`"),
        );
    }

    fn expr(&mut self, e: &Expr, expected: Option<&Ty>) -> TExpr {
        match &e.kind {
            ExprKind::Error => error_expr(e.span),
            ExprKind::Int(v) => self.int_literal(*v as i128, expected, e.span),
            ExprKind::Char(c) => {
                let mut t = texpr(TExprKind::Int(*c as i128), Ty::Int(IntTy::U8), e.span);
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
            ExprKind::Str(_) => {
                self.diags.push(
                    Diagnostic::new("E0201", e.span, "text values arrive in stage 2").note(
                        "here a text literal is only the format of `io.print` and `io.println`",
                    ),
                );
                error_expr(e.span)
            }
            ExprKind::Name(n) => self.name(n, e.span),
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
            ExprKind::Field(base, field, fspan) => self.field(base, field, *fspan, e.span),
            ExprKind::Index(base, idx) => self.index(base, idx, e.span),
            ExprKind::Call(callee, args) => self.call(callee, args, e.span),
            ExprKind::InitList(items) => self.init_list(items, expected, e.span),
        }
    }

    fn name(&mut self, n: &str, span: Span) -> TExpr {
        if let Some(id) = self.find_local(n) {
            return texpr(TExprKind::Local(id), self.locals[id].ty.clone(), span);
        }
        match self.sigs.lookup(self.module, n) {
            Some(ItemRef::Const(c)) => self.const_value(c, span),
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

    fn const_value(&mut self, c: usize, span: Span) -> TExpr {
        let info = &self.sigs.consts[c];
        match info.value {
            ConstVal::Int(v) => {
                let mut t = texpr(TExprKind::Int(v), info.ty.clone(), span);
                t.cval = Some(v);
                t
            }
            ConstVal::Float(f) => texpr(TExprKind::Float(f), info.ty.clone(), span),
            ConstVal::Bool(b) => texpr(TExprKind::Bool(b), Ty::Bool, span),
            ConstVal::Error => error_expr(span),
        }
    }

    fn unary(&mut self, op: UnOp, inner: &Expr, expected: Option<&Ty>, span: Span) -> TExpr {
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
        let hint = if flexible(inner) { expected } else { None };
        let t = self.expr(inner, hint);
        if t.ty.is_error() {
            return t;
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
    fn const_result(&mut self, v: i128, it: IntTy, mode: ArithMode, span: Span) -> Option<i128> {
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
        }
    }

    fn binary(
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
            let hint = if flexible(l) { expected } else { None };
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
        let hint = if op.is_comparison() { None } else { expected };
        let (a, b) = self.pair(l, r, hint);
        if a.ty.is_error() || b.ty.is_error() {
            return error_expr(span);
        }
        let ty = a.ty.clone();
        let ok = if op.is_comparison() {
            match op {
                BinOp::Eq | BinOp::Ne => ty.is_numeric() || ty == Ty::Bool,
                _ => ty.is_numeric(),
            }
        } else if op.is_bitwise() || op == BinOp::Rem {
            matches!(ty, Ty::Int(_))
        } else {
            ty.is_numeric()
        };
        if !ok {
            self.diags.error(
                "E0201",
                op_span,
                format!("`{}` does not apply to `{}`", op.symbol(), self.tyname(&ty)),
            );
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

    fn module_alias(&self, base: &Expr) -> Option<(String, Target)> {
        let ExprKind::Name(n) = &base.kind else {
            return None;
        };
        if self.find_local(n).is_some() {
            return None;
        }
        self.sigs.modules[self.module]
            .imports
            .get(n)
            .map(|t| (n.clone(), *t))
    }

    fn field(&mut self, base: &Expr, field: &str, fspan: Span, span: Span) -> TExpr {
        // `T.min` and `T.max`.
        if let ExprKind::Name(n) = &base.kind {
            if self.find_local(n).is_none() {
                if let Some(prim) = Ty::from_primitive(n) {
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
                Some(ItemRef::Const(c)) => {
                    if !self.sigs.consts[c].is_pub {
                        self.private(field, &alias, span);
                    }
                    self.const_value(c, span)
                }
                Some(_) => {
                    self.diags
                        .error("E0201", span, format!("`{alias}.{field}` is not a value"));
                    error_expr(span)
                }
                None => {
                    self.diags
                        .error("E0101", fspan, format!("module `{alias}` has no `{field}`"));
                    error_expr(span)
                }
            };
        }
        let b = self.expr(base, None);
        if b.ty.is_error() {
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
            self.diags.push(
                Diagnostic::new(
                    "E0207",
                    fspan,
                    format!("struct `{}` has no field `{field}`", info.name),
                )
                .label("unknown field"),
            );
            return error_expr(span);
        };
        let f = &info.fields[idx];
        if info.module != self.module && !f.is_pub {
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

    fn private(&mut self, name: &str, module: &str, span: Span) {
        self.diags.push(
            Diagnostic::new(
                "E0302",
                span,
                format!("`{name}` is private to module `{module}`"),
            )
            .help(format!("mark it `pub` in `{module}` to use it here")),
        );
    }

    fn index(&mut self, base: &Expr, idx: &Expr, span: Span) -> TExpr {
        let b = self.expr(base, None);
        let i = self.expr(idx, Some(&Ty::Int(IntTy::Usize)));
        if b.ty.is_error() || i.ty.is_error() {
            return error_expr(span);
        }
        let Ty::Array(elem, n) = b.ty.clone() else {
            self.diags.error(
                "E0201",
                base.span,
                format!("`{}` cannot be indexed", self.tyname(&b.ty)),
            );
            return error_expr(span);
        };
        if !matches!(i.ty, Ty::Int(_)) {
            self.diags.error(
                "E0201",
                idx.span,
                format!(
                    "an index must be an integer, found `{}`",
                    self.tyname(&i.ty)
                ),
            );
            return error_expr(span);
        }
        if let Some(v) = i.cval {
            if v < 0 || v >= n as i128 {
                let what = match &base.kind {
                    ExprKind::Name(nm) => format!("`{nm}`"),
                    _ => "the array".into(),
                };
                self.diags.push(
                    Diagnostic::new(
                        "E0401",
                        idx.span,
                        format!("index {v} is out of bounds for an array of {n} elements"),
                    )
                    .label(format!("{what} has positions 0 to {}", n - 1)),
                );
                return error_expr(span);
            }
        }
        texpr(TExprKind::Index(Box::new(b), Box::new(i), n), *elem, span)
    }

    fn call(&mut self, callee: &Expr, args: &[Expr], span: Span) -> TExpr {
        match &callee.kind {
            ExprKind::Name(n) if self.find_local(n).is_none() => {
                if let Some(Ty::Int(it)) = Ty::from_primitive(n) {
                    return self.convert(ConvKind::Checked, it, args, span);
                }
                if let Some(t @ Ty::Float(_)) = Ty::from_primitive(n) {
                    return self.convert_float(t, args, span);
                }
                match self.sigs.lookup(self.module, n) {
                    Some(ItemRef::Fn(f)) => self.call_fn(f, args, span),
                    Some(_) => {
                        self.diags
                            .error("E0201", callee.span, format!("`{n}` is not a function"));
                        self.args_only(args);
                        error_expr(span)
                    }
                    None => {
                        self.diags.push(
                            Diagnostic::new(
                                "E0101",
                                callee.span,
                                format!("cannot find function `{n}` in this scope"),
                            )
                            .label("not declared"),
                        );
                        self.args_only(args);
                        error_expr(span)
                    }
                }
            }
            ExprKind::Field(base, method, mspan) => {
                if let ExprKind::Name(b) = &base.kind {
                    if self.find_local(b).is_none() {
                        if let Some(Ty::Int(it)) = Ty::from_primitive(b) {
                            let kind = match method.as_str() {
                                "wrap" => ConvKind::Wrap,
                                "sat" => ConvKind::Sat,
                                _ => {
                                    self.diags.error(
                                        "E0101",
                                        *mspan,
                                        format!("`{b}` has no function `{method}`"),
                                    );
                                    return error_expr(span);
                                }
                            };
                            return self.convert(kind, it, args, span);
                        }
                    }
                }
                if let Some((alias, target)) = self.module_alias(base) {
                    return match target {
                        Target::StdIo => self.io_call(method, *mspan, args, span),
                        Target::Module(m) => match self.sigs.lookup(m, method) {
                            Some(ItemRef::Fn(f)) => {
                                if !self.sigs.fns[f].is_pub {
                                    self.private(method, &alias, span);
                                }
                                self.call_fn(f, args, span)
                            }
                            _ => {
                                self.diags.error(
                                    "E0101",
                                    *mspan,
                                    format!("module `{alias}` has no function `{method}`"),
                                );
                                self.args_only(args);
                                error_expr(span)
                            }
                        },
                    };
                }
                if method == "len" {
                    let b = self.expr(base, None);
                    if !args.is_empty() {
                        self.diags
                            .error("E0205", span, "`len()` takes no arguments");
                    }
                    return match b.ty {
                        Ty::Array(_, n) => {
                            let mut t =
                                texpr(TExprKind::Int(n as i128), Ty::Int(IntTy::Usize), span);
                            t.cval = Some(n as i128);
                            t
                        }
                        Ty::Error => error_expr(span),
                        ref other => {
                            self.diags.error(
                                "E0207",
                                *mspan,
                                format!("`{}` has no `len()`", self.tyname(other)),
                            );
                            error_expr(span)
                        }
                    };
                }
                if let ExprKind::Name(b) = &base.kind {
                    if self.find_local(b).is_none() && self.sigs.lookup(self.module, b).is_none() {
                        self.diags.push(
                            Diagnostic::new(
                                "E0101",
                                base.span,
                                format!("cannot find `{b}` in this scope"),
                            )
                            .label("not declared")
                            .help(if b == "io" {
                                "add `import std.io;` at the top of the file"
                            } else {
                                "import the module that declares it"
                            }),
                        );
                        self.args_only(args);
                        return error_expr(span);
                    }
                }
                let b = self.expr(base, None);
                if let Ty::Int(it) = b.ty {
                    return self.bit_method(it, b, method, *mspan, args, span);
                }
                if !b.ty.is_error() {
                    self.diags.error(
                        "E0201",
                        *mspan,
                        format!("`{}` has no function `{method}`", self.tyname(&b.ty)),
                    );
                }
                self.args_only(args);
                error_expr(span)
            }
            _ => {
                let t = self.expr(callee, None);
                if !t.ty.is_error() {
                    self.diags
                        .error("E0201", callee.span, "this is not a function");
                }
                self.args_only(args);
                error_expr(span)
            }
        }
    }

    /// `bit`, `with_bit`, `field` and `with_field` on an integer. Positions
    /// and values known at compile time are checked here (`E0401`, `E0214`);
    /// the others by the runtime (traps `bounds` and `convert`).
    fn bit_method(
        &mut self,
        it: IntTy,
        recv: TExpr,
        method: &str,
        mspan: Span,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let Some(op) = BitOp::from_name(method) else {
            self.diags.push(
                Diagnostic::new(
                    "E0207",
                    mspan,
                    format!("`{}` has no method `{method}`", it.name()),
                )
                .help("integers have `bit`, `with_bit`, `field` and `with_field`"),
            );
            self.args_only(args);
            return error_expr(span);
        };
        if args.len() != op.arity() {
            self.diags.error(
                "E0205",
                span,
                format!(
                    "`{}` takes {} argument{}: `{}{}`, found {}",
                    op.name(),
                    op.arity(),
                    if op.arity() == 1 { "" } else { "s" },
                    op.name(),
                    op.params(),
                    args.len()
                ),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let width = it.bits() as i128;
        let positions = if op == BitOp::Bit || op == BitOp::WithBit {
            1
        } else {
            2
        };
        let mut targs = Vec::new();
        let mut ok = true;
        for (i, a) in args.iter().enumerate() {
            let t = if i < positions {
                let t = self.expr(a, None);
                if !t.ty.is_error() && !matches!(t.ty, Ty::Int(_)) {
                    self.diags.error(
                        "E0202",
                        a.span,
                        format!(
                            "a bit position must be an integer, found `{}`",
                            self.tyname(&t.ty)
                        ),
                    );
                    ok = false;
                }
                t
            } else if op == BitOp::WithBit {
                let t = self.expr(a, Some(&Ty::Bool));
                self.coerce(t, &Ty::Bool, a.span)
            } else {
                let t = self.expr(a, Some(&Ty::Int(it)));
                self.coerce(t, &Ty::Int(it), a.span)
            };
            ok &= !t.ty.is_error();
            targs.push(t);
        }
        if !ok || recv.ty.is_error() {
            return error_expr(span);
        }
        let out_of_range = |what: &str, v: i128| {
            Diagnostic::new(
                "E0401",
                span,
                format!("{what} {v} is out of range for `{}`", it.name()),
            )
        };
        let cv = |k: usize| targs[k].cval;
        match op {
            BitOp::Bit | BitOp::WithBit => {
                if let Some(p) = cv(0) {
                    if p < 0 || p >= width {
                        self.diags.push(out_of_range("bit", p).label(format!(
                            "`{}` has bits 0 to {}",
                            it.name(),
                            width - 1
                        )));
                        return error_expr(span);
                    }
                }
            }
            BitOp::Field | BitOp::WithField => {
                let (s, w) = (cv(0), cv(1));
                let label = format!("`{}` has bits 0 to {}", it.name(), width - 1);
                if let Some(s) = s.filter(|&s| s < 0 || s >= width) {
                    self.diags.push(out_of_range("start bit", s).label(label));
                    return error_expr(span);
                }
                if let Some(w) = w.filter(|&w| w < 1 || w > width) {
                    self.diags
                        .push(out_of_range("field width", w).label("a field has 1 bit or more"));
                    return error_expr(span);
                }
                if let (Some(s), Some(w)) = (s, w) {
                    if s + w > width {
                        self.diags.push(
                            Diagnostic::new(
                                "E0401",
                                span,
                                format!(
                                    "a field of {w} bits from bit {s} goes past bit {} of `{}`",
                                    width - 1,
                                    it.name()
                                ),
                            )
                            .label(label),
                        );
                        return error_expr(span);
                    }
                }
                if op == BitOp::WithField {
                    if let (Some(w), Some(v)) = (w, cv(2)) {
                        let max = (1i128 << w) - 1;
                        if v < 0 || v > max {
                            self.diags.push(
                                Diagnostic::new(
                                    "E0214",
                                    args[2].span,
                                    format!("{v} does not fit in a field of {w} bits"),
                                )
                                .label(format!("a field of {w} bits holds 0 to {max}")),
                            );
                            return error_expr(span);
                        }
                    }
                }
            }
        }
        let ty = if op == BitOp::Bit {
            Ty::Bool
        } else {
            Ty::Int(it)
        };
        texpr(TExprKind::BitMethod(op, Box::new(recv), targs), ty, span)
    }

    fn args_only(&mut self, args: &[Expr]) {
        for a in args {
            if !matches!(a.kind, ExprKind::Str(_)) {
                self.expr(a, None);
            }
        }
    }

    fn call_fn(&mut self, f: usize, args: &[Expr], span: Span) -> TExpr {
        let info = &self.sigs.fns[f];
        if args.len() != info.params.len() {
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    span,
                    format!(
                        "`{}` takes {} argument{}, but {} {} given",
                        info.name,
                        info.params.len(),
                        if info.params.len() == 1 { "" } else { "s" },
                        args.len(),
                        if args.len() == 1 { "was" } else { "were" }
                    ),
                )
                .label("wrong number of arguments"),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let params: Vec<Ty> = info.params.iter().map(|p| p.1.clone()).collect();
        let ret = info.ret.clone();
        let mut targs = Vec::new();
        for (a, pt) in args.iter().zip(&params) {
            let t = self.expr(a, Some(pt));
            if t.ty.is_error() || pt.is_error() {
                targs.push(t);
                continue;
            }
            if t.ty != *pt {
                let ok = matches!((&t.ty, pt), (Ty::Int(x), Ty::Int(y)) if x.widens_to(*y));
                if !ok {
                    self.diags.push(Diagnostic::new(
                        "E0205",
                        a.span,
                        format!(
                            "expected an argument of type `{}`, found `{}`",
                            self.tyname(pt),
                            self.tyname(&t.ty)
                        ),
                    ));
                    targs.push(error_expr(a.span));
                    continue;
                }
            }
            let t = self.coerce(t, pt, a.span);
            targs.push(t);
        }
        texpr(TExprKind::Call(f, targs), ret, span)
    }

    fn convert(&mut self, kind: ConvKind, to: IntTy, args: &[Expr], span: Span) -> TExpr {
        if args.len() != 1 {
            self.diags
                .error("E0205", span, "a conversion takes exactly one value");
            self.args_only(args);
            return error_expr(span);
        }
        let a = self.expr(&args[0], None);
        if a.ty.is_error() {
            return error_expr(span);
        }
        if !a.ty.is_numeric() {
            self.diags.error(
                "E0201",
                args[0].span,
                format!("cannot convert `{}` to `{}`", self.tyname(&a.ty), to.name()),
            );
            return error_expr(span);
        }
        if matches!(a.ty, Ty::Float(_)) && kind == ConvKind::Wrap {
            self.diags.error(
                "E0201",
                args[0].span,
                "`wrap` converts between integers; use `T(...)` or `T.sat(...)`",
            );
            return error_expr(span);
        }
        let cval = a.cval.map(|v| match kind {
            ConvKind::Wrap => wrap_value(v, to),
            ConvKind::Sat => v.clamp(to.min(), to.max()),
            ConvKind::Checked => v,
        });
        if kind == ConvKind::Checked {
            if let Some(v) = cval {
                if !to.fits(v) {
                    self.out_of_range(v, to, args[0].span);
                    return error_expr(span);
                }
            }
        }
        let mut t = texpr(TExprKind::Convert(kind, Box::new(a)), Ty::Int(to), span);
        t.cval = cval;
        t
    }

    fn convert_float(&mut self, to: Ty, args: &[Expr], span: Span) -> TExpr {
        if args.len() != 1 {
            self.diags
                .error("E0205", span, "a conversion takes exactly one value");
            return error_expr(span);
        }
        let a = self.expr(&args[0], None);
        if a.ty.is_error() {
            return error_expr(span);
        }
        if !a.ty.is_numeric() {
            self.diags.error(
                "E0201",
                args[0].span,
                format!("cannot convert `{}` to a number", self.tyname(&a.ty)),
            );
            return error_expr(span);
        }
        texpr(TExprKind::Convert(ConvKind::Checked, Box::new(a)), to, span)
    }

    fn io_call(&mut self, name: &str, nspan: Span, args: &[Expr], span: Span) -> TExpr {
        if name == "print" || name == "println" {
            return self.print(name == "println", args, span);
        }
        if let Some(it) = name.strip_prefix("ask_").and_then(IntTy::from_name) {
            let prompt = match args {
                [Expr {
                    kind: ExprKind::Str(s),
                    ..
                }] => s.clone(),
                _ => {
                    self.diags.error(
                        "E0205",
                        span,
                        format!("`io.{name}` takes one text literal, the question"),
                    );
                    return error_expr(span);
                }
            };
            return texpr(TExprKind::Ask(it, prompt), Ty::Int(it), span);
        }
        self.diags.error(
            "E0101",
            nspan,
            format!("module `io` has no function `{name}`"),
        );
        self.args_only(args);
        error_expr(span)
    }

    fn print(&mut self, newline: bool, args: &[Expr], span: Span) -> TExpr {
        let Some(Expr {
            kind: ExprKind::Str(fmt),
            span: fspan,
            ..
        }) = args.first()
        else {
            self.diags.error(
                "E0205",
                span,
                "the first argument of `io.print` is a text literal, the format",
            );
            self.args_only(args);
            return error_expr(span);
        };
        let fspan = *fspan;
        let mut positional: Vec<TExpr> = args[1..]
            .iter()
            .map(|a| self.expr(a, None))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let mut parts = Vec::new();
        let mut text = Vec::new();
        let mut i = 0;
        let mut holes = 0;
        let mut bad = false;
        while i < fmt.len() {
            let c = fmt[i];
            if c == b'{' && fmt.get(i + 1) == Some(&b'{') {
                text.push(b'{');
                i += 2;
                continue;
            }
            if c == b'}' && fmt.get(i + 1) == Some(&b'}') {
                text.push(b'}');
                i += 2;
                continue;
            }
            if c == b'{' {
                let Some(close) = fmt[i..].iter().position(|&x| x == b'}') else {
                    self.diags
                        .error("E0002", fspan, "a `{` in the format is not closed");
                    bad = true;
                    break;
                };
                let inside = String::from_utf8_lossy(&fmt[i + 1..i + close]).to_string();
                if !text.is_empty() {
                    parts.push(FmtPart::Text(std::mem::take(&mut text)));
                }
                if inside.is_empty() {
                    holes += 1;
                    match positional.pop() {
                        Some(v) => parts.push(FmtPart::Value(v)),
                        None => bad = true,
                    }
                } else {
                    let v = self.format_path(inside.trim(), fspan);
                    parts.push(FmtPart::Value(v));
                }
                i += close + 1;
                continue;
            }
            text.push(c);
            i += 1;
        }
        if !text.is_empty() {
            parts.push(FmtPart::Text(text));
        }
        if bad || !positional.is_empty() {
            let given = args.len() - 1;
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    span,
                    format!(
                        "the format has {holes} `{{}}`, but {given} value{} {} given",
                        if given == 1 { "" } else { "s" },
                        if given == 1 { "was" } else { "were" }
                    ),
                )
                .label("each `{}` takes the next value"),
            );
            return error_expr(span);
        }
        for p in &parts {
            if let FmtPart::Value(v) = p {
                if !(v.ty.is_numeric() || v.ty == Ty::Bool || v.ty.is_error()) {
                    self.diags.error(
                        "E0201",
                        v.span,
                        format!("a value of type `{}` cannot be written", self.tyname(&v.ty)),
                    );
                }
            }
        }
        texpr(TExprKind::Print { newline, parts }, Ty::Void, span)
    }

    /// `{name}` or `{name.field.field}` inside a format (FR-073).
    fn format_path(&mut self, path: &str, span: Span) -> TExpr {
        let is_path = !path.is_empty()
            && path.split('.').all(|seg| {
                seg.chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                    && seg.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            });
        if !is_path {
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    span,
                    format!("`{{{path}}}` is not a variable or a field"),
                )
                .label("only the name of a variable or of a field goes inside the braces")
                .help(format!("write `{{}}` and pass the value after the format: `io.println(\"{{}}\", {path})`")),
            );
            return error_expr(span);
        }
        let mut segs = path.split('.');
        let first = segs.next().unwrap_or("");
        let mut cur = match self.find_local(first) {
            Some(id) => texpr(TExprKind::Local(id), self.locals[id].ty.clone(), span),
            None => match self.sigs.lookup(self.module, first) {
                Some(ItemRef::Const(c)) => self.const_value(c, span),
                _ => {
                    self.diags.push(
                        Diagnostic::new(
                            "E0101",
                            span,
                            format!("cannot find `{first}` in this scope"),
                        )
                        .label(format!("`{{{path}}}` names a variable that does not exist")),
                    );
                    return error_expr(span);
                }
            },
        };
        for seg in segs {
            let Ty::Struct(sid) = cur.ty.clone() else {
                self.diags.error(
                    "E0207",
                    span,
                    format!("`{}` has no field `{seg}`", self.tyname(&cur.ty)),
                );
                return error_expr(span);
            };
            let info = &self.sigs.structs[sid.0];
            let Some(idx) = info.fields.iter().position(|f| f.name == seg) else {
                self.diags.error(
                    "E0207",
                    span,
                    format!("struct `{}` has no field `{seg}`", info.name),
                );
                return error_expr(span);
            };
            if info.module != self.module && !info.fields[idx].is_pub {
                self.diags.error(
                    "E0303",
                    span,
                    format!("field `{seg}` of `{}` is private", info.name),
                );
            }
            let ty = info.fields[idx].ty.clone();
            cur = texpr(TExprKind::Field(Box::new(cur), idx), ty, span);
        }
        cur
    }

    fn init_list(&mut self, items: &[InitItem], expected: Option<&Ty>, span: Span) -> TExpr {
        let Some(target) = expected.cloned() else {
            self.diags.push(
                Diagnostic::new("E0201", span, "the type of `{ ... }` is not known here")
                    .help("declare the variable with its type"),
            );
            return error_expr(span);
        };
        if items.is_empty() {
            return match target {
                Ty::Struct(_) | Ty::Array(..) | Ty::Int(_) | Ty::Float(_) | Ty::Bool => {
                    texpr(TExprKind::Zero, target, span)
                }
                _ => error_expr(span),
            };
        }
        match target.clone() {
            Ty::Struct(sid) => {
                let info = self.sigs.structs[sid.0].clone();
                let mut out: Vec<(usize, TExpr)> = Vec::new();
                for it in items {
                    match it {
                        InitItem::Positional(e) => {
                            self.diags.push(
                                Diagnostic::new(
                                    "E0002",
                                    e.span,
                                    "the fields of a struct are given by name",
                                )
                                .help(format!(
                                    "write `{{ .{} = ... }}`",
                                    info.fields.first().map_or("field", |f| f.name.as_str())
                                )),
                            );
                            return error_expr(span);
                        }
                        InitItem::Named(name, nspan, e) => {
                            let Some(idx) = info.fields.iter().position(|f| f.name == *name) else {
                                self.diags.error(
                                    "E0207",
                                    *nspan,
                                    format!("struct `{}` has no field `{name}`", info.name),
                                );
                                self.expr(e, None);
                                continue;
                            };
                            if out.iter().any(|(i, _)| *i == idx) {
                                self.diags.error(
                                    "E0102",
                                    *nspan,
                                    format!("field `{name}` is given twice"),
                                );
                            }
                            if info.module != self.module && !info.fields[idx].is_pub {
                                self.diags.error(
                                    "E0303",
                                    *nspan,
                                    format!("field `{name}` of `{}` is private", info.name),
                                );
                            }
                            let fty = info.fields[idx].ty.clone();
                            let v = self.expr(e, Some(&fty));
                            let v = self.coerce(v, &fty, e.span);
                            out.push((idx, v));
                        }
                    }
                }
                texpr(TExprKind::InitStruct(sid, out), target, span)
            }
            Ty::Array(elem, n) => {
                let mut out = Vec::new();
                for it in items {
                    match it {
                        InitItem::Positional(e) => {
                            let v = self.expr(e, Some(&elem));
                            out.push(self.coerce(v, &elem, e.span));
                        }
                        InitItem::Named(_, nspan, _) => {
                            self.diags.error(
                                "E0002",
                                *nspan,
                                "the elements of an array have no names",
                            );
                            return error_expr(span);
                        }
                    }
                }
                if out.len() as u64 != n {
                    self.diags.error(
                        "E0201",
                        span,
                        format!("expected {n} elements, found {}", out.len()),
                    );
                    return error_expr(span);
                }
                texpr(TExprKind::InitArray(out), target, span)
            }
            Ty::Error => error_expr(span),
            other => {
                self.diags.error(
                    "E0201",
                    span,
                    format!("`{}` is not a struct or an array", self.tyname(&other)),
                );
                error_expr(span)
            }
        }
    }
}

/// The value that `v` becomes when it wraps around in `it`.
pub fn wrap_value(v: i128, it: IntTy) -> i128 {
    let bits = it.bits();
    let m = v.rem_euclid(1i128 << bits);
    if it.signed() && m > it.max() {
        m - (1i128 << bits)
    } else {
        m
    }
}
