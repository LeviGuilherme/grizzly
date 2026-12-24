//! What the command writes. Standard output may be a pipe whose reader goes
//! away (`grizzly emit-c p.grz | head`): the command then ends at once, in
//! silence, with exit code 141, the one a shell shows for a program stopped
//! by a closed pipe. Standard error that cannot be written is ignored. Every
//! line of `src/` goes through here; the `print!` family, which panics on a
//! closed pipe, is refused by the lints of `lib.rs`.

use std::fmt::Arguments;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::sync::Mutex;

/// 128 and the number of `SIGPIPE`.
pub const CLOSED: i32 = 141;

/// The temporary folders to delete if the command ends early.
static SCRATCH: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Remembers a temporary folder.
pub fn keep_track(dir: PathBuf) {
    SCRATCH.lock().unwrap_or_else(|e| e.into_inner()).push(dir);
}

/// Writes to standard output, or gives the error.
pub fn try_write(text: Arguments) -> std::io::Result<()> {
    std::io::stdout().lock().write_fmt(text)
}

/// Writes to standard output; when it cannot, the command ends.
pub fn write(text: Arguments) {
    if let Err(e) = try_write(text) {
        leave(&e);
    }
}

/// Writes to standard error, when it can.
pub fn error(text: Arguments) {
    let _ = std::io::stderr().lock().write_fmt(text);
}

/// Writes what is still held, before the command ends with `code`.
pub fn finish(code: i32) -> i32 {
    match std::io::stdout().lock().flush() {
        Ok(()) => code,
        Err(e) => leave(&e),
    }
}

/// Ends the command after `e`, an error of standard output.
pub fn leave(e: &std::io::Error) -> ! {
    for dir in SCRATCH.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        let _ = std::fs::remove_dir_all(dir);
    }
    if e.kind() == ErrorKind::BrokenPipe {
        std::process::exit(CLOSED);
    }
    error(format_args!("error: cannot write the output: {e}\n"));
    std::process::exit(1);
}

/// `print!`, for the command.
macro_rules! out {
    ($($t:tt)*) => { $crate::out::write(format_args!($($t)*)) };
}

/// `println!`, for the command.
macro_rules! outln {
    () => { $crate::out::write(format_args!("\n")) };
    ($($t:tt)*) => { $crate::out::write(format_args!("{}\n", format_args!($($t)*))) };
}

/// `eprint!`, for the command.
macro_rules! err {
    ($($t:tt)*) => { $crate::out::error(format_args!($($t)*)) };
}

/// `eprintln!`, for the command.
macro_rules! errln {
    ($($t:tt)*) => { $crate::out::error(format_args!("{}\n", format_args!($($t)*))) };
}
