//! What a program for a chip has besides the C of its modules: the start of
//! the chip, its memory and, where a trap is a number, the table of its
//! places (`specs/037-boards`).

use std::cell::RefCell;
use std::fmt::Write;

use super::CFile;
use crate::target::Target;

/// The start of the chip, its trap and its serial port.
pub const BOARD: &str = "grz_board.c";
/// Its memory, for the linker.
pub const BOARD_MEMORY: &str = "grz_board.ld";
/// What the start calls.
pub const BOARD_MAIN: &str = "grz_board_main";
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
    target.usize_bits() == 16
}

/// The macros of the target, for the headers of the runtime.
pub(super) fn macros(target: Target) -> &'static str {
    match target {
        Target::Host => "",
        _ if is_small(target) => "#define GRZ_BOARD 1\n#define GRZ_SMALL 1\n",
        _ => "#define GRZ_BOARD 1\n",
    }
}

/// The files of a chip. `tasks` when the program has some, or waits: then the
/// start has the vectors of the interrupts, and the scheduler is there.
pub(super) fn files(target: Target, tasks: bool) -> Vec<CFile> {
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
    let with = if tasks { "#define GRZ_TASKS 1\n" } else { "" };
    let mut out = vec![
        file("grz_board.h", include_str!("../rt/grz_board.h")),
        file("grz_decimal.h", include_str!("../rt/grz_decimal.h")),
        file(BOARD, &format!("{with}{}{start}", macros(target))),
        file(BOARD_MEMORY, memory),
    ];
    if tasks {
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
