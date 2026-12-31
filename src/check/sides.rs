//! The side of an `if`, or the case of a `switch`, that a condition known
//! while compiling keeps, and what is left out (Chapter 31, rules 1 to 4 of
//! `specs/038-at-compile-time`).
//!
//! A side left out was parsed, and its names are looked up here, with no
//! types: a field or a method needs them, and waits for a compilation that
//! keeps the side.

use super::*;
use crate::ast::{ArrayLen, ClosureBody, InitItem, OrElse, PatKind, TypeKind};
use crate::evaluate::{self, Bodies, Value};

/// How much a condition may take. It calls nothing, so it is short.
const STEPS: u64 = 100_000;

/// Whether an expression has only what may be known while compiling. For
/// `&&` and `||` the first side says it, as the other may not matter.
fn may_be_known(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Int(_) | TExprKind::Float(_) | TExprKind::Bool(_) | TExprKind::Str(_) => true,
        TExprKind::Global(_) | TExprKind::EnumValue(..) => true,
        TExprKind::Binary(BinOp::And | BinOp::Or, a, _, _) => may_be_known(a),
        TExprKind::Binary(_, a, b, _) => may_be_known(a) && may_be_known(b),
        TExprKind::Unary(_, a, _)
        | TExprKind::Field(a, _)
        | TExprKind::Len(a)
        | TExprKind::Is(a, _)
        | TExprKind::EnumNumber(a) => may_be_known(a),
        TExprKind::Index { base, idx, .. } => may_be_known(base) && may_be_known(idx),
        TExprKind::Call(_, args) => args.iter().all(may_be_known),
        TExprKind::InitStruct(_, fields) => fields.iter().all(|(_, x)| may_be_known(x)),
        TExprKind::InitArray(items) => items.iter().all(may_be_known),
        TExprKind::Borrow(x)
        | TExprKind::Deref(x)
        | TExprKind::Widen(x)
        | TExprKind::Convert(_, x)
        | TExprKind::WrapSome(x) => may_be_known(x),
        TExprKind::Zero | TExprKind::NoneValue => true,
        _ => false,
    }
}

/// Whether a condition gives a name to a part of what it looks at.
pub(super) fn binds(e: &TExpr) -> bool {
    let mut names = Vec::new();
    each_part(e, &mut |x| {
        if let TExprKind::Is(_, p) = &x.kind {
            p.binds(&mut names);
        }
    });
    !names.is_empty()
}

impl Checker<'_> {
    /// The value of an expression, when it is known while compiling.
    /// One that calls functions is a question for the next round.
    pub(super) fn known(&mut self, e: &TExpr) -> Option<Value> {
        // The editor shows what goes at the cursor in any side.
        if crate::names::has_cursor() || !may_be_known(e) {
            return None;
        }
        if evaluate::calls(e) {
            // Its variables have no value: what reads one is not known.
            let v = self.asked(e.span, |c| {
                TFn::giving(e.clone(), c.locals.clone(), Vec::new())
            })?;
            return evaluate::from_const(self.sigs, &e.ty, &v);
        }
        let bodies = Bodies::default();
        evaluate::run(self.sigs, &bodies, (e, &self.locals), STEPS)
            .0
            .ok()
    }

    /// The answer to a question that the program can do without, asked now if
    /// it was not.
    fn asked(&mut self, at: Span, body: impl FnOnce(&Self) -> TFn) -> Option<ConstVal> {
        if self.sigs.abstract_inst(self.fn_id) {
            return None;
        }
        let mut key = (at, self.env.args.clone());
        let copies = self.copies.iter().map(|c| GenArg::Val(Some((*c).into())));
        key.1.extend(copies);
        if let Some(got) = self.sigs.answers.get(&key) {
            return got.as_ref().ok().cloned();
        }
        let body = body(self);
        self.questions.push(Question {
            key,
            of: None,
            condition: true,
            body,
        });
        None
    }

    /// Whether the arguments of a call are known and break a contract that
    /// calls functions.
    pub(super) fn known_broken(&mut self, c: &Clause, args: &[TExpr], call: Span) -> bool {
        if !evaluate::calls(&c.cond) || !args.iter().all(may_be_known) {
            return false;
        }
        // The call may be a question of its own, at its place.
        let at = Span {
            lo: call.hi,
            ..call
        };
        self.asked(at, |_| c.with(args)) == Some(ConstVal::Bool(false))
    }

    /// Whether one of the patterns takes the value.
    pub(super) fn serves(&self, pats: &[TPat], v: &Value) -> bool {
        evaluate::matches(self.sigs, pats, v)
    }

    /// Notes that a side stays in the program.
    pub(super) fn keeps(&self, side: Span) {
        self.sigs.sides.borrow_mut().kept.insert(side);
    }

    /// Leaves a side out of the program.
    pub(super) fn leaves_out(&mut self, side: &ast::Block, binds: &[ast::Pattern]) {
        self.sigs.sides.borrow_mut().left.insert(side.span);
        let mut names = Names {
            c: self,
            own: Vec::new(),
        };
        names.block(side, |n| binds.iter().for_each(|p| n.pattern(p)));
        self.shown(|c| {
            c.block(side, true);
        });
    }

    /// The names of a side left out, with their types where they have one,
    /// for the editor alone: nothing else of this check stays.
    pub(super) fn shown(&mut self, check: impl FnOnce(&mut Self)) {
        if !crate::names::for_the_editor() {
            return;
        }
        let diags = std::mem::take(&mut self.diags);
        let pools = self.pools.clone();
        let globals = self.globals.clone();
        let seen = self.closure.as_ref().map(|c| c.seen.clone());
        let literals = self.literals.clone();
        let sizes = (
            self.locals.len(),
            self.dyn_uses.len(),
            self.fn_uses.len(),
            self.hashed.len(),
            self.held.len(),
            self.literal_cuts.len(),
        );
        let asked = self.sigs.requests.borrow().len();
        let missed = self.sigs.missed.get();
        let late = std::mem::take(&mut self.late);
        check(self);
        self.late = late;
        self.sigs.missed.set(missed);
        self.sigs.requests.borrow_mut().truncate(asked);
        self.locals.truncate(sizes.0);
        self.dyn_uses.truncate(sizes.1);
        self.fn_uses.truncate(sizes.2);
        self.hashed.truncate(sizes.3);
        self.held.truncate(sizes.4);
        self.literal_cuts.truncate(sizes.5);
        self.literals = literals;
        if let (Some(c), Some(seen)) = (&mut self.closure, seen) {
            c.seen = seen;
        }
        self.globals = globals;
        self.pools = pools;
        self.diags = diags;
    }

    /// The same, for what comes after `else`.
    pub(super) fn leaves_out_else(&mut self, s: &Stmt) {
        match s {
            Stmt::Block(b) => self.leaves_out(b, &[]),
            Stmt::If { span, .. } => {
                self.sigs.sides.borrow_mut().left.insert(*span);
                let mut names = Names {
                    c: self,
                    own: Vec::new(),
                };
                names.stmt(s);
                self.shown(|c| {
                    c.stmt(s);
                });
            }
            _ => {}
        }
    }
}

/// Looks up the names of a side left out.
pub(super) struct Names<'c, 'a> {
    pub(super) c: &'c mut Checker<'a>,
    /// The variables declared inside it.
    pub(super) own: Vec<String>,
}

impl Names<'_, '_> {
    pub(super) fn block(&mut self, b: &ast::Block, first: impl FnOnce(&mut Self)) {
        let before = self.own.len();
        first(self);
        b.stmts.iter().for_each(|s| self.stmt(s));
        self.own.truncate(before);
    }

    fn unknown(&mut self, code: &'static str, span: Span, message: String) {
        let d = Diagnostic::new(code, span, message).label("not declared");
        self.c.diags.push(d);
    }

    fn or_else(&mut self, e: &OrElse) {
        match e {
            OrElse::Value(e) => self.expr(e),
            OrElse::Block(b) => self.block(b, |_| {}),
        }
    }

    pub(super) fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let {
                ty,
                name,
                init,
                els,
                ..
            } => {
                ty.iter().for_each(|t| self.ty(t));
                init.iter().for_each(|e| self.expr(e));
                els.iter().for_each(|e| self.or_else(e));
                self.own.push(name.clone());
            }
            Stmt::Assign {
                target, value, els, ..
            } => {
                self.expr(target);
                self.expr(value);
                els.iter().for_each(|e| self.or_else(e));
            }
            Stmt::Expr(e) | Stmt::Discard(e, _) => self.expr(e),
            Stmt::TryElse(e, els, _) => {
                self.expr(e);
                self.or_else(els);
            }
            Stmt::If {
                cond, then, els, ..
            } => {
                self.block(then, |n| n.expr(cond));
                els.iter().for_each(|s| self.stmt(s));
            }
            Stmt::While { cond, body, .. } => self.block(body, |n| n.expr(cond)),
            Stmt::For {
                var,
                start,
                end,
                step,
                body,
                ..
            } => {
                self.expr(start);
                self.expr(end);
                step.iter().for_each(|e| self.expr(e));
                self.block(body, |n| n.own.push(var.clone()));
            }
            Stmt::ForEach {
                var, iter, body, ..
            } => {
                self.expr(iter);
                self.block(body, |n| n.own.push(var.clone()));
            }
            Stmt::Return(e, _) => e.iter().for_each(|e| self.expr(e)),
            Stmt::Defer(s, _) => self.stmt(s),
            Stmt::Block(b) => self.block(b, |_| {}),
            Stmt::Switch {
                scrutinee, cases, ..
            } => {
                self.expr(scrutinee);
                for c in cases {
                    self.block(&c.body, |n| c.patterns.iter().for_each(|p| n.pattern(p)));
                }
            }
            Stmt::Select { cases, default, .. } => {
                for c in cases {
                    self.block(&c.body, |n| n.expr(&c.cond));
                    c.els.iter().for_each(|b| self.block(b, |_| {}));
                }
                default.iter().for_each(|b| self.block(b, |_| {}));
            }
            Stmt::Break(_) | Stmt::Continue(_) => {}
        }
    }

    pub(super) fn pattern(&mut self, p: &ast::Pattern) {
        match &p.kind {
            PatKind::Bind(n) => self.own.push(n.clone()),
            PatKind::Variant(path, data) => {
                if let Some(first) = path.first() {
                    self.name(first, p.span);
                }
                data.iter().flatten().for_each(|p| self.pattern(p));
            }
            PatKind::Some(Some(p)) | PatKind::Ok(p) | PatKind::Err(p) => self.pattern(p),
            _ => {}
        }
    }

    /// Whether the name is of something, of any kind.
    fn exists(&self, n: &str) -> bool {
        let c = &self.c;
        self.own.iter().any(|o| o == n)
            || c.find_local(n).is_some()
            || c.env.get(n).is_some()
            || c.sigs.lookup(c.module, n).is_some()
            || c.sigs.alias(c.module, n).is_some()
            || c.sigs.modules[c.module].imports.contains_key(n)
            || Ty::from_primitive(n).is_some()
            || matches!(n, "Self" | "str" | "take" | "panic" | "assert")
            || c.in_library()
    }

    fn name(&mut self, n: &str, span: Span) {
        let c = &self.c;
        let own = self.own.iter().any(|o| o == n) || c.find_local(n).is_some();
        if let (false, Some(item)) = (own, c.sigs.lookup(c.module, n)) {
            crate::names::record(span, item.def());
        }
        if !self.exists(n) {
            let message = format!("cannot find `{n}` in this scope");
            self.unknown("E0101", span, message);
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Name(n) => self.name(n, e.span),
            ExprKind::Field(b, f, at) => {
                if let Some(option) = self.c.option(e) {
                    if let Err(d) = option {
                        self.c.diags.push(*d);
                    }
                    return;
                }
                self.expr(b);
                self.member(b, f, *at);
            }
            ExprKind::Index(a, b) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Call(f, args) => {
                self.expr(f);
                args.iter().for_each(|a| self.expr(a));
                let name = match &f.kind {
                    ExprKind::Name(n) | ExprKind::Field(_, n, _) => n.as_str(),
                    _ => "",
                };
                if let (Some(a), "print" | "println" | "eprint" | "eprintln" | "format") =
                    (args.first(), name)
                {
                    self.format(a);
                }
            }
            ExprKind::Generic(b, types) => {
                self.expr(b);
                types.iter().for_each(|t| self.ty(t));
            }
            ExprKind::Unary(_, a)
            | ExprKind::Mode(_, a)
            | ExprKind::Borrow(a)
            | ExprKind::NamedArg(_, _, a)
            | ExprKind::Try(a) => self.expr(a),
            ExprKind::Binary(_, a, b, _) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::InitList(items) => {
                for i in items {
                    match i {
                        InitItem::Positional(e) | InitItem::Named(_, _, e) => self.expr(e),
                    }
                }
            }
            ExprKind::Slice(a, b, c) => {
                self.expr(a);
                self.expr(b);
                self.expr(c);
            }
            ExprKind::Is(a, p) => {
                self.expr(a);
                self.pattern(p);
            }
            ExprKind::Closure(c) => {
                let before = self.own.len();
                for (n, at) in c.carried.iter().flatten() {
                    self.name(n, *at);
                }
                self.own.extend(c.params.iter().map(|(n, _)| n.clone()));
                match &c.body {
                    ClosureBody::Expr(e) => self.expr(e),
                    ClosureBody::Block(b) => self.block(b, |_| {}),
                }
                self.own.truncate(before);
            }
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Char(_)
            | ExprKind::Str(_)
            | ExprKind::None
            | ExprKind::Error => {}
        }
    }

    /// `module.name`, where the module is one of the program.
    fn member(&mut self, base: &Expr, name: &str, at: Span) {
        let ExprKind::Name(alias) = &base.kind else {
            return;
        };
        if self.own.contains(alias) {
            return;
        }
        let (alias, m) = match self.c.module_alias(base) {
            Some((alias, Target::Module(m))) => (alias, m),
            _ => return,
        };
        match self.c.sigs.lookup(m, name) {
            Some(item) => crate::names::record(at, item.def()),
            // The functions the compiler gives `std.mem` are only the library's.
            None if Some(m) == self.c.mem_module() => {}
            None => self.unknown("E0101", at, format!("module `{alias}` has no `{name}`")),
        }
    }

    /// The names in the braces of a format.
    fn format(&mut self, e: &Expr) {
        let ExprKind::Str(text) = &e.kind else {
            return;
        };
        let text = String::from_utf8_lossy(text)
            .replace("{{", "")
            .replace("}}", "");
        for hole in text.split('{').skip(1) {
            let inside = hole.split('}').next().unwrap_or("");
            let word = |c: char| !(c.is_alphanumeric() || c == '_');
            let name = inside.split(word).next().unwrap_or("");
            if !name.is_empty() {
                self.name(name, e.span);
            }
        }
    }

    fn ty(&mut self, t: &ast::TypeExpr) {
        let mut named = |module: &Option<String>, name: &str| match module {
            None if !self.exists(name) && !matches!(name, "auto" | "void") => {
                self.unknown("E0103", t.span, format!("unknown type `{name}`"));
            }
            None => {}
            Some(m) => {
                let c = &self.c;
                match c.sigs.modules[c.module].imports.get(m) {
                    None => self.name(m, t.span),
                    Some(Target::Module(o)) if c.sigs.lookup(*o, name).is_none() => {
                        self.unknown("E0103", t.span, format!("unknown type `{m}.{name}`"));
                    }
                    _ => {}
                }
            }
        };
        match &t.kind {
            TypeKind::Named(m, n) => named(m, n),
            TypeKind::Generic(m, n, args) | TypeKind::Dyn(m, n, args) => {
                named(m, n);
                args.iter().for_each(|a| self.ty(a));
            }
            TypeKind::Value(e) => self.expr(e),
            TypeKind::Array(t, n) => {
                self.ty(t);
                if let ArrayLen::Expr(e) = n {
                    self.expr(e);
                }
            }
            TypeKind::Slice(t) | TypeKind::Const(t) | TypeKind::Opt(t) | TypeKind::Ref(t, ..) => {
                self.ty(t)
            }
            TypeKind::Res(a, b) => {
                self.ty(a);
                self.ty(b);
            }
            TypeKind::Fn(f) => {
                self.ty(&f.ret);
                f.params.iter().for_each(|(_, t)| self.ty(t));
            }
            TypeKind::Void => {}
        }
    }
}
