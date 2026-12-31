//! The C of the handlers of interrupts (Chapter 30).
//!
//! The runtime keeps a handler in the memory of its group, and finds it by
//! the number of the interrupt (`src/rt/grz_sched_board.c`). A program for
//! the Uno that starts no task and never ends a group needs none of it: when
//! each handler is given once, in `main`, for an interrupt that the compiler
//! knows, the vector of the chip runs the handler itself, as in C.

use super::*;
use crate::depth::{of_tasks, Depth};
use crate::sigs::Direct;

/// The values that handle interrupts, which the groups own.
fn handlers(fns: &[TFn]) -> Vec<Ty> {
    let mut out: Vec<Ty> = Vec::new();
    for f in fns {
        each_expr(&f.body, &mut |e| {
            if let TExprKind::Builtin(Builtin::Task(TaskFn::Interrupt), args) = &e.kind {
                if !out.contains(&args[1].ty) {
                    out.push(args[1].ty.clone());
                }
            }
        });
    }
    out
}

/// The function that the runtime calls at an interrupt, for a handler of type
/// `ty`, and the one that ends the handler. The names are the ones that
/// `stacks` looks for.
pub(super) fn handler_names(sigs: &Sigs, ty: &Ty) -> (String, String) {
    let name = mangle(sigs, ty);
    (format!("grz_handle_{name}"), format!("grz_over_{name}"))
}

/// The call `group.interrupt(irq, handler)`, with its arguments.
fn is_interrupt<'a>(sigs: &Sigs, e: &'a TExpr) -> Option<&'a [TExpr]> {
    match &e.kind {
        TExprKind::Call(f, args) if of_tasks(sigs, *f) == Some("interrupt") => Some(args),
        _ => None,
    }
}

/// How many calls of `interrupt` a list of statements has.
fn count(sigs: &Sigs, stmts: &[TStmt]) -> usize {
    let mut n = 0;
    each_expr(stmts, &mut |e| {
        n += usize::from(is_interrupt(sigs, e).is_some())
    });
    n
}

/// How many of them are inside a loop.
fn count_in_loops(sigs: &Sigs, stmts: &[TStmt]) -> usize {
    let of = |s: &TStmt| match s {
        TStmt::While(..) | TStmt::For { .. } | TStmt::ForEach { .. } => {
            count(sigs, std::slice::from_ref(s))
        }
        TStmt::If(_, a, b, _) => count_in_loops(sigs, a) + count_in_loops(sigs, b),
        TStmt::Block(b, _) => count_in_loops(sigs, b),
        TStmt::Switch { cases, .. } => cases.iter().map(|c| count_in_loops(sigs, &c.body)).sum(),
        _ => 0,
    };
    stmts.iter().map(of).sum()
}

/// The number of an interrupt written with its name.
fn number_of(sigs: &Sigs, irq: &TExpr) -> Option<u8> {
    let TExprKind::EnumValue(e, v, _) = &irq.kind else {
        return None;
    };
    let info = &sigs.enums[e.0];
    let chip = crate::modules::is_chip(&sigs.modules[info.module].key);
    u8::try_from(info.variants[*v].value).ok().filter(|_| chip)
}

/// The handlers that the vectors run, when all of them may be: `reached` has
/// the functions that the program runs.
pub(super) fn direct(
    sigs: &Sigs,
    reached: &[&TFn],
    depth: &Depth,
    uses: crate::sigs::ChipUses,
) -> Vec<Direct> {
    let none = Vec::new();
    let small = board::is_small(crate::target::current());
    if !small || uses.starts || uses.ends || crate::target::in_the_suite() {
        return none;
    }
    let mut main = None;
    let mut elsewhere = 0;
    for f in reached {
        if Some(f.id) == sigs.main_fn {
            main = Some(f);
        } else {
            elsewhere += count(sigs, &f.body);
        }
        if depth.calls(f.id).any(|g| Some(g) == sigs.main_fn) {
            return none;
        }
    }
    let Some(main) = main.filter(|_| elsewhere == 0) else {
        return none;
    };
    if count_in_loops(sigs, &main.body) > 0 {
        return none;
    }
    let mut out: Vec<Direct> = Vec::new();
    let mut known = true;
    each_expr(&main.body, &mut |e| {
        let Some([_, irq, handler]) = is_interrupt(sigs, e) else {
            return;
        };
        // Two for one interrupt are a trap, and the timer of the library has
        // three of its own.
        let number = number_of(sigs, irq)
            .filter(|n| out.iter().all(|d| d.number != *n))
            .filter(|n| !uses.timed || !(11..=13).contains(n));
        match number {
            Some(number) => out.push(Direct {
                number,
                ty: handler.ty.clone(),
            }),
            None => known = false,
        }
    });
    if known {
        out
    } else {
        none
    }
}

/// The vectors of a program that runs its handlers in them, for the assembly
/// of the start.
pub(super) fn vectors(direct: &[Direct], timed: bool) -> String {
    let mut out = String::from("#define GRZ_VECTORS");
    for n in 1..=25u8 {
        let to = match direct.iter().any(|d| d.number == n) {
            true => format!("jmp grz_vector_{n}"),
            false if timed => "call grz_vector".into(),
            false => "jmp 2f".into(),
        };
        let _ = write!(out, " \"    {to}\\n\"");
    }
    out + "\n"
}

/// The functions that run the handlers and end them, and the vectors.
pub(super) fn handler_fns(sigs: &Sigs, fns: &[TFn]) -> String {
    let mut out = String::new();
    let direct = sigs.direct.borrow();
    // One that comes before its handler waits for it.
    let alone = sigs.chip.get().late;
    for d in direct.iter() {
        let f = crate::check::handler_of(sigs, &d.ty).expect("a handler has `handle`");
        let (c, run, n) = (c_type(sigs, &d.ty), &sigs.fns[f].c_name, d.number);
        let early = match alone {
            true => String::new(),
            false => {
                let _ = writeln!(out, "static volatile bool grz_given_{n};");
                format!(" if (!grz_given_{n}) {{ grz_chip_mute({n}, 0); return; }}")
            }
        };
        let _ = writeln!(
            out,
            "static {c} grz_handler_{n};\n__attribute__((signal, used)) void grz_vector_{n}(void) {{{early} {run}(&grz_handler_{n}); grz_vector_ends(); }}"
        );
    }
    if !direct.is_empty() {
        return out;
    }
    for ty in handlers(fns) {
        let Some(f) = crate::check::handler_of(sigs, &ty) else {
            continue;
        };
        let (handle, over) = handler_names(sigs, &ty);
        let c = c_type(sigs, &ty);
        let run = &sigs.fns[f].c_name;
        let _ = writeln!(
            out,
            "static inline void {handle}(void *env) {{ {run}(({c} *)env); }}"
        );
        if sigs.is_resource(&ty) {
            let _ = writeln!(
                out,
                "static inline void {over}(void *env) {{ grz_drop_{c}(env); }}"
            );
        }
    }
    out
}

impl FnEmitter<'_> {
    /// The call `group.interrupt(irq, handler)` of a handler that the vector
    /// runs.
    pub(super) fn direct_interrupt(&mut self, e: &TExpr, vals: &[String]) -> bool {
        if self.sigs.direct.borrow().is_empty() {
            return false;
        }
        let Some([_, irq, _]) = is_interrupt(self.sigs, e) else {
            return false;
        };
        let n = number_of(self.sigs, irq).expect("the interrupt is known");
        self.line(&format!("grz_handler_{n} = {};", vals[2]));
        if !self.sigs.chip.get().late {
            self.line("__asm__ volatile(\"\" : : : \"memory\");");
            self.line(&format!("grz_given_{n} = true;"));
        }
        self.line(&format!("grz_chip_give({n});"));
        true
    }
}
