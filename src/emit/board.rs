//! What a program for a chip has besides the C of its modules: the start of
//! the chip, its memory and, where a trap is a number, the table of its
//! places (`specs/037-boards`).

use std::cell::RefCell;
use std::fmt::Write;

use super::values::zero_const;
use super::{c_type, CFile};
use crate::sigs::{ChipUses, Direct, Sigs};
use crate::target::Target;
use crate::types::Ty;

/// The start of the chip, its trap and its serial port.
pub const BOARD: &str = "grz_board.c";
/// Its memory, for the linker.
pub const BOARD_MEMORY: &str = "grz_board.ld";
/// What the start calls.
pub const BOARD_MAIN: &str = "grz_board_main";
/// What the end of a program with an `on_trap` calls.
pub const BOARD_TRAP: &str = "grz_on_trap";
/// The part of the program with the places of the traps, a line for each. It
/// does not go to the chip.
pub const TRAPS: &str = ".grz.traps";

/// The kinds of trap, in the order of the numbers of `grz_board.h`, from 1.
pub const KINDS: [&str; 13] = [
    "overflow", "bounds", "convert", "div", "shift", "contract", "panic", "assert", "utf8",
    "empty", "handle", "deadlock", "stack",
];

/// The last place a trap that is a number may name: the ones after it have
/// no line.
const LAST: usize = 0xFFE;

/// Whether a trap of the target is a number.
pub fn is_small(target: Target) -> bool {
    target.is_small()
}

/// The macros of the target, for the headers of the runtime.
pub(super) fn macros(target: Target) -> &'static str {
    match target {
        Target::Host => "",
        Target::Described(_) => "#define GRZ_BOARD 1\n#define GRZ_DESCRIBED 1\n",
        _ if is_small(target) => "#define GRZ_BOARD 1\n#define GRZ_SMALL 1\n",
        _ => "#define GRZ_BOARD 1\n",
    }
}

/// The macro of a program with an `on_trap`.
pub(super) const ON_TRAP: &str = "#define GRZ_ON_TRAP 1\n";

/// The macros of what the program uses: only that of the runtime goes to the
/// chip.
pub(super) fn uses_of(uses: ChipUses) -> String {
    let all = [
        (uses.tasks, "#define GRZ_TASKS 1\n"),
        (uses.starts, "#define GRZ_STARTS 1\n"),
        (uses.timed, "#define GRZ_TIMED 1\n"),
        (uses.direct, "#define GRZ_VECTOR 1\n"),
        (uses.late, "#define GRZ_LATE 1\n"),
        (uses.watch, "#define GRZ_WATCH 1\n"),
        (uses.traps, ON_TRAP),
    ];
    all.iter().filter(|u| u.0).map(|u| u.1).collect()
}

/// The files of a chip. When the program has tasks, or waits, the start has
/// the vectors of the interrupts, and the scheduler is there.
pub(super) fn files(
    target: Target,
    uses: ChipUses,
    direct: &[Direct],
    library: bool,
) -> Vec<CFile> {
    // The package has the start and the memory of a chip that it describes.
    let (start, memory, chip) = match target {
        Target::Host => return Vec::new(),
        Target::Esp32s3 => (
            include_str!("../rt/boards/esp32s3.c"),
            include_str!("../rt/boards/esp32s3.ld"),
            include_str!("../rt/boards/esp32s3_tasks.h"),
        ),
        Target::Atmega328p => (
            include_str!("../rt/boards/atmega328p.c"),
            include_str!("../rt/boards/atmega328p.ld"),
            include_str!("../rt/boards/atmega328p_tasks.h"),
        ),
        Target::Described(_) => (
            include_str!("../rt/boards/described.c"),
            "",
            include_str!("../rt/boards/described_tasks.h"),
        ),
    };
    let file = |name: &str, text: &str| CFile {
        name: name.into(),
        text: text.into(),
    };
    let mut with = uses_of(uses);
    if uses.direct {
        with += &super::interrupts::vectors(direct, uses.timed);
    }
    // The program that has a library starts the chip.
    let own = match library {
        true => concat!(
            "#define GRZ_LIBRARY 1\n",
            include_str!("../rt/grz_board_library.c")
        ),
        false => "",
    };
    // What is the same in every chip whose traps have a message. The package,
    // or the program that has the library, may have its own.
    let described = target.described().is_some();
    let weak = match library || described {
        true => "#define GRZ_SHARED __attribute__((weak))\n",
        false => "#define GRZ_SHARED\n",
    };
    let shared = match (is_small(target), library) {
        (true, _) => "",
        (false, true) => include_str!("../rt/grz_board_text.c"),
        (false, false) => concat!(
            include_str!("../rt/grz_board_text.c"),
            include_str!("../rt/grz_board_memory.c")
        ),
    };
    let text = format!("{with}{}{weak}{own}{start}{shared}", macros(target));
    let mut out = vec![
        file("grz_board.h", include_str!("../rt/grz_board.h")),
        file("grz_decimal.h", include_str!("../rt/grz_decimal.h")),
        file(BOARD, &text),
    ];
    if described {
        out.push(file("grz_irqs.h", include_str!("../rt/grz_irqs.h")));
    } else {
        out.push(file(BOARD_MEMORY, memory));
    }
    if uses.tasks {
        let scheduler = include_str!("../rt/grz_sched_board.c");
        out.extend([
            file("grz_sched.h", include_str!("../rt/grz_sched_board.h")),
            file("grz_chip.h", chip),
            file("grz_sched_board.c", scheduler),
        ]);
    }
    out
}

/// What the C of the runtime calls of the chip that a package describes: the
/// functions of its `Chip`, over the one value of it.
pub(super) fn of_the_chip(sigs: &Sigs) -> String {
    let own = sigs.own_chip.borrow();
    let Some(chip) = own.as_ref() else {
        return String::new();
    };
    let ty = c_type(sigs, &chip.ty);
    let value = zero_const(sigs, &chip.ty).unwrap_or_else(|| "{0}".into());
    let mut out = format!("\nstatic {ty} grz_the_chip = {value};\n");
    for (name, f) in &chip.fns {
        let info = &sigs.fns[*f];
        let slice = info.params.get(1).map(|p| c_type(sigs, &p.ty));
        let slice = slice.unwrap_or_default();
        let (head, args) = match *name {
            "write" => (
                "void grz_board_write(const void *p, size_t n)",
                format!(", ({slice}){{(void *)(uintptr_t)p, n}}"),
            ),
            "end" => ("void grz_its_end(uint8_t code)", ", code".into()),
            "now" => ("uint64_t grz_its_now(void)", String::new()),
            "alarm" => ("void grz_its_alarm(uint64_t instant)", ", instant".into()),
            "rest" => ("void grz_its_rest(void)", String::new()),
            "stack" => (
                "size_t grz_its_stack(void *low, size_t room, size_t start)",
                format!(", ({slice}){{low, room}}, start"),
            ),
            "turn" => ("void grz_its_turn(void)", String::new()),
            "listen" => ("void grz_its_listen(uint8_t n)", ", n".into()),
            _ => ("void grz_its_mute(uint8_t n)", ", n".into()),
        };
        let back = if info.ret == Ty::Void { "" } else { "return " };
        let _ = writeln!(
            out,
            "{head};\n{head} {{ {back}{}(&grz_the_chip{args}); }}",
            info.c_name
        );
    }
    out
}

/// The places of the traps that are numbers.
#[derive(Default)]
pub(super) struct Places(RefCell<Vec<(String, usize)>>);

impl Places {
    /// The number of a place, from 1.
    pub fn number(&self, file: &str, line: usize) -> usize {
        let mut all = self.0.borrow_mut();
        let known = all.iter().position(|(f, l)| f == file && *l == line);
        let at = known.unwrap_or_else(|| {
            all.push((file.to_string(), line));
            all.len() - 1
        });
        (at + 1).min(LAST + 1)
    }

    /// The table, in the program and not in the chip.
    pub fn table(&self) -> String {
        let all = self.0.borrow();
        let mut out = format!("\n__asm__(\".pushsection {TRAPS},\\\"\\\",@progbits\\n\"\n");
        for (file, line) in all.iter().take(LAST) {
            // Twice: a string of the assembler inside a string of C.
            let file = file.replace('\\', "\\\\").replace('"', "\\\"");
            let file = file.replace('\\', "\\\\").replace('"', "\\\"");
            let _ = writeln!(out, "    \".ascii \\\"{file}:{line}\\\\n\\\"\\n\"");
        }
        out += "    \".popsection\\n\");\n";
        out
    }
}
