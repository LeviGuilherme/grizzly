//! The C of the tasks (Chapters 25 and 26): the calls of the runtime in
//! `src/rt/grz_sched.c`, and the function each task runs.

use super::*;

/// The C file of the runtime, compiled on its own: it needs more of the
/// system than C11 shows, and is no part of the program's single unit.
pub const TASK_RUNTIME: &str = "grz_sched.c";

const HEADER: &str = include_str!("../rt/grz_sched.h");
const SOURCE: &str = include_str!("../rt/grz_sched.c");

/// Whether the program loads `std.task`, `std.sync` or `std.time`.
pub(super) fn uses_tasks(sigs: &Sigs) -> bool {
    let of = |m: &str| matches!(m, "std.task" | "std.sync" | "std.time");
    sigs.modules.iter().any(|m| of(&m.key))
}

pub(super) fn runtime_files() -> [CFile; 2] {
    [("grz_sched.h", HEADER), (TASK_RUNTIME, SOURCE)].map(|(name, text)| CFile {
        name: name.into(),
        text: text.into(),
    })
}

/// The start of the C `main`: it becomes a task, and the one that waits when
/// the program stops with every task waiting.
pub(super) fn main_task(sigs: &Sigs, sources: &SourceMap, at: Span) -> String {
    if !uses_tasks(sigs) {
        return String::new();
    }
    let file = c_string(sources.file(at.file).display.as_bytes());
    let line = sources.line_col(at.file, at.lo).0;
    format!("    static grz_own_t own;\n    grz_sched_main(&own, sizeof own, {file}, {line});\n")
}

/// The function a task runs for a value of type `ty`, which it owns.
fn run_name(sigs: &Sigs, ty: &Ty) -> String {
    format!("grz_run_{}", mangle(sigs, ty))
}

fn is_closure(sigs: &Sigs, ty: &Ty) -> Option<usize> {
    match ty {
        Ty::Struct(s) if sigs.structs[s.0].closure.is_some() => Some(s.0),
        _ => None,
    }
}

/// The values that tasks of the program own: the closures given to `spawn`
/// and the jobs given to `start`.
fn works(fns: &[TFn]) -> Vec<Ty> {
    let mut out: Vec<Ty> = Vec::new();
    for f in fns {
        each_expr(&f.body, &mut |e| {
            if let TExprKind::Builtin(Builtin::Task(TaskFn::Start), args) = &e.kind {
                if !out.contains(&args[1].ty) {
                    out.push(args[1].ty.clone());
                }
            }
        });
    }
    out
}

pub(super) fn run_fns(sigs: &Sigs, fns: &[TFn]) -> String {
    let mut out = String::new();
    for ty in works(fns) {
        let body = match is_closure(sigs, &ty) {
            Some(id) => {
                let end = match sigs.is_resource(&ty) {
                    true => format!(" {}_end(env);", sigs.structs[id].c_name),
                    false => String::new(),
                };
                format!("{}(env);{end}", fn_thunk(sigs, id))
            }
            None => {
                let run = sigs.method_of(&ty, "run").expect("a job has `run`");
                let run = &sigs.fns[run].c_name;
                format!("{run}(*({} *)env);", c_type(sigs, &ty))
            }
        };
        let name = run_name(sigs, &ty);
        let _ = writeln!(out, "static inline void {name}(void *env) {{ {body} }}");
    }
    out
}

/// Where the value of a `T?` lent to the runtime is, and what says that it
/// has one after a wait that filled it. A `none` that is the null address
/// needs nothing: the runtime writes only the value that arrived.
fn held_value(lent: &TExpr, held: &str, ok: &str) -> (String, Option<String>) {
    let opt = match &lent.kind {
        TExprKind::Borrow(b) => &b.ty,
        _ => &lent.ty,
    };
    match opt {
        Ty::Opt(_) if !is_aggregate(opt) => (held.to_string(), None),
        _ => (
            format!("&({held})->value"),
            Some(format!("({held})->some = {ok};")),
        ),
    }
}

impl FnEmitter<'_> {
    /// The wait of a `select`: the case that happened.
    fn select_wait(&mut self, args: &[TExpr], vals: &[String], loc: &str) -> String {
        let n = args.len() / 3;
        let default = &vals[3 * n];
        let cases = self.fresh("grz_cases");
        let mut items = Vec::new();
        let mut after = Vec::new();
        for (k, (a, v)) in args
            .as_chunks::<3>()
            .0
            .iter()
            .zip(vals.as_chunks::<3>().0)
            .enumerate()
        {
            items.push(match &a[0].ty {
                Ty::Bool => "{ .kind = GRZ_WAIT_STOPPED }".to_string(),
                Ty::Int(_) => format!(
                    "{{ .kind = GRZ_WAIT_TIME, .when = grz_later({}, {}) }}",
                    v[0], v[1]
                ),
                _ => {
                    let sends = matches!(a[2].kind, TExprKind::Bool(true));
                    let (kind, place) = if sends {
                        ("SEND", format!("(void *)({})", v[1]))
                    } else {
                        let (value, some) = held_value(&a[1], &v[1], "grz_ok");
                        after.extend(some.map(|s| format!("if (grz_k == {k}) {s}")));
                        ("RECEIVE", value)
                    };
                    format!(
                        "{{ .kind = GRZ_WAIT_{kind}, .chan = (grz_chan_t *){}.ptr, .value = {place} }}",
                        v[0]
                    )
                }
            });
        }
        let turn = self.fresh("grz_turn");
        self.line(&format!("uint64_t {turn} = {};", 2 * n));
        self.line("{");
        self.indent += 1;
        let list = match n {
            0 => "{ .kind = GRZ_WAIT_STOPPED }".to_string(),
            _ => items.join(", "),
        };
        self.line(&format!("grz_case_t {cases}[] = {{ {list} }};"));
        self.line("bool grz_ok = true;");
        self.line(&format!(
            "int grz_k = {};",
            match n {
                0 => format!("((void){cases}, -1)"),
                _ => format!("grz_select({cases}, {n}, {default}, &grz_ok, {loc})"),
            }
        ));
        after.iter().for_each(|l| self.line(l));
        self.line(&format!(
            "if (grz_k >= 0) {turn} = 2 * (uint64_t)grz_k + !grz_ok;"
        ));
        self.indent -= 1;
        self.line("}");
        turn
    }

    /// One operation on the value of an `Atomic`, all of them in one order
    /// that every task sees.
    fn atomic(
        &mut self,
        op: AtomicOp,
        args: &[TExpr],
        vals: &[String],
        loc: &str,
    ) -> Option<String> {
        let TExprKind::Borrow(place) = &args[0].kind else {
            unreachable!("an atomic lends its value")
        };
        let (at, ty) = (&vals[0], &place.ty);
        match op {
            AtomicOp::Get => {
                Some(self.temp(ty, &format!("__atomic_load_n({at}, __ATOMIC_SEQ_CST)")))
            }
            AtomicOp::Set => {
                self.line(&format!(
                    "__atomic_store_n({at}, {}, __ATOMIC_SEQ_CST);",
                    vals[1]
                ));
                None
            }
            AtomicOp::Swap => Some(self.temp(
                ty,
                &format!("__atomic_exchange_n({at}, {}, __ATOMIC_SEQ_CST)", vals[1]),
            )),
            AtomicOp::Compare => {
                let expected = self.temp(ty, &vals[1]);
                Some(self.temp(
                    &Ty::Bool,
                    &format!(
                        "__atomic_compare_exchange_n({at}, &{expected}, {}, false, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST)",
                        vals[2]
                    ),
                ))
            }
            AtomicOp::Add | AtomicOp::Sub => {
                let name = if op == AtomicOp::Add { "add" } else { "sub" };
                let n = self.temp(ty, &vals[1]);
                let old = self.temp(
                    ty,
                    &format!("__atomic_fetch_{name}({at}, {n}, __ATOMIC_SEQ_CST)"),
                );
                // The value that did not fit is there until the trap ends the
                // program.
                let new = self.fresh("new");
                self.line(&format!("{} {new};", c_type(self.sigs, ty)));
                self.line(&format!(
                    "if (__builtin_{name}_overflow({old}, {n}, &{new})) grz_trap(\"overflow\", {loc});"
                ));
                Some(old)
            }
        }
    }

    /// A call of the runtime. What it gives, when it gives something.
    pub(super) fn task_fn(
        &mut self,
        f: TaskFn,
        args: &[TExpr],
        vals: &[String],
        loc: &str,
    ) -> Option<String> {
        let group = |v: &String| format!("(grz_group_t *)(uintptr_t){v}");
        let chan = |v: &String| format!("(grz_chan_t *){v}.ptr");
        let call = match f {
            TaskFn::Group => return Some(format!("(size_t)(uintptr_t)grz_group_new({loc})")),
            TaskFn::Stopping => return Some("grz_sched_stopping()".into()),
            TaskFn::Now => return Some("(uint64_t)grz_now()".into()),
            TaskFn::Tick => return Some(format!("grz_tick({}, {})", vals[0], vals[1])),
            TaskFn::Start => {
                let ty = &args[1].ty;
                let work = self.temp(ty, &vals[1]);
                let name = match is_closure(self.sigs, ty) {
                    Some(_) => "NULL".to_string(),
                    None => c_string(format!("{}.run", self.sigs.type_name(ty)).as_bytes()),
                };
                format!(
                    "grz_group_start({}, {}, &{work}, sizeof {work}, _Alignof({}), {}, {name}, {loc})",
                    group(&vals[0]),
                    run_name(self.sigs, ty),
                    c_type(self.sigs, ty),
                    vals[2]
                )
            }
            TaskFn::Open => {
                let TExprKind::Borrow(data) = &args[1].kind else {
                    unreachable!("a channel lends its data")
                };
                let Ty::Array(elem, n) = &data.ty else {
                    unreachable!("a channel has an array")
                };
                let data = &vals[1];
                format!(
                    "grz_chan_use({}, (void *)({data})->data, {n}, sizeof({}), {})",
                    chan(&vals[0]),
                    c_type(self.sigs, elem),
                    vals[2]
                )
            }
            TaskFn::Atomic(op) => return self.atomic(op, args, vals, loc),
            TaskFn::Leave => format!("grz_chan_leave({}, {})", chan(&vals[0]), vals[1]),
            TaskFn::Take => format!("grz_guard_take((grz_guard_t *){}.ptr, {loc})", vals[0]),
            TaskFn::TakeBoth => format!(
                "grz_guard_both((grz_guard_t *){}.ptr, (grz_guard_t *){}.ptr, {loc})",
                vals[0], vals[1]
            ),
            TaskFn::Free => format!("grz_guard_free((grz_guard_t *){}.ptr)", vals[0]),
            TaskFn::Send | TaskFn::Receive => {
                let held = &vals[1];
                let sends = f == TaskFn::Send;
                let (value, _) = held_value(&args[1], held, "");
                let ok = self.temp(
                    &Ty::Bool,
                    &format!(
                        "({} ? grz_chan_wait({c}, {value}, {sends}, {loc}) : grz_chan_try({c}, {value}, {sends}))",
                        vals[2],
                        c = chan(&vals[0]),
                    ),
                );
                if sends {
                    self.line(&format!("if ({ok}) memset({held}, 0, sizeof *{held});"));
                } else if let (_, Some(some)) = held_value(&args[1], held, &ok) {
                    self.line(&some);
                }
                return Some(ok);
            }
            TaskFn::Select => return Some(self.select_wait(args, vals, loc)),
            TaskFn::Sent => format!("(void){}", vals[0]),
            TaskFn::Stop => format!("grz_group_stop({})", group(&vals[0])),
            TaskFn::Join => format!("grz_group_join({}, {loc})", group(&vals[0])),
            TaskFn::Yield => "grz_sched_yield()".into(),
            TaskFn::Sleep => format!("grz_sched_sleep({}, {}, {loc})", vals[0], vals[1]),
        };
        self.line(&format!("{call};"));
        None
    }
}
