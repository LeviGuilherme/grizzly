//! Programs for a chip with no operating system (Chapters 29 and 34,
//! `specs/037-boards`): the C compiler and the linker of each one, what a
//! build writes, and the memory that it takes. `boards/image.rs` writes what
//! the board reads, and `boards/emulator.rs` runs it.

mod emulator;
pub mod image;
pub mod tools;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::csources::CSources;
use crate::diag::Diagnostic;
use crate::emit::{self, CFile, Stacks, BOARD, BOARD_MAIN, BOARD_MEMORY, BOARD_TRAP};
use crate::span::Span;
use crate::stacks::{Measured, Program, Sizes, Stop};
use crate::target::Target;

pub use emulator::{run, End};
use image::Elf;

/// What a board has, for the message of a build.
struct Memory {
    /// The program memory that a program may take.
    program: u32,
    working: u32,
}

fn memory(target: Target) -> Memory {
    match target {
        Target::Atmega328p => Memory {
            program: 32 << 10,
            working: 2 << 10,
        },
        // The ones of `src/rt/boards/esp32s3.ld`.
        _ => Memory {
            program: 4032 << 10,
            working: 377 << 10,
        },
    }
}

/// The end of the name of the file that the board takes.
fn suffix(target: Target) -> &'static str {
    match target {
        Target::Atmega328p => "hex",
        _ => "bin",
    }
}

/// The file for the board, beside the program.
pub fn for_the_board(target: Target, elf: &Path) -> PathBuf {
    elf.with_extension(suffix(target))
}

/// Why a program was not built.
pub enum Failure {
    Diagnostic(Box<Diagnostic>),
    Io(String),
}

impl From<String> for Failure {
    fn from(msg: String) -> Self {
        Failure::Io(msg)
    }
}

/// How the C compiler reads a program for the chip.
pub fn flags(target: Target, release: bool) -> Vec<&'static str> {
    let mut out = match target {
        // An `f64` has 64 bits in every target; in C for this chip a
        // `double` has 32 unless it is asked.
        Target::Atmega328p => vec!["--target=avr", "-mmcu=atmega328p", "-mdouble=64", "-Os"],
        _ if release => vec!["--target=xtensa-esp-elf", "-mcpu=esp32s3", "-O2"],
        _ => vec!["--target=xtensa-esp-elf", "-mcpu=esp32s3", "-O1"],
    };
    if !release {
        out.push("-g");
    }
    // What the program does not reach stays out, function by function.
    out.extend([
        "-std=c11",
        "-ffreestanding",
        "-fno-builtin",
        "-ffunction-sections",
        "-fdata-sections",
    ]);
    out
}

/// The C compiler of a chip, with what every file of a library takes.
pub fn compiler(target: Target, release: bool) -> Result<Vec<String>, String> {
    let tools = tools::for_a_build(target)?;
    let mut out = vec![tools.clang.display().to_string()];
    out.extend(flags(target, release).into_iter().map(String::from));
    Ok(out)
}

/// Builds the program into `out`, and what the board takes beside it. `dir`
/// keeps the files of the way. The memory it takes, for the person.
pub fn build(
    target: Target,
    (files, outside): (&[CFile], &CSources),
    stacks: &Stacks,
    out: &Path,
    release: bool,
    dir: &Path,
) -> Result<String, Failure> {
    let tools = tools::for_a_build(target)?;
    let c = dir.join("c");
    for f in files {
        crate::cache::write(&c.join(&f.name), &f.text)?;
    }
    // One unit, so the C compiler sees every call of the program: it is what
    // makes it small enough for a chip, in both kinds of build.
    let unit = emit::single_unit(files);
    crate::cache::write(&c.join(&unit.name), &unit.text)?;
    let mut flags: Vec<String> = flags(target, release)
        .into_iter()
        .map(String::from)
        .collect();
    if let Ok(more) = std::env::var("GRIZZLY_CFLAGS") {
        flags.extend(more.split_whitespace().map(String::from));
    }
    let sources = [unit.name.as_str(), BOARD];
    let object = |name: &str| dir.join(name).with_extension("o");
    let compile = |name: &str| -> Result<String, String> {
        let cc = |more: &[&str]| {
            let mut cmd = Command::new(&tools.clang);
            cmd.args(&flags).args(more).arg("-I").arg(&c);
            cmd.arg(c.join(name));
            cmd
        };
        let mut cmd = cc(&["-fstack-usage", "-c"]);
        done(&tools.clang, cmd.arg("-o").arg(object(name)).output())?;
        done(&tools.clang, cc(&["-E", "-P"]).output())
    };
    // The C of the packages, with a report of its stacks too.
    let mut base = vec![tools.clang.display().to_string()];
    base.extend(flags.iter().cloned());
    base.push("-fstack-usage".into());
    let (others, _) = outside.objects(&base, dir)?;
    let texts = std::thread::scope(|scope| {
        let all = sources.map(|name| scope.spawn(move || compile(name)));
        all.map(|t| t.join().unwrap_or_else(|_| Err("the build stopped".into())))
    });
    if let Some(d) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d).map_err(|e| format!("cannot create `{}`: {e}", d.display()))?;
    }
    let mut program = Program::for_a_board(target.usize_bits() == 16);
    for (name, text) in sources.iter().zip(texts) {
        program.read(&text?);
        let report = std::fs::read_to_string(object(name).with_extension("su"));
        program.report(&report.unwrap_or_default())?;
    }
    for object in &others {
        let report = std::fs::read_to_string(object.with_extension("su"));
        program.report(&report.unwrap_or_default())?;
    }
    for text in outside.texts(&base, dir)? {
        program.read_outside(&text);
    }
    for (own, symbol) in outside.names() {
        program.same(own, symbol);
    }
    for (name, entry) in &stacks.called {
        program.exports(name, entry);
    }
    // The size of the stack of each task is a number for the linker.
    let mut numbers = Vec::new();
    if program.measured() {
        let sizes = Measured::of(&program, stacks, release).map_err(|stop| match stop {
            Stop::Errors(mut all) => Failure::Diagnostic(Box::new(all.list.remove(0))),
            Stop::Other(msg) => Failure::Io(msg),
        })?;
        let rooms = sizes.rooms.iter().map(|(run, n)| (emit::ROOM, run, *n));
        let needs = sizes.needs.iter().map(|(f, n)| (emit::NEED, f, *n));
        let all = rooms.chain(needs);
        numbers.extend(all.map(|(what, f, n)| format!("--defsym={what}{f}={n}")));
    }
    // Through a file of the way: a program that is refused leaves the one of
    // before as it was.
    let elf_file = dir.join("program.elf");
    let mut link = Command::new(&tools.linker);
    link.args(["--gc-sections", "-T"]).arg(c.join(BOARD_MEMORY));
    link.args(sources.map(object))
        .args(&others)
        .arg(&tools.builtins);
    link.args(&numbers);
    let linked = link.arg("-o").arg(&elf_file).output();
    if let Some(msg) = linked.as_ref().ok().and_then(|o| too_large(target, o)) {
        return Err(Failure::Io(msg));
    }
    let said = linked.as_ref().map(|o| String::from_utf8_lossy(&o.stderr));
    if let Some(msg) = said.ok().and_then(|said| outside.missing(&said)) {
        return Err(Failure::Io(msg));
    }
    done(&tools.linker, linked)?;
    let bytes = std::fs::read(&elf_file)
        .map_err(|e| format!("cannot read `{}`: {e}", elf_file.display()))?;
    let elf = Elf::read(&bytes).ok_or_else(|| "the linker did not write a program".to_string())?;
    let symbol = |name: &str| elf.symbols.get(name).copied().unwrap_or_default();
    let left = symbol("grz_stack_top").saturating_sub(symbol("grz_stack_low"));
    let mut sizes = Sizes::new(&program);
    let stack = sizes.board(BOARD_MAIN);
    check_stack(target, "main", &stack, left, stacks.main)?;
    // It starts again at the top of the same stack.
    let after = stacks.on_trap.map(|_| sizes.board(BOARD_TRAP));
    if let Some(after) = &after {
        check_stack(target, "on_trap", after, left, stacks.on_trap)?;
    }
    let stack = stack.max(after.unwrap_or(Ok(0)));
    let board = match target {
        Target::Atmega328p => image::hex(&elf).into_bytes(),
        _ => image::esp32s3(&elf),
    };
    for (path, bytes) in [
        (out.to_path_buf(), &bytes),
        (for_the_board(target, out), &board),
    ] {
        std::fs::write(&path, bytes)
            .map_err(|e| format!("cannot write `{}`: {e}", path.display()))?;
    }
    let has = memory(target);
    Ok(format!(
        "program memory: {} of {} bytes\nworking memory: {} of {} bytes, and up to {} for the stack",
        elf.kept(),
        has.program,
        symbol("grz_ram_used"),
        has.working,
        stack.unwrap_or_default(),
    ))
}

/// `E0512` for a stack of `main` or `on_trap` with no size, or that passes the memory the
/// program leaves (rule 18).
fn check_stack(
    target: Target,
    of: &str,
    stack: &Result<u64, String>,
    left: u32,
    at: Option<Span>,
) -> Result<(), Failure> {
    let (what, why) = match stack {
        Ok(n) if *n <= u64::from(left) => return Ok(()),
        Ok(n) => (
            format!("the stack of `{of}` may need {n} bytes, and {left} are left"),
            format!(
                "the `{}` has {} bytes of working memory",
                target.name(),
                memory(target).working
            ),
        ),
        // A case of the suite may call itself (`tests/README.md`).
        Err(_) if crate::target::in_the_suite() => return Ok(()),
        Err(f) => (
            format!("the stack of `{of}` cannot be calculated"),
            format!("`{f}` calls itself, or a function that cannot be known here"),
        ),
    };
    match at {
        Some(at) => Err(Failure::Diagnostic(Box::new(
            Diagnostic::new("E0512", at, what).label(why),
        ))),
        None => Err(Failure::Io(what)),
    }
}

/// The message of a program that does not fit, from the one of the linker:
/// `section '.text' will not fit in region 'flash': overflowed by 10 bytes`.
fn too_large(target: Target, out: &Output) -> Option<String> {
    let said = String::from_utf8_lossy(&out.stderr);
    let mut most: Option<(bool, u64)> = None;
    for line in said.lines() {
        let Some((_, rest)) = line.split_once("will not fit in region '") else {
            continue;
        };
        let (region, rest) = rest.split_once('\'')?;
        let digits = |c: &char| c.is_ascii_digit();
        let over = rest.chars().skip_while(|c| !digits(c)).take_while(digits);
        let over: u64 = over.collect::<String>().parse().ok()?;
        if most.is_none_or(|(_, n)| over > n) {
            most = Some((region == "ram", over));
        }
    }
    let (ram, over) = most?;
    let (kind, has) = match ram {
        true => ("working", memory(target).working),
        false => ("program", memory(target).program),
    };
    Some(format!(
        "the program does not fit in the `{}`: it passes the {has} bytes of {kind} memory by {over}",
        target.name()
    ))
}

/// What a program of the toolchain wrote, when it did its work.
pub fn done(tool: &Path, result: std::io::Result<Output>) -> Result<String, String> {
    let out = result.map_err(|e| format!("could not run `{}`: {e}", tool.display()))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).to_string());
    }
    Err(format!(
        "`{}` failed; this is a defect of the Grizzly compiler\n{}{}",
        tool.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    ))
}
