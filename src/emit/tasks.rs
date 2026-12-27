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

impl FnEmitter<'_> {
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
            TaskFn::Leave => format!("grz_chan_leave({}, {})", chan(&vals[0]), vals[1]),
            TaskFn::Send | TaskFn::Receive => {
                let held = &vals[1];
                let sends = f == TaskFn::Send;
                let ok = self.temp(
                    &Ty::Bool,
                    &format!(
                        "({} ? grz_chan_wait({c}, &({held})->value, {sends}, {loc}) : grz_chan_try({c}, &({held})->value, {sends}))",
                        vals[2],
                        c = chan(&vals[0]),
                    ),
                );
                if sends {
                    self.line(&format!("if ({ok}) memset({held}, 0, sizeof *{held});"));
                } else {
                    self.line(&format!("({held})->some = {ok};"));
                }
                return Some(ok);
            }
            TaskFn::Stop => format!("grz_group_stop({})", group(&vals[0])),
            TaskFn::Join => format!("grz_group_join({}, {loc})", group(&vals[0])),
            TaskFn::Yield => "grz_sched_yield()".into(),
            TaskFn::Sleep => format!("grz_sched_sleep({}, {}, {loc})", vals[0], vals[1]),
        };
        self.line(&format!("{call};"));
        None
    }
}
