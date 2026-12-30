//! What a program is compiled for: the computer, or a chip with no operating
//! system (Chapter 29, `specs/037-boards`). The phases ask here how large a
//! `usize` is and whether there is an operating system. What is of one chip,
//! as its start, its memory and its programs, is in
//! `boards.rs`.

use std::cell::Cell;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    /// The computer where the compiler runs.
    #[default]
    Host,
    Esp32s3,
    Atmega328p,
}

pub const ALL: [Target; 3] = [Target::Host, Target::Esp32s3, Target::Atmega328p];

impl Target {
    /// The name in `[build]` and after `--target`.
    pub fn name(self) -> &'static str {
        match self {
            Target::Host => "host",
            Target::Esp32s3 => "esp32s3",
            Target::Atmega328p => "atmega328p",
        }
    }

    pub fn from_name(name: &str) -> Option<Target> {
        ALL.into_iter().find(|t| t.name() == name)
    }

    /// The names, for a message.
    pub fn names() -> String {
        let names = ALL.map(|t| format!("`{}`", t.name()));
        format!("{} or {}", names[..2].join(", "), names[2])
    }

    pub fn is_board(self) -> bool {
        self != Target::Host
    }

    /// The size of `usize` for the checks. On a computer it is taken as 64
    /// bits, and the runtime checks it against the real one.
    pub fn usize_bits(self) -> u32 {
        match self {
            Target::Host => 64,
            Target::Esp32s3 => 32,
            Target::Atmega328p => 16,
        }
    }
}

thread_local! {
    static CURRENT: Cell<Target> = const { Cell::new(Target::Host) };
}

/// Sets the target of the compilation that begins in this thread.
pub fn set(target: Target) {
    CURRENT.with(|c| c.set(target));
}

/// The target of the compilation of this thread.
pub fn current() -> Target {
    CURRENT.with(Cell::get)
}

/// Whether the program is a case of the acceptance suite that runs on a chip:
/// there `std.io` writes to the serial port and `main` may return
/// (`tests/README.md`).
pub fn in_the_suite() -> bool {
    current().is_board() && std::env::var_os("GRIZZLY_BOARD_SUITE").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_is_its_target() {
        for t in ALL {
            assert_eq!(Target::from_name(t.name()), Some(t));
        }
        assert_eq!(Target::from_name("esp32"), None);
        assert_eq!(Target::names(), "`host`, `esp32s3` or `atmega328p`");
    }
}
