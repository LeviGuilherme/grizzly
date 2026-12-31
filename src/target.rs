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

    /// Whether a trap of the target is a number, with no message.
    pub fn is_small(self) -> bool {
        self.usize_bits() == 16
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

/// How the command compiles the program (`std.build`, Chapter 32).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Build {
    /// With `--release`.
    pub release: bool,
    /// For `grizzly test`.
    pub test: bool,
}

/// What `std.target` and `std.build` have, by module and name: a value of an
/// enum by the name of its variant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Given {
    Bool(bool),
    Int(i128),
    Text(&'static str),
    Variant(&'static str),
}

/// The value the compiler gives a constant of the library.
pub fn given(module: &str, name: &str) -> Option<Given> {
    let (target, build) = (current(), BUILD.with(Cell::get));
    Some(match (module, name) {
        ("std.target", "os") => Given::Variant(match target {
            Target::Host if cfg!(windows) => "Windows",
            Target::Host if cfg!(target_os = "macos") => "MacOs",
            Target::Host => "Linux",
            _ => "None",
        }),
        ("std.target", "arch") => Given::Variant(match target {
            Target::Esp32s3 => "Xtensa",
            Target::Atmega328p => "Avr",
            Target::Host if cfg!(target_arch = "aarch64") => "Arm64",
            Target::Host if cfg!(target_arch = "riscv64") => "RiscV64",
            Target::Host => "X64",
        }),
        ("std.target", "endian") => Given::Variant(match target {
            Target::Host if cfg!(target_endian = "big") => "Big",
            _ => "Little",
        }),
        ("std.target", "pointer_bits") => Given::Int(i128::from(target.usize_bits())),
        ("std.target", "name") => Given::Text(target.name()),
        ("std.build", "debug") => Given::Bool(!build.release),
        ("std.build", "release") => Given::Bool(build.release),
        ("std.build", "test") => Given::Bool(build.test),
        _ => return None,
    })
}

thread_local! {
    static BUILD: Cell<Build> = const { Cell::new(Build { release: false, test: false }) };
    static CURRENT: Cell<Target> = const { Cell::new(Target::Host) };
}

/// Sets the target of the compilation that begins in this thread.
pub fn set(target: Target) {
    CURRENT.with(|c| c.set(target));
}

/// Sets how the program is compiled in this thread.
pub fn set_build(build: Build) {
    BUILD.with(|b| b.set(build));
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
