//! What a program for a chip has besides the C of its modules: the start of
//! the chip, its memory and, where a trap is a number, the table of its
//! places (`specs/037-boards`).

use std::cell::RefCell;
use std::fmt::Write;

use super::CFile;
use crate::sigs::{ChipUses, Direct};
use crate::target::Target;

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
    let mut out = vec![
        file("grz_board.h", include_str!("../rt/grz_board.h")),
        file("grz_decimal.h", include_str!("../rt/grz_decimal.h")),
        file(BOARD, &format!("{with}{}{own}{start}", macros(target))),
        file(BOARD_MEMORY, memory),
    ];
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
