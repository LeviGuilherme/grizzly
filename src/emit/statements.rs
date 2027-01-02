//! The statements of a body.

use super::*;

/// Whether a list of statements has a `break` that leaves a loop around it,
/// which a C `switch` would take for its own.
pub(super) fn loop_break(stmts: &[TStmt]) -> bool {
    stmts.iter().any(|s| match s {
        TStmt::Break(_) => true,
        TStmt::Block(b, _) => loop_break(b),
        TStmt::If(_, t, e, _) => loop_break(t) || loop_break(e),
        TStmt::Switch { cases, .. } => cases.iter().any(|c| loop_break(&c.body)),
        _ => false,
    })
}

/// Whether the C of an expression reads variables only, so that it can be
/// given to `GRZ_ASSUME`.
pub(super) fn reads_only(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Local(_) | TExprKind::Int(_) => true,
        TExprKind::Field(b, _) | TExprKind::Widen(b) => reads_only(b),
        _ => false,
    }
}

/// Whether an expression gives nothing that has to end: `{}`, `none` or a
/// value that is only lent.
pub(super) fn owns_nothing(e: &TExpr) -> bool {
    matches!(
        e.kind,
        TExprKind::Zero | TExprKind::NoneValue | TExprKind::Borrow(_) | TExprKind::ToDyn(_)
    )
}

/// Whether computing an expression may leave the statement it is in, by the
/// error of a `try` or by the block of an `else`.
pub(super) fn may_leave(e: &TExpr) -> bool {
    let mut found = false;
    each_part(e, &mut |x| {
        found |= matches!(
            x.kind,
            TExprKind::Unwrap(..) | TExprKind::TryElseBlock(..) | TExprKind::OrElseBlock(..)
        );
    });
    found
}

/// Whether an expression changes no memory when it is computed: no call,
/// no input or output, no early exit, no move, which leaves zeros behind.
pub(super) fn calm(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Int(_)
        | TExprKind::Float(_)
        | TExprKind::Bool(_)
        | TExprKind::Local(_)
        | TExprKind::Str(_)
        | TExprKind::Global(_)
        | TExprKind::Zero
        | TExprKind::NoneValue
        | TExprKind::OkVoid => true,
        TExprKind::Field(x, _)
        | TExprKind::Len(x)
        | TExprKind::Borrow(x)
        | TExprKind::ToDyn(x)
        | TExprKind::Unary(_, x, _)
        | TExprKind::Widen(x)
        | TExprKind::Convert(_, x)
        | TExprKind::EnumNumber(x)
        | TExprKind::WrapSome(x)
        | TExprKind::WrapOk(x)
        | TExprKind::WrapErr(x) => calm(x),
        TExprKind::Index { base, idx, .. } => calm(base) && calm(idx),
        TExprKind::SliceOf { base, range, .. } => {
            calm(base) && range.as_ref().is_none_or(|(l, h)| calm(l) && calm(h))
        }
        TExprKind::Binary(_, a, b, _) | TExprKind::Within(a, b, _) => calm(a) && calm(b),
        TExprKind::InitStruct(_, fs) => fs.iter().all(|(_, x)| calm(x)),
        TExprKind::InitArray(xs) | TExprKind::EnumValue(_, _, xs) => xs.iter().all(calm),
        _ => false,
    }
}

impl FnEmitter<'_> {
    /// Tests what the function says holds when it returns (`@after`), at a
    /// return without an error: once here, for every caller that counts on
    /// it (trap `bounds`).
    pub(super) fn after(&mut self) {
        let Some(cond) = self.f.after.clone() else {
            return;
        };
        let test = self.expr(&cond);
        let loc = self.loc(cond.span);
        self.line(&format!(
            "if (__builtin_expect(!({test}), 0)) grz_trap(\"bounds\", {loc});"
        ));
    }

    pub(super) fn stmts(&mut self, list: &[TStmt]) {
        let mut i = 0;
        while i < list.len() {
            if let Some(c) = self.choice(&list[i], list.get(i + 1)) {
                self.emit_choice(&c, &list[i..i + c.stmts]);
                i += c.stmts;
            } else {
                self.stmt(&list[i]);
                i += 1;
            }
        }
    }

    /// An `if` that can be written as a choice without a jump: two sides
    /// that each assign the same local, or each return, a pure value of an
    /// integer or `bool` type (R1).
    pub(super) fn choice<'t>(&self, s: &'t TStmt, next: Option<&'t TStmt>) -> Option<Choice<'t>> {
        let TStmt::If(cond, then, els, span) = s else {
            return None;
        };
        if !pure(cond) || !self.tries.is_empty() || !self.report.is_empty() {
            return None;
        }
        let (then_v, els_v, to, stmts) = match then.as_slice() {
            [TStmt::Assign(place, None, _, _)] => {
                if !matches!(place.kind, TExprKind::Local(_)) {
                    return None;
                }
                (
                    side_value(then, Some(place))?,
                    side_value(els, Some(place))?,
                    ChoiceTo::Assign(place),
                    1,
                )
            }
            [TStmt::Return(Some(_), _)] => {
                // Nothing may need cleaning up on the way out.
                if self.scopes.iter().any(|(_, exits)| !exits.is_empty()) {
                    return None;
                }
                let a = side_value(then, None)?;
                if els.is_empty() {
                    match next {
                        Some(TStmt::Return(Some(b), _)) => (a, b, ChoiceTo::Return, 2),
                        _ => return None,
                    }
                } else {
                    (a, side_value(els, None)?, ChoiceTo::Return, 1)
                }
            }
            _ => return None,
        };
        let simple = |e: &TExpr| matches!(e.ty, Ty::Int(_) | Ty::Bool | Ty::Rune) && pure(e);
        if !simple(then_v) || !simple(els_v) {
            return None;
        }
        Some(Choice {
            cond,
            then: then_v,
            els: els_v,
            to,
            stmts,
            span: *span,
        })
    }

    /// Writes a choice twice: without a jump for Clang when optimizing, and
    /// as the plain `if` otherwise (R2, R4). The flags of the side taken are
    /// tested before the value is used, and the first set one traps at the
    /// line of its operation (FR-003).
    pub(super) fn emit_choice(&mut self, c: &Choice, original: &[TStmt]) {
        self.directive(c.span);
        self.line("#if defined(__clang__) && defined(__OPTIMIZE__)");
        self.line("{");
        self.indent += 1;
        let cv = self.expr(c.cond);
        let cv = self.temp(&Ty::Bool, &cv);
        self.spec = Some(Vec::new());
        let a = self.expr(c.then);
        let fa = self.spec.replace(Vec::new()).unwrap_or_default();
        let b = self.expr(c.els);
        let fb = self.spec.take().unwrap_or_default();
        let any = |f: &[(String, String)]| {
            if f.is_empty() {
                "0".to_string()
            } else {
                f.iter()
                    .map(|(n, _)| n.as_str())
                    .collect::<Vec<_>>()
                    .join(" | ")
            }
        };
        if !fa.is_empty() || !fb.is_empty() {
            // The flags of both sides first, in one test that is almost
            // never true, and only then which side was taken: Clang 23 turns
            // a test of the side first into a longer sequence in the loop.
            let all: Vec<(String, String)> = fa.iter().chain(fb.iter()).cloned().collect();
            self.line(&format!("if (__builtin_expect({}, 0)) {{", any(&all)));
            self.indent += 1;
            let trap = |e: &mut Self, flags: &[(String, String)]| {
                for (flag, loc) in flags {
                    e.line(&format!("if ({flag}) grz_trap(\"overflow\", {loc});"));
                }
            };
            match (fa.is_empty(), fb.is_empty()) {
                (false, true) => {
                    self.line(&format!("if ({cv}) {{"));
                    self.indent += 1;
                    trap(self, &fa);
                    self.indent -= 1;
                    self.line("}");
                }
                (true, false) => {
                    self.line(&format!("if (!{cv}) {{"));
                    self.indent += 1;
                    trap(self, &fb);
                    self.indent -= 1;
                    self.line("}");
                }
                _ => {
                    self.line(&format!("if ({cv}) {{"));
                    self.indent += 1;
                    trap(self, &fa);
                    self.indent -= 1;
                    self.line("} else {");
                    self.indent += 1;
                    trap(self, &fb);
                    self.indent -= 1;
                    self.line("}");
                }
            }
            self.indent -= 1;
            self.line("}");
        }
        let value = format!("{cv} ? {a} : {b}");
        match c.to {
            ChoiceTo::Assign(place) => {
                let p = self.place(place);
                self.line(&format!("{p} = {value};"));
            }
            ChoiceTo::Return => self.line(&format!("return {value};")),
        }
        self.indent -= 1;
        self.line("}");
        self.line("#else");
        for s in original {
            self.stmt(s);
        }
        self.directive(c.span);
        self.line("#endif");
    }

    /// The statements of a block, with the cleanup of its resources at the
    /// end (FR-022).
    pub(super) fn body(&mut self, list: &[TStmt], is_loop: bool) {
        self.scopes.push((is_loop, Vec::new()));
        self.stmts(list);
        let last = self.scopes.len() - 1;
        let ends = matches!(
            list.last(),
            Some(TStmt::Return(..) | TStmt::Break(_) | TStmt::Continue(_))
        );
        if !ends {
            self.leave(last, None);
        }
        self.scopes.pop();
    }

    /// The turns of a `for`: `item` writes the start of the body, given the
    /// position of the turn.
    ///
    /// A loop with sums runs in blocks of turns. A block in which no sum can
    /// overflow has no check on them, so the C compiler sees plain additions;
    /// the others, and the development build, check each one. A block has no
    /// more turns than the count of a `limit` lets it have, so that the count
    /// is tested between blocks and not at each turn.
    pub(super) fn turns(&mut self, walk: &Walk, body: &[TStmt], item: impl Fn(&mut Self, &str)) {
        let Walk {
            ty,
            first,
            end,
            few,
            ..
        } = *walk;
        let k = self.fresh("k");
        let step = match walk.next {
            Some(next) => format!("{k} = {next}"),
            None => format!("{k}++"),
        };
        let sums = crate::bounds::sums(self.sigs, body);
        let left = match few || sums.is_empty() {
            true => None,
            false => crate::bounds::left(self.sigs, body),
        };
        let every = match left {
            Some(_) => &body[1..],
            None => body,
        };
        // A loop that only adds to a local integer: the C compiler unrolls it
        // and leaves most of the additions on one chain, each waiting for the
        // one before. The hint has it keep four partial sums, which gives the
        // same value (IMP-134). It is for Clang, and only for this shape:
        // on a loop that does more it was measured to cost time. Of the two
        // loops of a block of turns, it goes on the one with plain additions.
        let only_adds = match body {
            [TStmt::Assign(p, op, v, _)] => match (&p.kind, &p.ty) {
                (TExprKind::Local(id), Ty::Int(_)) => {
                    let mut reads = op.is_some();
                    crate::tast::each_part(v, &mut |e| {
                        reads |= matches!(&e.kind, TExprKind::Local(n) if n == id);
                    });
                    reads
                }
                _ => false,
            },
            _ => false,
        };
        let turn = |me: &mut Self, head: String, plain: bool| {
            if only_adds && plain {
                me.line("#if defined(__clang__)");
                me.line("#pragma clang loop interleave_count(4)");
                me.line("#endif");
            }
            me.line(&head);
            me.indent += 1;
            item(me, &k);
            me.body(every, true);
            me.indent -= 1;
            me.line("}");
        };
        if few || sums.is_empty() {
            let head = format!("for ({ty} {k} = {first}; {k} < {end}; {step}) {{");
            return turn(self, head, true);
        }
        // The turns from `k` to `to`, which can be further apart than a type
        // with a sign holds.
        let until = |to: &str| format!("(uint64_t){to} - (uint64_t){k}");
        let stop = self.fresh("stop");
        let turns = crate::bounds::TURNS;
        self.line(&format!("for ({ty} {k} = {first}; {k} < {end}; ) {{"));
        self.indent += 1;
        self.line(&format!(
            "{ty} {stop} = {} > {turns}u ? ({ty})({k} + {turns}u) : {end};",
            until(end)
        ));
        if let Some(left) = left {
            let left = self.expr(left);
            self.line(&format!("if ({left} == 0) break;"));
            self.line(&format!(
                "if ({} > {left}) {stop} = {k} + ({ty}){left};",
                until(&stop)
            ));
        }
        let room: Vec<String> = sums
            .iter()
            .map(|s| {
                let Ty::Int(it) = self.local(s.var).ty else {
                    unreachable!("a sum is an integer")
                };
                let name = self.local_name(s.var);
                format!("grz_room_{}({name}, {})", it.name(), s.most * turns)
            })
            .collect();
        let few = crate::bounds::FEW;
        self.out += "#if defined(GRZ_SINGLE_UNIT)\n";
        self.line(&format!(
            "if ({} > {few}u && {}) {{",
            until(&stop),
            room.join(" && ")
        ));
        self.indent += 1;
        let outer = self.roomy.clone();
        self.roomy.extend(sums.iter().map(|s| s.var));
        turn(self, format!("for (; {k} < {stop}; {step}) {{"), true);
        self.roomy = outer;
        self.indent -= 1;
        self.line("} else");
        self.out += "#endif\n";
        self.line("{");
        self.indent += 1;
        turn(self, format!("for (; {k} < {stop}; {step}) {{"), false);
        self.indent -= 1;
        self.line("}");
        // The body left the loop.
        self.line(&format!("if ({k} < {stop}) break;"));
        self.indent -= 1;
        self.line("}");
    }

    /// Cleans up the resources of the open blocks from `first` on, newest
    /// first. `value` is in the list since the way out began, if it is there.
    pub(super) fn leave(&mut self, first: usize, value: Option<String>) {
        let mut listed = value;
        for i in (first..self.scopes.len()).rev() {
            listed = self.drop_scope(i).or(listed);
        }
        self.gone(listed);
    }

    /// Cleans up the resources of one open block, newest first. A resource
    /// that was moved out is zero, and cleaning it up does nothing. Gives the
    /// first of them in the list of what the task owns: they stay there until
    /// all are gone, for a trap in the middle.
    fn drop_scope(&mut self, i: usize) -> Option<String> {
        let list = self.scopes[i].1.clone();
        let mut listed = None;
        for exit in list.iter().rev() {
            match exit {
                Exit::Drop(name, ty, node) | Exit::Part(name, ty, node) => {
                    listed = node.clone().or(listed);
                    let t = c_type(self.sigs, ty);
                    self.line(&format!("grz_drop_{t}(&{name});"));
                }
                Exit::Defer(stmt, node) => {
                    if let Some(node) = node {
                        // It runs once.
                        self.line(&format!("{node}.end = grz_end_nothing;"));
                        listed = Some(node.clone());
                    }
                    let at = self.at.clone();
                    self.stmt(stmt);
                    // Back to the line of the way out being taken.
                    self.out += &at;
                    self.out.push('\n');
                    self.at = at;
                    self.fresh_at = true;
                }
            }
        }
        listed
    }

    /// Cleans up the blocks a `break` or `continue` leaves.
    pub(super) fn drop_loop(&mut self) {
        let around = self.scopes.iter().rposition(|s| s.0);
        self.leave(around.unwrap_or(0), None);
    }

    /// Whether `at` is known to be a place where `base`, a `str`, can be cut:
    /// its start, its end, or a position of a constant the checker looked at.
    pub(super) fn whole_letter(&self, base: &TExpr, at: &TExpr) -> bool {
        match (&at.kind, &base.kind) {
            _ if at.cval == Some(0) => true,
            (TExprKind::Len(b), TExprKind::Local(id)) => {
                matches!(b.kind, TExprKind::Local(l) if l == *id)
            }
            (_, TExprKind::Str(_) | TExprKind::Global(_)) => at.cval.is_some(),
            _ => false,
        }
    }

    /// A `try` with an `else` that begins here.
    pub(super) fn handled(&self) -> Handled {
        Handled {
            exits: self.scopes[self.scopes.len() - 1].1.len(),
        }
    }

    pub(super) fn stmt(&mut self, s: &TStmt) {
        match s {
            TStmt::Let(id, value, span) => {
                self.directive(*span);
                let v = self.expr(value);
                let l = self.local(*id).clone();
                let t = self.local_type(&l);
                if self.is_in_flash(value, &value.ty) {
                    self.copy_flash(&t, &l.c_name, &v);
                } else {
                    self.line(&format!("{t} {} = {v};", l.c_name));
                }
                self.line(&format!("(void){};", l.c_name));
                if !l.by_ref && self.sigs.is_resource(&l.ty) {
                    self.own(l.c_name.clone(), &l.ty);
                }
            }
            TStmt::Assign(place, op, value, span) => {
                self.directive(*span);
                let v = self.expr(value);
                let v = self.hold(v, value, [place]);
                let ends = op.is_none() && self.over_end(value, &place.ty);
                let part = ends
                    || self.sigs.is_resource(&value.ty)
                        && self.stops(place)
                        && !owns_nothing(value);
                let v = match part && self.sites.live && !v.starts_with("grz_t") {
                    true => self.temp(&value.ty, &v),
                    false => v,
                };
                if part {
                    self.part(&value.ty, &v);
                }
                let p = self.place(place);
                if !ends {
                    self.parts_given(usize::from(part));
                }
                // A place given to itself keeps what it holds: the C does
                // nothing, which Clang would otherwise report (BUG-021), and
                // a resource is not dropped before it is given back.
                if op.is_none() && p == v {
                    self.line(&format!("(void){p};"));
                    return;
                }
                if op.is_none() && self.sigs.is_resource(&place.ty) {
                    // The old value ends here.
                    let t = c_type(self.sigs, &place.ty);
                    self.line(&format!("grz_drop_{t}(&{p});"));
                }
                if ends {
                    self.parts_given(1);
                }
                match op {
                    None => self.line(&format!("{p} = {v};")),
                    Some((op, mode)) => {
                        let roomy = matches!(&place.kind,
                            TExprKind::Local(id) if self.roomy.contains(id));
                        let mode = if roomy { &ArithMode::Wrap } else { mode };
                        let r = self.arith(*op, *mode, &place.ty, &p, &value.ty, &v, *span);
                        self.line(&format!("{p} = {r};"));
                    }
                }
            }
            TStmt::Expr(e, span) => {
                self.directive(*span);
                let v = self.expr(e);
                if !v.is_empty() && !matches!(e.kind, TExprKind::Call(..) | TExprKind::CallSwap(..))
                {
                    self.line(&format!("(void){v};"));
                }
            }
            TStmt::Discard(e, span) => {
                self.directive(*span);
                let v = self.expr(e);
                if !v.is_empty() {
                    if self.sigs.is_resource(&e.ty) {
                        let t = c_type(self.sigs, &e.ty);
                        let tmp = self.temp(&e.ty, &v);
                        let listed = match self.end_may_trap(&e.ty) {
                            true => self.alive(&tmp, &e.ty),
                            false => None,
                        };
                        self.line(&format!("grz_drop_{t}(&{tmp});"));
                        self.gone(listed);
                    } else {
                        self.line(&format!("(void){v};"));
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
                self.directive(*span);
                self.line("{");
                self.indent += 1;
                let l = self.local(*var).clone();
                let t = c_type(self.sigs, &l.ty);
                if let Ty::Struct(_) = &iter.ty {
                    // The letters of a text: a turn starts at the byte where
                    // the letter before it ended.
                    let v = self.expr(iter);
                    let v = self.temp(&iter.ty, &v);
                    let next = self.fresh("next");
                    self.line(&format!("size_t {next} = {v}.at;"));
                    let walk = Walk {
                        ty: "size_t",
                        first: &format!("{v}.at"),
                        end: &format!("{v}.text.len"),
                        next: Some(&next),
                        few: false,
                    };
                    self.turns(&walk, body, |me, k| {
                        me.line(&format!("{next} = {k};"));
                        me.line(&format!(
                            "const {t} {} = grz_next_rune({v}.text.ptr, &{next});",
                            l.c_name
                        ));
                        me.line(&format!("(void){};", l.c_name));
                    });
                    self.indent -= 1;
                    self.line("}");
                    return;
                }
                let (ptr, len) = match &iter.ty {
                    Ty::Array(_, n) => {
                        let b = self.lvalue(iter);
                        (format!("{b}.data"), format!("(size_t){n}"))
                    }
                    _ => {
                        let v = self.expr(iter);
                        let b = self.temp(&iter.ty, &v);
                        (format!("{b}.ptr"), format!("{b}.len"))
                    }
                };
                let flash = self.is_in_flash(iter, &l.ty);
                let holes = holes.map(|h| self.local_name(h));
                let few =
                    matches!(&iter.ty, Ty::Array(_, n) if i128::from(*n) <= crate::bounds::FEW);
                self.turns(&Walk::from_zero("size_t", &len, few), body, |me, k| {
                    if let Some(h) = &holes {
                        let gone = format!("{h}.ptr[{k} / 32] >> ({k} % 32) & 1");
                        me.line(&format!("if ({gone}) continue;"));
                    }
                    if flash {
                        me.copy_flash(&t, &l.c_name, &format!("{ptr}[{k}]"));
                    } else {
                        me.line(&format!("const {t} {} = {ptr}[{k}];", l.c_name));
                    }
                    me.line(&format!("(void){};", l.c_name));
                });
                self.indent -= 1;
                self.line("}");
            }
            TStmt::If(c, then, els, span) => {
                self.directive(*span);
                self.declare_binds(c);
                let cv = self.expr(c);
                if makes_room(c, then, els) {
                    self.line(&format!("if (__builtin_expect({cv}, 0)) {{"));
                } else {
                    self.line(&format!("if ({cv}) {{"));
                }
                self.indent += 1;
                self.body(then, false);
                self.indent -= 1;
                if els.is_empty() {
                    self.line("}");
                } else {
                    self.line("} else {");
                    self.indent += 1;
                    self.body(els, false);
                    self.indent -= 1;
                    self.line("}");
                }
            }
            TStmt::While(c, body, span) => {
                self.directive(*span);
                self.line("while (1) {");
                self.indent += 1;
                if !matches!(c.kind, TExprKind::Bool(true)) {
                    self.directive(*span);
                    self.declare_binds(c);
                    let cv = self.expr(c);
                    self.line(&format!("if (!({cv})) break;"));
                }
                self.body(body, true);
                self.indent -= 1;
                self.line("}");
            }
            TStmt::For {
                var,
                ty,
                rev,
                start,
                end,
                step,
                body,
                span,
            } => {
                self.directive(*span);
                let t = int_c(*ty);
                let u = uint_c(*ty);
                let n = ty.name();
                self.line("{");
                self.indent += 1;
                let sv = self.expr(start);
                let ev = self.expr(end);
                // A loop known to be short stays whole.
                let few = matches!((start.cval, end.cval), (Some(a), Some(b))
                    if b - a <= crate::bounds::FEW * i128::from(*step));
                let s = self.fresh("s");
                let e = self.fresh("e");
                self.line(&format!("{t} {s} = {sv};"));
                self.line(&format!("{t} {e} = {ev};"));
                let name = self.local(*var).c_name.clone();
                if *step == 1 && !*rev {
                    // The variable itself counts the turns, in its own type:
                    // it stops at the end, so it never overflows, and the C
                    // compiler has no count of 64 bits to narrow at each turn.
                    let walk = Walk {
                        ty: t,
                        first: &s,
                        end: &e,
                        next: None,
                        few,
                    };
                    self.turns(&walk, body, |me, k| {
                        me.line(&format!("const {t} {name} = {k};"));
                        me.line(&format!("(void){name};"));
                    });
                } else {
                    let c = self.fresh("c");
                    self.line(&format!("uint64_t {c} = 0;"));
                    self.line(&format!(
                        "if (grz_lt_{n}({s}, {e})) {c} = ((uint64_t)({u})(({u}){e} - ({u}){s}) - 1u) / UINT64_C({step}) + 1u;"
                    ));
                    self.turns(&Walk::from_zero("uint64_t", &c, few), body, |me, k| {
                        let k = if *rev {
                            format!("({c} - 1u - {k})")
                        } else {
                            k.to_string()
                        };
                        me.line(&format!(
                            "const {t} {name} = ({t})({u})(({u}){s} + ({u})({k} * UINT64_C({step})));"
                        ));
                        me.line(&format!("(void){name};"));
                    });
                }
                self.indent -= 1;
                self.line("}");
            }
            TStmt::Hold(ids, _) => {
                for id in ids {
                    let l = self.local(*id);
                    let t = c_type(self.sigs, &l.ty);
                    let (name, ty) = (l.c_name.clone(), l.ty.clone());
                    if !self.sigs.is_resource(&ty) {
                        self.line(&format!("{t} {name};"));
                        continue;
                    }
                    let zero = self.zero_value(&ty);
                    self.line(&format!("{t} {name} = {zero};"));
                    self.own(name, &ty);
                }
            }
            TStmt::Break(span) => {
                self.directive(*span);
                self.drop_loop();
                self.line("break;");
            }
            TStmt::Continue(span) => {
                self.directive(*span);
                self.drop_loop();
                self.line("continue;");
            }
            TStmt::Return(v, span) => {
                self.directive(*span);
                match v {
                    None => {
                        self.after();
                        self.leave(0, None);
                        self.line("return;");
                    }
                    Some(e) => {
                        let r = self.expr(e);
                        let r = self.temp(&e.ty, &r);
                        // It leaves the list with the blocks, or by itself.
                        let mut listed = None;
                        if self.over_blocks(e) {
                            listed = self.alive(&r, &e.ty);
                        }
                        self.leave(0, listed);
                        self.line(&format!("return {r};"));
                    }
                }
            }
            TStmt::Defer(inner, _) => {
                let node = self.deferred(inner);
                let last = self.scopes.len() - 1;
                self.scopes[last].1.push(Exit::Defer(inner.clone(), node));
            }
            TStmt::Block(b, _) => {
                self.line("{");
                self.indent += 1;
                self.body(b, false);
                self.indent -= 1;
                self.line("}");
            }
            TStmt::Switch {
                scrutinee,
                cases,
                moved,
                span,
            } => self.switch(scrutinee, cases, *moved, *span),
        }
    }

    /// Declares, before a condition, the variables its patterns give values
    /// to, so that they live in the block the condition guards.
    pub(super) fn declare_binds(&mut self, c: &TExpr) {
        fn walk(e: &TExpr, out: &mut Vec<LocalId>) {
            match &e.kind {
                TExprKind::Is(_, p) => p.binds(out),
                TExprKind::Binary(_, a, b, _) => {
                    walk(a, out);
                    walk(b, out);
                }
                _ => {}
            }
        }
        let mut ids = Vec::new();
        walk(c, &mut ids);
        for id in ids {
            let l = self.local(id).clone();
            let t = self.local_type(&l);
            let z = if l.by_ref {
                "NULL".to_string()
            } else {
                self.zero_value(&l.ty)
            };
            self.line(&format!("{t} {} = {z};", l.c_name));
            self.line(&format!("(void){};", l.c_name));
        }
    }

    /// `switch`: the value goes into a temporary, and the cases are tried in
    /// order. A C `switch` on the tag when every case names whole variants
    /// and no case leaves an enclosing loop with `break`; a chain of `if`
    /// otherwise.
    pub(super) fn switch(&mut self, scrutinee: &TExpr, cases: &[TCase], moved: bool, span: Span) {
        self.directive(span);
        self.line("{");
        self.indent += 1;
        let v = self.expr(scrutinee);
        let ty = scrutinee.ty.clone();
        let s = self.temp(&ty, &v);
        let owned = moved && self.sigs.is_resource(&ty);
        self.scopes.push((false, Vec::new()));
        if owned {
            self.own(s.clone(), &ty);
        }
        let simple = match &ty {
            Ty::Enum(_) => {
                cases.iter().all(|c| {
                    c.pats.iter().all(|p| match p {
                        TPat::Wild => true,
                        TPat::Variant(_, _, subs) => {
                            subs.iter().all(|q| matches!(q, TPat::Wild | TPat::Bind(_)))
                        }
                        _ => false,
                    })
                }) && !cases.iter().any(|c| loop_break(&c.body))
            }
            _ => false,
        };
        if simple {
            let Ty::Enum(eid) = &ty else { unreachable!() };
            let info = &self.sigs.enums[eid.0];
            let tag = if info.has_data() {
                format!("{s}.tag")
            } else {
                s.clone()
            };
            self.line(&format!("switch ({tag}) {{"));
            let has_default = cases
                .iter()
                .any(|c| c.pats.iter().any(|p| matches!(p, TPat::Wild)));
            for (k, c) in cases.iter().enumerate() {
                let mut labels = Vec::new();
                for p in &c.pats {
                    match p {
                        TPat::Variant(e, i, _) => {
                            let info = &self.sigs.enums[e.0];
                            labels.push(format!(
                                "case {}:",
                                int_lit(info.tag_ty(), info.variants[*i].value)
                            ));
                        }
                        _ => labels.push("default:".into()),
                    }
                }
                // The cases handle every value (E0601), so the last one
                // also takes what C could see as unhandled.
                if !has_default && k + 1 == cases.len() {
                    labels.push("default:".into());
                }
                self.line(&format!("{} {{", labels.join(" ")));
                self.case_body(&ty, c, &s, owned);
                self.line("} break;");
            }
            self.line("}");
        } else {
            for (k, c) in cases.iter().enumerate() {
                let tests: Vec<String> = c
                    .pats
                    .iter()
                    .map(|p| pat_test(self.sigs, &ty, p, &s))
                    .collect();
                let test = if tests.iter().any(|t| t == "1") {
                    "1".to_string()
                } else if tests.len() == 1 {
                    tests[0].clone()
                } else {
                    tests
                        .iter()
                        .map(|t| format!("({t})"))
                        .collect::<Vec<_>>()
                        .join(" || ")
                };
                // The cases handle every value (E0601): the last one needs
                // no test.
                let last = k + 1 == cases.len();
                let head = match (k, last) {
                    (0, true) => "{".to_string(),
                    (0, false) => format!("if ({test}) {{"),
                    (_, true) => "} else {".to_string(),
                    _ => format!("}} else if ({test}) {{"),
                };
                self.line(&head);
                self.case_body(&ty, c, &s, owned);
            }
            if !cases.is_empty() {
                self.line("}");
            }
        }
        self.leave(self.scopes.len() - 1, None);
        self.scopes.pop();
        self.indent -= 1;
        self.line("}");
    }

    /// The body of a `case`: its names take their parts of the value, and a
    /// resource it takes is no longer the `switch`'s to clean up.
    pub(super) fn case_body(&mut self, ty: &Ty, c: &TCase, s: &str, owned: bool) {
        self.indent += 1;
        self.scopes.push((false, Vec::new()));
        let mut binds = Vec::new();
        if let Some(p) = c.pats.first() {
            pat_binds(self.sigs, ty, p, s, &mut binds);
        }
        for (id, from) in binds {
            let l = self.local(id).clone();
            let t = self.local_type(&l);
            self.line(&format!("{t} {} = {from};", l.c_name));
            self.line(&format!("(void){};", l.c_name));
            if !l.by_ref && self.sigs.is_resource(&l.ty) {
                if owned {
                    self.line(&format!("memset(&{from}, 0, sizeof {from});"));
                }
                self.own(l.c_name.clone(), &l.ty);
            }
        }
        self.stmts(&c.body);
        let last = self.scopes.len() - 1;
        let ends = matches!(
            c.body.last(),
            Some(TStmt::Return(..) | TStmt::Break(_) | TStmt::Continue(_))
        );
        if !ends {
            self.leave(last, None);
        }
        self.scopes.pop();
        self.indent -= 1;
    }
}
