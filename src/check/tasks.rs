//! What the library of tasks asks the runtime (Chapters 25 and 26): the
//! functions of `std.mem` that `std.task`, `std.sync` and `std.time` call,
//! and that no program can.

use super::*;

/// The state of a channel, as its ends refer to it.
fn words() -> Ty {
    Ty::Slice(Box::new(Ty::Int(IntTy::U64)), View::Const)
}

/// The function a task runs: the one of a closure, or `run`. `None` when the
/// type is still a parameter.
pub fn work_of(sigs: &Sigs, ty: &Ty) -> Option<usize> {
    match ty {
        Ty::Struct(s) if sigs.structs[s.0].closure.is_some() => {
            sigs.structs[s.0].closure.as_ref().map(|c| c.f)
        }
        Ty::Struct(_) | Ty::Enum(_) => sigs.method_of(ty, "run"),
        _ => None,
    }
}

/// The function that a handler of interrupts runs.
pub fn handler_of(sigs: &Sigs, ty: &Ty) -> Option<usize> {
    matches!(ty, Ty::Struct(_) | Ty::Enum(_))
        .then(|| sigs.method_of(ty, "handle"))
        .flatten()
}

impl Checker<'_> {
    /// A call of one of these functions.
    pub(super) fn task_call(&mut self, f: TaskFn, name: &str, args: &[Expr], span: Span) -> TExpr {
        let group = || param("group", Ty::Int(IntTy::Usize), ParamMode::Value);
        let bytes = |n| {
            param(
                n,
                Ty::Slice(Box::new(Ty::Int(IntTy::U8)), View::Const),
                ParamMode::Value,
            )
        };
        let time = |n| param(n, Ty::Int(IntTy::U64), ParamMode::Value);
        let (params, ret) = match f {
            TaskFn::Select | TaskFn::Sent => unreachable!("written by `select`"),
            TaskFn::Start => return self.task_start(args, span),
            TaskFn::Interrupt => return self.task_interrupt(args, span),
            TaskFn::Enter => (vec![], Ty::Int(IntTy::U32)),
            TaskFn::Exit => (
                vec![param("were", Ty::Int(IntTy::U32), ParamMode::Value)],
                Ty::Void,
            ),
            TaskFn::Watch => (
                vec![param("step", Ty::Int(IntTy::U8), ParamMode::Value)],
                Ty::Void,
            ),
            TaskFn::Feed | TaskFn::Fence | TaskFn::TrapEnd => (vec![], Ty::Void),
            TaskFn::DmaReaches => (vec![bytes("bytes")], Ty::Bool),
            TaskFn::DmaLink => (vec![bytes("from"), bytes("to")], Ty::Int(IntTy::U32)),
            TaskFn::DmaCount => (vec![], Ty::Int(IntTy::Usize)),
            TaskFn::Open | TaskFn::Send | TaskFn::Receive => {
                return self.chan_call(f, args, span);
            }
            TaskFn::Failed => {
                let ExprKind::Borrow(held) = &args[1].kind else {
                    unreachable!("only the library calls `mem.task_failed`")
                };
                let held = self.expr(held, None).ty;
                (vec![group(), param("held", held, ParamMode::Ref)], Ty::Void)
            }
            TaskFn::Atomic(op) => return self.atomic_call(op, args, span),
            TaskFn::Leave => (
                vec![
                    param("state", words(), ParamMode::Value),
                    param("sends", Ty::Bool, ParamMode::Value),
                ],
                Ty::Void,
            ),
            TaskFn::Take | TaskFn::Free => {
                (vec![param("state", words(), ParamMode::Value)], Ty::Void)
            }
            TaskFn::TakeBoth => {
                let state = |n| param(n, words(), ParamMode::Value);
                (vec![state("a"), state("b")], Ty::Void)
            }
            TaskFn::Group | TaskFn::Supervised => (vec![], Ty::Int(IntTy::Usize)),
            TaskFn::GroupIn => {
                let alloc = match self.mem_module().map(|m| self.sigs.lookup(m, "Allocator")) {
                    Some(Some(ItemRef::Iface(i))) => Ty::Dyn(i, false),
                    _ => unreachable!("std.mem declares `Allocator`"),
                };
                let alloc = param("alloc", alloc, ParamMode::Value);
                (vec![alloc], Ty::Int(IntTy::Usize))
            }
            TaskFn::Stop | TaskFn::Join => (vec![group()], Ty::Void),
            TaskFn::Stopping => (vec![], Ty::Bool),
            TaskFn::Yield => (vec![], Ty::Void),
            TaskFn::Sleep => (vec![time("from"), time("ns")], Ty::Void),
            TaskFn::Now => (vec![], Ty::Int(IntTy::U64)),
            TaskFn::Tick => (vec![time("last"), time("ns")], Ty::Int(IntTy::U64)),
        };
        let name = format!("mem.{name}");
        self.builtin(Builtin::Task(f), &name, &params, ret, args, span)
    }

    /// A call with the state of a channel, its data or the `T?` that has the
    /// value, and a `bool`.
    fn chan_call(&mut self, f: TaskFn, args: &[Expr], span: Span) -> TExpr {
        let (value, mode, ret) = match &args[1].kind {
            ExprKind::Borrow(held) => (held.as_ref(), ParamMode::Ref, Ty::Bool),
            _ => (&args[1], ParamMode::ConstRef, Ty::Void),
        };
        let ty = self.expr(value, None).ty;
        let params = [
            param("state", words(), ParamMode::Value),
            param("value", ty, mode),
            param("flag", Ty::Bool, ParamMode::Value),
        ];
        self.builtin(Builtin::Task(f), "mem.channel", &params, ret, args, span)
    }

    /// One operation on the value of an `Atomic`, of any type `T`.
    fn atomic_call(&mut self, op: AtomicOp, args: &[Expr], span: Span) -> TExpr {
        let ExprKind::Borrow(place) = &args[0].kind else {
            unreachable!("only the library calls `mem.atomic_*`")
        };
        let ty = self.expr(place, None).ty;
        let mut params = vec![param("place", ty.clone(), ParamMode::Ref)];
        params.extend(
            ["value", "other"]
                .iter()
                .take(args.len() - 1)
                .map(|n| param(n, ty.clone(), ParamMode::Value)),
        );
        let ret = match op {
            AtomicOp::Set | AtomicOp::Write => Ty::Void,
            AtomicOp::Compare => Ty::Bool,
            _ => ty,
        };
        let all = Builtin::Task(TaskFn::Atomic(op));
        self.builtin(all, "mem.atomic", &params, ret, args, span)
    }

    /// `mem.task_interrupt(group, handler, number)`: the group owns the
    /// handler.
    fn task_interrupt(&mut self, args: &[Expr], span: Span) -> TExpr {
        let [group, handler, number] = args else {
            unreachable!("only the library calls `mem.task_interrupt`")
        };
        let group = self.expr(group, Some(&Ty::Int(IntTy::Usize)));
        let handler = self.expr(handler, None);
        let handler = self.consume(handler);
        let number = self.expr(number, Some(&Ty::Int(IntTy::U8)));
        if [&group, &handler, &number].iter().any(|t| t.ty.is_error()) {
            return error_expr(span);
        }
        texpr(
            TExprKind::Builtin(
                Builtin::Task(TaskFn::Interrupt),
                vec![group, handler, number],
            ),
            Ty::Void,
            span,
        )
    }

    /// `mem.task_start(group, work, priority)`: `work` is a closure with no
    /// parameters, or a value of a type with `Job`, and the task owns it.
    fn task_start(&mut self, args: &[Expr], span: Span) -> TExpr {
        let (group, work, priority, size) = match args {
            [group, work, priority] => (group, work, priority, None),
            [group, work, priority, size] => (group, work, priority, Some(size)),
            _ => unreachable!("only the library calls `mem.task_start`"),
        };
        let group = self.expr(group, Some(&Ty::Int(IntTy::Usize)));
        let work = self.expr(work, None);
        let work = self.consume(work);
        let priority = self.expr(priority, Some(&Ty::Int(IntTy::I32)));
        if [&group, &work, &priority].iter().any(|t| t.ty.is_error()) {
            return error_expr(span);
        }
        if !self.fn_uses.contains(&work.ty) {
            self.fn_uses.push(work.ty.clone());
        }
        let size = size.map(|s| self.expr(s, Some(&Ty::Int(IntTy::Usize))));
        let all = [group, work, priority].into_iter().chain(size).collect();
        texpr(
            TExprKind::Builtin(Builtin::Task(TaskFn::Start), all),
            Ty::Void,
            span,
        )
    }
}
