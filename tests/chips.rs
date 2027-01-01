//! A chip that a package describes (rules 30 to 35 of
//! `specs/040-c-both-ways`): the packages of `tests/chips/`, in the emulator
//! that each one names in its `run`.
//!
//! A machine without the emulator, or without the linker of LLVM, leaves the
//! programs out, unless `GRIZZLY_BOARDS_REQUIRED=1`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct Folder(PathBuf);

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        match entry.path().is_dir() {
            true => copy(&entry.path(), &to),
            // With its permission to run.
            false => {
                std::fs::copy(entry.path(), &to).unwrap();
            }
        }
    }
}

impl Folder {
    /// A program for a copy of a chip of `tests/chips`, with a text of a file
    /// of the chip changed.
    fn new(name: &str, chip: &str, main: &str, changes: &[(&str, &str, &str)]) -> Folder {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("chip-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        copy(&root().join("tests/chips").join(chip), &dir.join(chip));
        for (file, from, to) in changes {
            let path = dir.join(chip).join(file);
            let text = std::fs::read_to_string(&path).unwrap().replace('\r', "");
            assert!(text.contains(from), "{file} has no {from:?}");
            std::fs::write(path, text.replacen(from, to, 1)).unwrap();
        }
        let project = format!(
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nunsafe = true\n\n[build]\ntarget = \"{chip}\"\n\n[dependencies]\n{chip} = {{ path = \"../{chip}\" }}\n"
        );
        std::fs::create_dir_all(dir.join("app/src")).unwrap();
        std::fs::write(dir.join("app/grizzly.toml"), project).unwrap();
        std::fs::write(dir.join("app/src/main.grz"), main).unwrap();
        Folder(dir)
    }

    fn grizzly(&self, args: &[&str]) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_grizzly"));
        cmd.args(args).current_dir(self.0.join("app"));
        cmd.stdin(Stdio::null()).output().unwrap()
    }

    /// Runs the program in both kinds of build: what it writes, and its code.
    fn runs(&self, want: &str, code: i32) {
        for how in [&["run"][..], &["run", "--release"]] {
            let out = self.grizzly(how);
            let text = String::from_utf8_lossy(&out.stdout).replace('\r', "");
            let text = text.replace('\\', "/");
            assert_eq!(
                (text.as_str(), out.status.code()),
                (want, Some(code)),
                "{}",
                said(&out)
            );
        }
    }

    /// What the build says of a program that it refuses.
    fn refused(&self) -> String {
        let out = self.grizzly(&["build"]);
        assert_eq!(out.status.code(), Some(1), "{}", said(&out));
        said(&out)
    }
}

fn said(out: &Output) -> String {
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace('\r', "");
    (text(&out.stdout) + &text(&out.stderr)).replace('\\', "/")
}

fn has(program: &str) -> bool {
    let mut cmd = Command::new(program);
    cmd.arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Whether the programs of this computer build one for another processor.
fn builds() -> bool {
    let beside = |c: PathBuf| c.with_file_name(format!("ld.lld{}", std::env::consts::EXE_SUFFIX));
    let clang = grizzly::toolchain::find_clang();
    let there = clang.is_some_and(|c| beside(c).is_file() || has("ld.lld"));
    there || std::env::var_os("GRIZZLY_BOARDS_REQUIRED").is_some()
}

fn runs(emulator: &str) -> bool {
    builds() && (has(emulator) || std::env::var_os("GRIZZLY_BOARDS_REQUIRED").is_some())
}

const ARM: &str = "qemu-system-arm";
const RISCV: &str = "qemu-system-riscv64";

/// Three tasks: two that sleep and send, and one that never waits, which the
/// end of its turn takes the processor from. The last one ends the program,
/// with a trap, from its own stack.
const TASKS: &str = r#"
import std.hardware;
import std.mem;
import std.sync;
import std.task;
import std.time;

struct Beat : task.Job {
    sync.Sender<u32> out;
    u32 id;

    void run(Self job) {
        for (i in 0..3) {
            task.sleep(time.ms(30));
            _ = job.out.send(job.id * 10 + u32(i));
        }
    }
}

sync.Atomic<bool> over = {};

struct Busy : task.Job {
    void run(Self job) {
        while (!over.get()) { }
    }
}

void main() {
    u8[24576] room = {};
    mem.Arena arena = mem.arena(&room);
    sync.Channel<u32, 4> values = {};
    task.Group g = task.group_in(arena);
    Beat one = { .out = values.sender(), .id = 1 };
    Beat two = { .out = values.sender(), .id = 2 };
    Busy busy = {};
    g.start(busy);
    g.start(one);
    g.start(two);
    sync.Receiver<u32> input = values.receiver();
    u32 sum = 0;
    for (_ in 0..6) {
        if (input.receive() is some v) {
            sum += v;
        }
    }
    over.set(true);
    g.join();
    assert(sum == 96);
    panic("done");
}
"#;

#[test]
fn the_tasks_run_on_an_arm() {
    if runs(ARM) {
        let f = Folder::new("tasks-arm", "lm3s6965", TASKS, &[]);
        f.runs("trap: panic at src/main.grz:49: done\n", 101);
    }
}

/// Another processor, with addresses of 64 bits.
#[test]
fn the_tasks_run_on_a_risc_v_of_64_bits() {
    if runs(RISCV) {
        let f = Folder::new("tasks-riscv", "virt", TASKS, &[]);
        f.runs("trap: panic at src/main.grz:49: done\n", 101);
    }
}

/// The handler runs once for each interrupt, and the group ends with it.
#[test]
fn a_handler_runs_at_each_interrupt() {
    let main = r#"
import lm3s6965: Irq;
import std.hardware;
import std.mem;
import std.sync: Atomic;
import std.task;
import std.time;

Atomic<u32> calls = {};

struct Counter : task.Handler {
    void handle(ref Self counter) {
        _ = calls.add(1);
    }
}

void main() {
    u8[512] space = {};
    mem.Arena arena = mem.arena(&space);
    task.Group g = task.group_in(arena);
    Counter counter = {};
    g.interrupt(Irq.Timer0, counter);
    // SAFETY: a one in this register asks for an interrupt of the program.
    ref hardware.Reg<u32> ask = unsafe hardware.at(0xE000_E200);
    for (i in 1..4) {
        ask.write(1 << 19);
        assert(hardware.wait_until(() => calls.get() == u32(i), time.s(1)));
    }
    g.stop();
    g.join();
    ask.write(1 << 19);
    assert(!hardware.wait_until(() => calls.get() != 3, time.ms(5)));
    panic("three");
}
"#;
    if runs(ARM) {
        let f = Folder::new("handler", "lm3s6965", main, &[]);
        f.runs("trap: panic at src/main.grz:33: three\n", 101);
    }
}

/// `on_trap` has the stack of `main`, also when the trap is of a task.
#[test]
fn on_trap_runs_after_the_trap_of_a_task() {
    let main = r#"
import std.mem;
import std.task;
import std.trap;

struct Wrong : task.Job {
    u32 at;

    void run(Self job) {
        u32[2] few = {};
        few[job.at] = 1;
    }
}

void on_trap(trap.Info info) {
    u32[1024] all = {};
    all[info.line] = 1;
    assert(info.kind != trap.Kind.Bounds, "the last words");
    trap.end();
}

void main() {
    u8[4096] room = {};
    mem.Arena arena = mem.arena(&room);
    task.Group g = task.group_in(arena);
    Wrong wrong = { .at = 7 };
    g.start(wrong);
    g.join();
    while (true) { }
}
"#;
    for (chip, emulator) in [("lm3s6965", ARM), ("virt", RISCV)] {
        if runs(emulator) {
            let f = Folder::new(&format!("on-trap-{chip}"), chip, main, &[]);
            let out = f.grizzly(&["run"]);
            let text = said(&out);
            assert!(text.contains("trap: bounds at src/main.grz:11"), "{text}");
            assert!(text.contains("the last words"), "{text}");
            assert_eq!(out.status.code(), Some(101), "{text}");
        }
    }
}

const PANIC: &str = "void main() {\n    panic(\"over\");\n}\n";

/// A trap inside `write` would call it again: the program ends with no words.
#[test]
fn a_trap_inside_the_chip_ends_the_program() {
    if runs(ARM) {
        let from = "uart.data.write(b);";
        let change = ("src/lib.grz", from, "uart.data.write(b / (b - b));");
        let f = Folder::new("trap-in-write", "lm3s6965", PANIC, &[change]);
        f.runs("", 101);
    }
}

/// The value of `Chip` keeps what the functions put there.
#[test]
fn a_chip_has_fields() {
    if runs(ARM) {
        let field = (
            "src/lib.grz",
            "hardware.Interrupts {\n",
            "hardware.Interrupts {\n    u32 written;\n\n",
        );
        let count = (
            "src/lib.grz",
            "uart.data.write(b);",
            "uart.data.write(b);\n            chip.written += 1;",
        );
        let end = (
            "src/lib.grz",
            "unsafe c.chip_end(code);",
            "unsafe c.chip_end(u8(chip.written));",
        );
        let f = Folder::new("fields", "lm3s6965", PANIC, &[field, count, end]);
        let words = "trap: panic at src/main.grz:2: over\n";
        f.runs(words, words.len() as i32);
    }
}

/// What the package has to bring, said by the name of what is missing.
#[test]
fn what_the_package_does_not_have_is_named() {
    if !builds() {
        return;
    }
    let divides = "import std.time;\nimport std.task;\nvoid main() {\n    task.sleep(time.ms(1));\n    while (true) { }\n}\n";
    let without = ("grizzly.toml", ", \"c/divide.c\"", "");
    let chip = (
        "src/lib.grz",
        "return unsafe c.chip_now();",
        "u64 n = unsafe c.chip_now();\n        return n / (n / 7 + 1);",
    );
    let f = Folder::new("no-division", "lm3s6965", divides, &[without, chip]);
    let text = f.refused();
    assert!(text.contains("__aeabi_uldivmod"), "{text}");
    let low = ("memory.ld", "    grz_stack_low = .;\n", "");
    let f = Folder::new("no-stack", "lm3s6965", PANIC, &[low]);
    let text = f.refused();
    assert!(text.contains("grz_stack_low"), "{text}");
    let small = ("memory.ld", "LENGTH = 64K", "LENGTH = 200");
    let f = Folder::new("small", "lm3s6965", PANIC, &[small]);
    let text = f.refused();
    assert!(text.contains("error[E0512]"), "{text}");
}

#[test]
fn a_package_with_no_run_only_builds() {
    if !builds() {
        return;
    }
    let change = ("grizzly.toml", "run = \"tools/run\"\n", "");
    let f = Folder::new("no-run", "lm3s6965", PANIC, &[change]);
    let out = f.grizzly(&["build"]);
    assert!(out.status.success(), "{}", said(&out));
    assert!(said(&out).contains("program memory: "));
    let out = f.grizzly(&["run"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(said(&out).contains("no `run`"), "{}", said(&out));
}

/// The interrupts and the end of a program in the assembly of every processor
/// that a package may name, which the C compiler alone checks here.
#[test]
fn every_processor_builds() {
    if !builds() {
        return;
    }
    let main = format!(
        "import std.trap;\n{}\nvoid on_trap(trap.Info info) {{\n    trap.end();\n}}\n",
        TASKS.replace("import std.hardware;\n", "")
    );
    let all = [
        ("arm32", "cortex-r5", 32, ""),
        ("arm64", "cortex-a53", 64, ""),
        ("riscv32", "sifive-e31", 32, ""),
        ("x64", "x86-64", 64, ""),
    ];
    std::thread::scope(|scope| {
        for (arch, cpu, bits, flags) in all {
            let main = &main;
            scope.spawn(move || {
                // Its start is of another processor: only the name is there.
                let start = "typedef unsigned long long u64;\nvoid grz_board_main(void);\nvoid start(void) { grz_board_main(); }\nvoid chip_rest(void) {}\nu64 chip_ticks(void) { return 0; }\nvoid chip_alarm(u64 n) { (void)n; }\nvoid chip_end(unsigned char code) { (void)code; }\nu64 __aeabi_uldivmod(u64 a, u64 b) { return a + b; }\nu64 __udivdi3(u64 a, u64 b) { return a + b; }\n";
                let describes = format!(
                    "arch = \"{arch}\"\ncpu = \"{cpu}\"\nos = \"none\"\npointer_bits = {bits}\nc_flags = [{flags}]\n"
                );
                let old = "arch = \"riscv64\"\ncpu = \"sifive-s51\"\nos = \"none\"\npointer_bits = 64\nc_flags = [\"-mcmodel=medany\"]\n";
                let change = ("grizzly.toml", old, describes.as_str());
                let name = format!("processor-{arch}");
                // The code of x64 that Clang writes has addresses of 31 bits.
                let low = ("memory.ld", "0x80000000", "0x100000");
                let f = Folder::new(&name, "virt", main, &[change, low]);
                std::fs::write(f.0.join("virt/c/start.c"), start).unwrap();
                for how in [&["build"][..], &["build", "--release"]] {
                    let out = f.grizzly(how);
                    assert!(out.status.success(), "{arch}: {}", said(&out));
                }
            });
        }
    });
}

/// SC-006: nothing of the compiler knows the chips.
#[test]
fn no_file_of_the_compiler_has_their_names() {
    fn look(dir: &Path) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                look(&path);
                continue;
            }
            let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).to_lowercase();
            for name in ["lm3s6965", "stellaris", "sifive"] {
                assert!(!text.contains(name), "{} has {name}", path.display());
            }
        }
    }
    look(&root().join("src"));
}

/// The numbers of C have the sizes of the chip, not the ones of the computer:
/// a `long` has 64 bits there also when Windows, where it has 32, compiles.
#[test]
fn a_long_has_the_size_of_the_chip() {
    if !builds() {
        return;
    }
    for (chip, bits) in [("virt", "u64"), ("lm3s6965", "u32")] {
        let main = format!(
            "import c \"wide.h\" as wide;\n\nvoid main() {{\n    // SAFETY: it takes a number, and keeps nothing.\n    {bits} n = unsafe wide.next({bits}(1));\n    assert(n == 2);\n    while (true) {{ }}\n}}\n"
        );
        let f = Folder::new(&format!("long-{chip}"), chip, &main, &[]);
        let header = "unsigned long next(unsigned long n);\n";
        std::fs::write(f.0.join("app/src/wide.h"), header).unwrap();
        let out = f.grizzly(&["check"]);
        assert!(out.status.success(), "{}", said(&out));
    }
}
