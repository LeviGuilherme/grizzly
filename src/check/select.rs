//! `select` (Chapter 26). It is written as what it does: a variable for each
//! value that may arrive, one wait that says which case happened, and an `if`
//! for each case.

use super::*;

/// One case, ready: the three values the wait receives (see
/// `TaskFn::Select`), and what the wait says when the case happened.
struct Ready {
    args: [TExpr; 3],
    does: Does,
}

enum Does {
    /// The variable that has what arrived, by its name.
    Receive(String),
    /// The value that was sent, when it has to be left empty.
    Send(Option<TExpr>),
    /// The failure that arrived, by its name.
    Failed(String),
    /// `ticker.tick()`, which no longer waits, and moves to the next one.
    Tick(Expr),
    Nothing,
}

impl Checker<'_> {
    pub(super) fn select(
        &mut self,
        cases: &[ast::SelectCase],
        default: Option<&ast::Block>,
        span: Span,
    ) -> TStmt {
        self.scopes.push(Vec::new());
        let mut all = Vec::new();
        let mut args = Vec::new();
        let mut ready = Vec::new();
        for (k, c) in cases.iter().enumerate() {
            let r = self.select_case(k, c, &mut all);
            ready.push(r.map(|r| {
                args.extend(r.args);
                r.does
            }));
        }
        if ready.iter().any(Option::is_none) || cases.is_empty() && default.is_none() {
            if cases.is_empty() && default.is_none() {
                self.diags.push(
                    Diagnostic::new("E0201", span, "this `select` waits for nothing")
                        .label("it has no case"),
                );
            }
            // What is inside still has its own errors.
            for (c, d) in cases.iter().zip(&ready) {
                if d.is_some() || !matches!(c.cond.kind, ExprKind::Is(..)) {
                    self.scoped_block(&c.body);
                }
            }
            self.scopes.pop();
            return TStmt::Block(all, span);
        }
        args.push(texpr(TExprKind::Bool(default.is_some()), Ty::Bool, span));
        let u64_ty = Ty::Int(IntTy::U64);
        let wait = TExprKind::Builtin(Builtin::Task(TaskFn::Select), args);
        let turn = self.unnamed("#turn", u64_ty.clone(), span);
        all.push(TStmt::Let(turn, texpr(wait, u64_ty, span), span));
        let mut branches = Vec::new();
        for (k, (c, does)) in cases.iter().zip(ready.into_iter().flatten()).enumerate() {
            let body = self.select_body(k, c, does);
            branches.push((self.turn_below(2 * k + 2, c.span), body, c.span));
        }
        // What is left when no other case happened needs no test.
        let mut rest = match default {
            Some(b) => self.scoped_block(b),
            None => branches.pop().map(|(_, body, _)| body).unwrap_or_default(),
        };
        for (cond, body, at) in branches.into_iter().rev() {
            rest = vec![TStmt::If(cond, body, rest, at)];
        }
        all.extend(rest);
        self.scopes.pop();
        TStmt::Block(all, span)
    }

    /// A variable of the `select` that the program has no name for.
    fn unnamed(&mut self, name: &str, ty: Ty, span: Span) -> LocalId {
        let id = self.declare(name, ty, true, span);
        self.locals[id].c_name = format!("grz_sel{id}");
        id
    }

    /// `#turn < n`: the case is one of the first ones.
    fn turn_below(&mut self, n: usize, at: Span) -> TExpr {
        let node = |kind| {
            Box::new(Expr {
                kind,
                span: at,
                paren: false,
            })
        };
        let test = ExprKind::Binary(
            BinOp::Lt,
            Box::new(Expr {
                kind: ExprKind::Name("#turn".into()),
                span: Span::new(at.file, at.lo as usize, at.lo as usize),
                paren: false,
            }),
            node(ExprKind::Int(n as u128)),
            at,
        );
        self.expr(&node(test), Some(&Ty::Bool))
    }

    fn select_body(&mut self, k: usize, c: &ast::SelectCase, does: Does) -> Vec<TStmt> {
        let at = c.cond.span;
        let node = |kind| Expr {
            kind,
            span: at,
            paren: false,
        };
        // Only a program being written has no `else` here: `case_parts`.
        let empty = ast::Block {
            stmts: Vec::new(),
            span: at,
        };
        let els = c.els.as_ref().unwrap_or(&empty);
        match does {
            Does::Nothing => self.scoped_block(&c.body),
            Does::Tick(tick) => {
                let mut body = Vec::from_iter(self.stmt(&Stmt::Expr(tick)));
                body.extend(self.scoped_block(&c.body));
                body
            }
            Does::Receive(held) | Does::Failed(held) => {
                let ExprKind::Is(_, pattern) = &c.cond.kind else {
                    unreachable!("what arrives has a pattern")
                };
                // No one wrote these names, so they have no place.
                let nowhere = Span::new(at.file, at.lo as usize, at.lo as usize);
                let unwritten = |name: String| Expr {
                    span: nowhere,
                    ..node(ExprKind::Name(name))
                };
                let take = unwritten("take".into());
                let held = unwritten(held);
                let case = |kind: ast::Pattern, body: &ast::Block| ast::Case {
                    patterns: vec![kind],
                    body: body.clone(),
                    span: c.span,
                };
                let none = ast::Pattern {
                    kind: ast::PatKind::None,
                    span: pattern.span,
                };
                let pick = Stmt::Switch {
                    scrutinee: node(ExprKind::Call(Box::new(take), vec![held])),
                    cases: vec![case((**pattern).clone(), &c.body), case(none, els)],
                    span: c.span,
                };
                Vec::from_iter(self.stmt(&pick))
            }
            Does::Send(value) => {
                let mut sent = Vec::new();
                let mut lost = Vec::new();
                if let Some(v) = value {
                    let v = self.consume(v);
                    let gone = TExprKind::Builtin(Builtin::Task(TaskFn::Sent), vec![v.clone()]);
                    sent.push(TStmt::Expr(texpr(gone, Ty::Void, at), at));
                    lost.push(TStmt::Discard(v, at));
                }
                sent.extend(self.scoped_block(&c.body));
                lost.extend(self.scoped_block(els));
                let ok = self.turn_below(2 * k + 1, at);
                vec![TStmt::If(ok, sent, lost, c.span)]
            }
        }
    }

    /// What one case waits for. The expressions of all the cases are
    /// evaluated once, in order, before the wait.
    fn select_case(
        &mut self,
        k: usize,
        c: &ast::SelectCase,
        all: &mut Vec<TStmt>,
    ) -> Option<Ready> {
        let at = c.cond.span;
        let (call, pattern) = match &c.cond.kind {
            ExprKind::Is(e, p) => (e.as_ref(), Some(p)),
            _ => (&c.cond, None),
        };
        let target = match &call.kind {
            ExprKind::Call(f, args) => match &f.kind {
                ExprKind::Field(base, name, at) => Some((base.as_ref(), name.as_str(), args, *at)),
                _ => None,
            },
            _ => None,
        };
        let Some((base, name, args, name_at)) = target else {
            if crate::names::has_cursor() {
                // `case inp`, still being written.
                self.expr(call, None);
            }
            return self.not_a_wait(at);
        };
        let flag = |b: bool| texpr(TExprKind::Bool(b), Ty::Bool, at);
        if let Some((_, Target::Module(m))) = self.module_alias(base) {
            if self.sigs.modules[m].key != "std.task" || name != "stopped" {
                return self.not_a_wait(at);
            }
            // Its own errors, as an argument too many.
            self.expr(call, None);
            self.case_parts(c, pattern.is_some(), name)?;
            return Some(Ready {
                args: [flag(true), flag(true), flag(true)],
                does: Does::Nothing,
            });
        }
        let end = self.expr(base, None);
        if end.ty.is_error() {
            return None;
        }
        let kind = self.library_type(&end.ty);
        let does = match (kind.as_deref(), name) {
            (Some("Receiver"), "receive")
            | (Some("Supervised"), "failed")
            | (Some("Sender"), "send")
            | (Some("Timer"), "done")
            | (Some("Ticker"), "tick") => name,
            _ => return self.not_a_wait(at),
        };
        let given = if does == "send" { 1 } else { 0 };
        if args.len() != given {
            self.expr(call, None);
            return None;
        }
        self.case_parts(c, pattern.is_some(), does)?;
        if let Some(f) = self.sigs.method_of(&end.ty, does) {
            crate::names::record(name_at, crate::names::Def::Fn(f));
        }
        // An end or a timer made here lives until the `select` is over.
        let end = if Self::is_place(&end) {
            end
        } else {
            let (ty, value) = (end.ty.clone(), self.consume(end));
            let id = self.unnamed(&format!("#end{k}"), ty.clone(), at);
            all.push(TStmt::Let(id, value, at));
            texpr(TExprKind::Local(id), ty, at)
        };
        let Ty::Struct(s) = end.ty else {
            unreachable!("the types of the library are structs")
        };
        let field = |i: usize, sigs: &Sigs| {
            let ty = sigs.structs[s.0].fields[i].ty.clone();
            texpr(TExprKind::Field(Box::new(end.clone()), i), ty, at)
        };
        if matches!(does, "done" | "tick") {
            return Some(Ready {
                args: [field(0, self.sigs), field(1, self.sigs), flag(true)],
                does: match does {
                    "tick" => Does::Tick(call.clone()),
                    _ => Does::Nothing,
                },
            });
        }
        let state = field(0, self.sigs);
        let lend = |t: TExpr| {
            let ty = Ty::Ref(Box::new(t.ty.clone()), true);
            texpr(TExprKind::Borrow(Box::new(t)), ty, at)
        };
        // What arrives is the value of the method's `T?`.
        let gives = match does {
            "send" => None,
            _ => self.sigs.method_of(&end.ty, does),
        };
        if let Some(f) = gives {
            let ty = self.sigs.fns[f].ret.clone();
            let name = format!("#held{k}");
            let id = self.unnamed(&name, ty.clone(), at);
            let none = texpr(TExprKind::NoneValue, ty.clone(), at);
            all.push(TStmt::Let(id, none, at));
            let held = lend(texpr(TExprKind::Local(id), ty, at));
            return Some(Ready {
                args: [state, held, flag(false)],
                does: match does {
                    "failed" => Does::Failed(name),
                    _ => Does::Receive(name),
                },
            });
        }
        let inst = self.sigs.structs[s.0].inst?;
        let GenArg::Ty(elem) = self.sigs.instances[inst].args[0].clone() else {
            unreachable!("an end of a channel has the type of its values")
        };
        let value = self.expr(&args[0], Some(&elem));
        let value = self.coerce(value, &elem, args[0].span);
        if value.ty.is_error() {
            return None;
        }
        // The value stays where it is until it is sent.
        let owned = self.sigs.is_resource(&elem);
        let value = if owned && Self::is_place(&value) {
            value
        } else {
            let value = self.consume(value);
            let id = self.unnamed(&format!("#value{k}"), elem.clone(), at);
            all.push(TStmt::Let(id, value, at));
            texpr(TExprKind::Local(id), elem, at)
        };
        Some(Ready {
            args: [state, lend(value.clone()), flag(true)],
            does: Does::Send(owned.then_some(value)),
        })
    }

    /// The name of a type of `std.sync`, `std.time` or `std.task`, without its arguments.
    fn library_type(&self, ty: &Ty) -> Option<String> {
        let Ty::Struct(s) = ty else { return None };
        let info = &self.sigs.structs[s.0];
        let module = self.sigs.modules[info.module].key.as_str();
        matches!(module, "std.sync" | "std.time" | "std.task").then(|| match info.inst {
            Some(i) => {
                let t = self.sigs.instances[i].template;
                crate::modules::plain_name(&self.sigs.templates[t].name).to_string()
            }
            None => info.name.clone(),
        })
    }

    /// `is some x` and `else` go with a channel, and only with one.
    fn case_parts(&mut self, c: &ast::SelectCase, pattern: bool, call: &str) -> Option<()> {
        let at = c.cond.span;
        let channel = matches!(call, "receive" | "send");
        let receives = matches!(call, "receive" | "failed");
        // A program being written may not have its `else` yet.
        if channel && c.els.is_none() && !crate::names::has_cursor() {
            let gives = if call == "receive" {
                "`receive` can also give `none`"
            } else {
                "`send` can also give `false`"
            };
            self.diags.push(
                Diagnostic::new(
                    "E0213",
                    at,
                    "this `select` does not say what to do when the channel is closed",
                )
                .label(gives)
                .help("add `else { ... }` after this case"),
            );
            return None;
        }
        let d = if receives && !pattern {
            Diagnostic::new("E0201", at, "this case does not keep the value it receives")
                .label("a value arrives here")
                .help(format!(
                    "name it, as in `case x.{call}() is some value {{ ... }}`"
                ))
        } else if pattern && !receives {
            Diagnostic::new(
                "E0201",
                at,
                "only a `receive` or a `failed` has a value to compare",
            )
            .label("nothing arrives here")
        } else if let (Some(e), false) = (&c.els, channel) {
            Diagnostic::new("E0201", e.span, "this case has one result, and no `else`")
                .label("only the cases of a channel have an `else`")
        } else {
            return Some(());
        };
        self.diags.push(d);
        None
    }

    fn not_a_wait(&mut self, at: Span) -> Option<Ready> {
        self.diags.push(
            Diagnostic::new("E0201", at, "a `select` cannot wait for this")
                .label("not one of the waits")
                .help("a case is `input.receive() is some x`, `output.send(x)`, `timer.done()`, `ticker.tick()`, `workers.failed() is some x` or `task.stopped()`"),
        );
        None
    }
}
