//! The C of the tasks (Chapters 25 and 26): the calls of the runtime in
//! `src/rt/grz_sched.c`, and the function each task runs.

use super::interrupts::{handler_fns, handler_names};
use super::*;
use crate::depth::Depth;
use crate::sigs::ChipUses;
use std::collections::BTreeMap;

/// The C file of the runtime, compiled on its own: it needs more of the
/// system than C11 shows, and is no part of the program's single unit.
pub const TASK_RUNTIME: &str = "grz_sched.c";

const HEADER: &str = include_str!("../rt/grz_sched.h");
const SOURCE: &str = include_str!("../rt/grz_sched.c");
/// What tells the end of the stack of `main` where there is no scheduler.
pub const STACK_RUNTIME: &str = "grz_stack.c";

/// Whether the program needs `grz_stack.c`: the stack of `main` may end, and
/// no scheduler tells it. The stack a library runs on is of who calls it.
pub(super) fn tells_end(sigs: &Sigs) -> bool {
    sigs.chip.get().deep && !uses_tasks(sigs) && !sigs.library.get()
}

pub(super) fn stack_file() -> CFile {
    CFile {
        name: STACK_RUNTIME.into(),
        text: include_str!("../rt/grz_stack.c").into(),
    }
}

const OUTSIDE: &str = include_str!("../rt/grz_out.h");

/// Whether the program loads `std.task`, `std.sync` or `std.time`. On a chip,
/// whether it uses something of them: the module of the chip loads them too.
pub(super) fn uses_tasks(sigs: &Sigs) -> bool {
    if crate::target::current().is_board() {
        return sigs.chip.get().tasks;
    }
    let of = |m: &str| matches!(m, "std.task" | "std.sync" | "std.time");
    sigs.modules.iter().any(|m| of(&m.key))
}

/// What a program for a chip uses of the tasks: what `main` reaches, also
/// through the tasks and the handlers it gives to its groups.
pub(super) fn chip_uses(sigs: &Sigs, fns: &[TFn], depth: &Depth) -> ChipUses {
    let by_id: std::collections::HashMap<usize, &TFn> = fns.iter().map(|f| (f.id, f)).collect();
    let mut out = ChipUses {
        traps: sigs.on_trap().is_some(),
        ..ChipUses::default()
    };
    let mut seen = HashSet::new();
    let mut next: Vec<usize> = sigs.main_fn.into_iter().chain(sigs.on_trap()).collect();
    next.extend(sigs.exported());
    next.extend(sigs.chip_fns());
    while let Some(id) = next.pop() {
        let Some(f) = by_id.get(&id).filter(|_| seen.insert(id)) else {
            continue;
        };
        next.extend(depth.calls(id));
        let mut see = |e: &TExpr| {
            let TExprKind::Builtin(Builtin::Task(t), args) = &e.kind else {
                return;
            };
            match t {
                TaskFn::Watch => out.watch = true,
                TaskFn::Feed | TaskFn::Atomic(AtomicOp::Read | AtomicOp::Write) => {}
                TaskFn::Fence | TaskFn::DmaReaches | TaskFn::DmaLink | TaskFn::DmaCount => {}
                TaskFn::TrapEnd => {}
                _ => out.tasks = true,
            }
            match t {
                TaskFn::Start => {
                    (out.starts, out.timed) = (true, true);
                    next.extend(crate::check::work_of(sigs, &args[1].ty));
                }
                TaskFn::Interrupt => next.extend(crate::check::handler_of(sigs, &args[1].ty)),
                TaskFn::Stop | TaskFn::Join | TaskFn::Stopping => out.ends = true,
                TaskFn::Now | TaskFn::Tick | TaskFn::Sleep => out.timed = true,
                TaskFn::Select => {
                    let time = |a: &[TExpr; 3]| matches!(a[0].ty, Ty::Int(k) if k != IntTy::Usize);
                    out.timed |= args.as_chunks::<3>().0.iter().any(time);
                }
                _ => {}
            }
        };
        each_expr(&f.body, &mut see);
        if let Some(c) = &f.contract {
            see(c);
        }
    }
    let reached: Vec<&TFn> = seen
        .iter()
        .filter_map(|id| by_id.get(id).copied())
        .collect();
    let direct = interrupts::direct(sigs, &reached, depth, out);
    out.direct = !direct.is_empty();
    out.late = direct.len() == 1 && !out.timed;
    *sigs.direct.borrow_mut() = direct;
    out
}

/// The scheduler. `packed` when a stack of the program does not grow, and
/// `live` when a trap may end one task, `traps` with an `on_trap`, and
/// `called` when C calls functions of the program.
pub(super) fn runtime_files(packed: bool, live: bool, traps: bool, called: bool) -> Vec<CFile> {
    let first: String = [
        (packed, PACKED),
        (live, SUPERVISED),
        (traps, board::ON_TRAP),
        (called, entries::EXPORTS),
    ]
    .iter()
    .filter(|u| u.0)
    .map(|u| u.1)
    .collect();
    let mut out = vec![
        CFile {
            name: "grz_sched.h".into(),
            text: HEADER.into(),
        },
        CFile {
            name: TASK_RUNTIME.into(),
            text: format!("{first}{SOURCE}"),
        },
    ];
    if packed {
        out.push(CFile {
            name: "grz_out.h".into(),
            text: OUTSIDE.into(),
        });
    }
    out
}

pub(super) const PACKED: &str = "#define GRZ_PACKED 1\n";

/// The constant with the size calculated for a task, in the file that is
/// compiled last.
pub const ROOM: &str = "grz_room_";

/// The name of the constant with the room a function asks for, when it may
/// reach itself.
pub const NEED: &str = "grz_need_";

/// The file with the sizes.
pub const SIZES: &str = "grz_stacks.c";

/// The declaration of a size that the driver gives later. In a chip it is a
/// number for the linker, so it takes nothing of the memory.
pub(super) fn size_of_stack(name: &str) -> String {
    match crate::target::current().is_board() {
        true => format!("extern const char {name}[] __attribute__((weak));"),
        false => format!("extern const size_t {name};"),
    }
}

/// And its use.
pub(super) fn stack_size(name: &str) -> String {
    match crate::target::current().is_board() {
        true => format!("(size_t)(uintptr_t){name}"),
        false => name.to_string(),
    }
}

/// What the driver needs to know of the tasks of a program with a stack that
/// does not grow, or to show their sizes.
pub struct Stacks {
    pub packed: bool,
    pub tasks: Vec<Task>,
    /// Where `main` is, whose stack is checked on a chip.
    pub main: Option<Span>,
    /// And where `on_trap` is, which runs on the same stack.
    pub on_trap: Option<Span>,
    /// The functions that C calls: the name for C, and the one in the C of
    /// the program.
    pub called: Vec<(String, String)>,
}

/// One task that the program creates.
pub struct Task {
    /// The function it runs, in C, and how the program calls it.
    pub run: String,
    pub name: String,
    pub at: Span,
    pub declared: Option<u64>,
    /// Its group may take the stacks from an allocator.
    pub packed: bool,
    /// Why it has no size, when it has none.
    pub endless: Option<String>,
}

pub(super) fn stacks(sigs: &Sigs, sources: &SourceMap, depth: &Depth, packed: bool) -> Stacks {
    let task = |t: &crate::depth::Task| Task {
        run: run_name(sigs, &t.work),
        name: match is_closure(sigs, &t.work) {
            Some(_) => {
                let (file, at) = (
                    sources.file(t.at.file),
                    sources.line_col(t.at.file, t.at.lo),
                );
                format!("{}:{}", file.display, at.0)
            }
            None => format!("{}.run", sigs.type_name(&t.work)),
        },
        at: crate::depth::name_of(sources, t.at),
        declared: t.declared.and_then(|n| u64::try_from(n).ok()),
        packed: t.packed,
        endless: depth.endless(t.f).map(|e| depth.says(sigs, e)),
    };
    let called = sigs.exported().map(|f| {
        let name = sigs.fns[f].export.clone();
        (name.unwrap_or_default(), entries::entry(sigs, f))
    });
    Stacks {
        called: called.collect(),
        packed,
        tasks: depth.tasks.iter().map(task).collect(),
        main: sigs.main_fn.map(|f| sigs.fns[f].span),
        on_trap: sigs.on_trap().map(|f| sigs.fns[f].span),
    }
}

/// The C file with the sizes: the room of each task, zero when it has none,
/// and the one each function that may reach itself asks for.
pub fn sizes_file(rooms: &[(String, u64)], needs: &BTreeMap<String, u64>) -> CFile {
    let mut text = String::from("#include <stddef.h>\n");
    for (run, n) in rooms {
        let _ = writeln!(text, "const size_t {ROOM}{run} = {n};");
    }
    for (f, n) in needs {
        let _ = writeln!(text, "const size_t {}{f} = {n};", NEED);
    }
    CFile {
        name: SIZES.into(),
        text,
    }
}

/// How the runtime asks the allocator of a group for memory, and gives it
/// back, for every type of allocator.
fn allocator_fns(sigs: &Sigs) -> String {
    let Some(i) = (0..sigs.ifaces.len()).find(|i| sigs.is_mem_allocator(*i)) else {
        return String::new();
    };
    let iface = sigs.iface_c(i);
    let me = format!(
        "grz_dyn_{iface} grz_a = {{ (void *)self, (const struct grz_vt_{iface} *)table }};"
    );
    let ask = sigs.table_fns(i).iter().find(|f| f.name == "allocate");
    let given = c_type(sigs, &ask.expect("`mem.Allocator` has `allocate`").ret);
    let align = match super::board::is_small(crate::target::current()) {
        true => 1,
        false => 16,
    };
    format!(
        "static inline void *grz_stack_take(const void *self, const void *table, size_t size) {{\n    \
         {me}\n    \
         {given} grz_t1 = grz_a.vt->allocate(grz_a.self, size, {align});\n    \
         bool good = !grz_t1.is_err && grz_t1.as.ok.len >= size && (uintptr_t)grz_t1.as.ok.ptr % {align} == 0;\n    \
         return good ? grz_t1.as.ok.ptr : NULL;\n}}\n\
         static inline void grz_stack_give(const void *self, const void *table, void *block, size_t size) {{\n    \
         {me}\n    \
         grz_a.vt->free(grz_a.self, (grz_sl_u8){{ block, size }});\n}}\n"
    )
}

/// What the header of a program with a stack that does not grow has more.
pub(super) fn packed_fns(sigs: &Sigs, fns: &[TFn]) -> String {
    let mut out = String::new();
    for ty in works(fns) {
        let room = format!("{ROOM}{}", run_name(sigs, &ty));
        let _ = writeln!(out, "{}", size_of_stack(&room));
    }
    let new_in = |f: &TFn| {
        let mut found = false;
        each_expr(&f.body, &mut |e| {
            found |= matches!(
                e.kind,
                TExprKind::Builtin(Builtin::Task(TaskFn::GroupIn), _)
            );
        });
        found
    };
    if fns.iter().any(new_in) {
        out += &allocator_fns(sigs);
    }
    out
}

/// The same, on a chip.
pub(super) fn board_main_task(sources: &SourceMap, at: Span) -> String {
    let file = match super::board::is_small(crate::target::current()) {
        true => "0".to_string(),
        false => c_string(sources.file(at.file).display.as_bytes()),
    };
    let line = sources.line_col(at.file, at.lo).0;
    format!("    static grz_own_t own;\n    grz_sched_main(&own, {file}, {line});\n")
}

/// The start of the C `main`: it becomes a task, and the one that waits when
/// the program stops with every task waiting.
pub(super) fn main_task(sigs: &Sigs, sources: &SourceMap, at: Span, live: bool) -> String {
    let file = c_string(sources.file(at.file).display.as_bytes());
    let line = sources.line_col(at.file, at.lo).0;
    if tells_end(sigs) {
        return format!("    grz_stack_starts({file}, {line});\n");
    }
    if !uses_tasks(sigs) {
        return String::new();
    }
    let ends = match live {
        true => "    grz_sched_ends_with(grz_own_end);\n",
        false => "",
    };
    format!(
        "    static grz_own_t own;\n#ifdef GRZ_ERROR_PATH\n    \
         static grz_err_place path[GRZ_ERR_RING];\n    own.err_ring = path;\n#endif\n    \
         grz_sched_main(&own, sizeof own, {file}, {line});\n    grz_ends_start();\n{ends}"
    )
}

/// The function a task runs for a value of type `ty`, which it owns.
pub(super) fn run_name(sigs: &Sigs, ty: &Ty) -> String {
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
    if !uses_tasks(sigs) {
        return String::new();
    }
    let works = works(fns);
    let mut out = ends_fns(sigs, fns, &works);
    out += &handler_fns(sigs, fns);
    for ty in works {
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

/// The group that a number of the library stands for.
fn group_of(raw: &str) -> String {
    format!("(grz_group_t *)(uintptr_t){raw}")
}

/// Moves the failure `from` of the runtime to the `task.Failure?` that `held`
/// points to.
fn failure_to(held: &str, from: &str) -> String {
    let text = |f: &str| format!("(grz_sl_u8){{(uint8_t *){from}.{f}, strlen({from}.{f})}}");
    format!(
        "{{ ({held})->some = true; ({held})->value.kind = {}; ({held})->value.file = {}; ({held})->value.line = (uint32_t){from}.line; }}",
        text("kind"),
        text("file")
    )
}

impl FnEmitter<'_> {
    /// Which task gets the ends in a value that goes through a channel is not
    /// known.
    fn ends_go(&mut self, lent: &TExpr, held: &str) {
        let opt = match &lent.kind {
            TExprKind::Borrow(b) => &b.ty,
            _ => &lent.ty,
        };
        let Ty::Opt(ty) = opt else { return };
        let value = match is_aggregate(opt) {
            true => format!("({held})->value."),
            false => format!("({held})->"),
        };
        for at in ends_sent(self.sigs, ty) {
            self.line(&format!("grz_chan_shared({value}{at});"));
        }
    }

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
                Ty::Int(IntTy::Usize) => {
                    let failure = self.fresh("grz_failure");
                    self.line(&format!("grz_failure_t {failure};"));
                    let to = failure_to(&v[1], &failure);
                    after.push(format!("if (grz_k == {k} && grz_ok) {to}"));
                    format!(
                        "{{ .kind = GRZ_WAIT_FAILED, .group = {}, .value = &{failure} }}",
                        group_of(&v[0])
                    )
                }
                Ty::Int(_) => format!(
                    "{{ .kind = GRZ_WAIT_TIME, .when = grz_later({}, {}) }}",
                    v[0], v[1]
                ),
                _ => {
                    let sends = matches!(a[2].kind, TExprKind::Bool(true));
                    if sends {
                        self.ends_go(&a[1], &v[1]);
                    }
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
        if self.sites.tests {
            self.line("GRZ_STEP();");
        }
        let number = match ty {
            Ty::Struct(s) => self.sigs.structs[s.0].form.number,
            _ => None,
        };
        let size = number.map_or_else(|| c_type(self.sigs, ty), |n| int_c(n).to_string());
        let register = || format!("*(volatile {size} *)({at})");
        let board = crate::target::current().is_board();
        match op {
            // One access of the size of the number that the struct is.
            AtomicOp::Read if number.is_some() => {
                let c = c_type(self.sigs, ty);
                Some(self.temp(ty, &format!("grz_of_number_{c}({})", register())))
            }
            AtomicOp::Write if number.is_some() => {
                let c = c_type(self.sigs, ty);
                self.line(&format!("{} = grz_number_{c}({});", register(), vals[1]));
                None
            }
            AtomicOp::Read => Some(self.temp(ty, &register())),
            AtomicOp::Write => {
                self.line(&format!("{} = {};", register(), vals[1]));
                None
            }
            AtomicOp::Get if board => Some(self.temp(ty, &format!("grz_atomic_get({at})"))),
            AtomicOp::Set if board => {
                self.line(&format!("(void)grz_atomic_swap({at}, {});", vals[1]));
                None
            }
            AtomicOp::Swap if board => {
                Some(self.temp(ty, &format!("grz_atomic_swap({at}, {})", vals[1])))
            }
            AtomicOp::Compare if board => {
                let expected = self.temp(ty, &vals[1]);
                let how = format!("grz_atomic_compare({at}, {expected}, {})", vals[2]);
                Some(self.temp(&Ty::Bool, &how))
            }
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
                let sign = if op == AtomicOp::Add { "+" } else { "-" };
                let change = match board {
                    true => format!("grz_atomic_change({at}, {sign}, {n})"),
                    false => format!("__atomic_fetch_{name}({at}, {n}, __ATOMIC_SEQ_CST)"),
                };
                let old = self.temp(ty, &change);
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
        let group = |v: &String| group_of(v);
        let chan = |v: &String| format!("(grz_chan_t *){v}.ptr");
        let call = match f {
            TaskFn::Group => return Some(format!("(size_t)(uintptr_t)grz_group_new({loc})")),
            TaskFn::Supervised => {
                return Some(format!("(size_t)(uintptr_t)grz_group_supervised({loc})"))
            }
            TaskFn::Failed => {
                let failure = self.fresh("grz_failure");
                self.line(&format!("grz_failure_t {failure};"));
                let to = failure_to(&vals[1], &failure);
                self.line(&format!(
                    "if (grz_group_failed({}, &{failure}, {loc})) {to}",
                    group(&vals[0])
                ));
                return None;
            }
            // Nothing asks for the group.
            TaskFn::GroupIn if self.sigs.chip.get().direct => return Some("(size_t)0".into()),
            TaskFn::GroupIn => {
                let a = self.temp(&args[0].ty, &vals[0]);
                return Some(format!(
                    "(size_t)(uintptr_t)grz_group_new_in(grz_stack_take, grz_stack_give, {a}.self, {a}.vt, {loc})"
                ));
            }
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
                let run = run_name(self.sigs, ty);
                let (how, more) = match self.sites.packed {
                    true => {
                        let declared = vals.get(3).map_or("0", String::as_str);
                        let room = stack_size(&format!("{ROOM}{run}"));
                        ("_in", format!(", {room}, {declared}"))
                    }
                    false => ("", String::new()),
                };
                format!(
                    "grz_group_start{how}({}, {run}, &{work}, sizeof {work}, _Alignof({}), {}, {name}, {loc}, {GIVEN}{run}, {GIVEN}n_{run}{more})",
                    group(&vals[0]),
                    c_type(self.sigs, ty),
                    vals[2]
                )
            }
            // The call of the library has nothing left to do, and is not made.
            TaskFn::Interrupt if self.sigs.chip.get().direct => return None,
            TaskFn::Interrupt => {
                let ty = &args[1].ty;
                let handler = self.temp(ty, &vals[1]);
                let (handle, over) = handler_names(self.sigs, ty);
                let over = match self.sigs.is_resource(ty) {
                    true => over,
                    false => "NULL".into(),
                };
                format!(
                    "grz_group_handle({}, {handle}, {over}, &{handler}, sizeof {handler}, {}, {loc})",
                    group(&vals[0]),
                    vals[2]
                )
            }
            TaskFn::Enter => return Some("grz_critical_enter()".into()),
            TaskFn::Exit => format!("grz_critical_leave({})", vals[0]),
            TaskFn::Watch => format!("grz_chip_watch({})", vals[0]),
            TaskFn::Feed => "grz_chip_watch_feed()".into(),
            TaskFn::TrapEnd => "grz_trap_over()".into(),
            TaskFn::Fence => "grz_chip_fence()".into(),
            TaskFn::DmaReaches => {
                return Some(format!("grz_dma_reaches({0}.ptr, {0}.len)", vals[0]));
            }
            TaskFn::DmaLink => {
                return Some(format!(
                    "grz_dma_link({0}.ptr, {0}.len, {1}.ptr)",
                    vals[0], vals[1]
                ));
            }
            TaskFn::DmaCount => return Some("grz_dma_count()".into()),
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
                if sends {
                    self.ends_go(&args[1], held);
                }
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
