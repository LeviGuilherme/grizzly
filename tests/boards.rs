//! Programs for the two chips (`specs/037-boards`): what a case of the suite
//! cannot hold, and the parts of their runtime that run on the computer too.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use grizzly::boards::image::Elf;
use grizzly::target::Target;

/// A chip has no C library: its texts of numbers are the ones of the
/// computer, and the numbers of its texts too.
#[test]
fn numbers_and_texts_are_the_ones_of_the_computer() {
    if !cfg!(target_os = "linux") {
        // The C library of Windows and the one of macOS write some numbers
        // in another way.
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let program = std::env::temp_dir().join(format!("grizzly-decimal-{}", std::process::id()));
    let cc = grizzly::toolchain::find().expect("a C compiler");
    let built = Command::new(&cc.cmd[0])
        .args(&cc.cmd[1..])
        .args(["-std=gnu11", "-O2", "-Wall", "-I"])
        .arg(root.join("src/rt"))
        .arg(root.join("tests/boards/decimal/decimal.c"))
        .arg("-o")
        .arg(&program)
        .output()
        .expect("the C compiler runs");
    assert!(built.status.success(), "{built:?}");
    let ran = Command::new(&program).output().expect("the program runs");
    let _ = std::fs::remove_file(&program);
    assert!(ran.status.success(), "{ran:?}");
}

fn grizzly(args: &[&str]) -> (i32, String, String) {
    let ran = Command::new(env!("CARGO_BIN_EXE_grizzly"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .expect("grizzly runs");
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n");
    (
        ran.status.code().unwrap_or(-1),
        text(&ran.stdout),
        text(&ran.stderr),
    )
}

const LISTED: &str = "tests/etapa-8/pass/p05_listing/app";

/// `grizzly check --unsafe` (Chapter 30): each `unsafe` with its place, the
/// ones of a dependency under its name, and none of the library.
#[test]
fn every_unsafe_is_listed() {
    let (code, out, _) = grizzly(&["check", "--unsafe", LISTED]);
    assert_eq!(code, 0);
    let want = "\
main.grz:10   unsafe wire.half(8)

wire
lib.grz:6     unsafe u32 half
lib.grz:12    unsafe half(n / 2)

2 unsafe expressions in 2 packages
";
    assert_eq!(out, want);
}

#[test]
fn every_unsafe_is_listed_in_json() {
    let (code, _, out) = grizzly(&["check", "--unsafe", "--format", "json", LISTED]);
    assert_eq!(code, 0);
    let lines: Vec<&str> = out.lines().filter(|l| l.contains("\"unsafe\"")).collect();
    assert_eq!(lines.len(), 3, "{out}");
    let file = lines[1].replace("\\\\", "/");
    assert!(file.contains("wire/src/lib.grz"), "{out}");
    assert!(lines[1].contains("\"line\":6"), "{out}");
}

#[test]
fn a_program_with_errors_is_not_listed() {
    let case = "tests/etapa-8/fail/f10_call_not_marked.grz";
    let (code, out, err) = grizzly(&["check", "--unsafe", case]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("E0801"), "{err}");
}

/// `--target` names what the program is for, and wins over the project file.
#[test]
fn the_options_of_a_target() {
    let program = "tests/etapa-8/pass/p08_at.grz";
    let (code, _, err) = grizzly(&["check", "--target", "z80", program]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("esp32s3"), "{err}");
    let (code, _, _) = grizzly(&["test", "--target", "esp32s3", program]);
    assert_eq!(code, 2);
    let (code, _, _) = grizzly(&["check", "--port", "COM3", program]);
    assert_eq!(code, 2);
    let (code, _, _) = grizzly(&["build", "--unsafe", program]);
    assert_eq!(code, 2);
    // The program uses `std.io`, which only the computer has.
    let (code, _, err) = grizzly(&["check", "--target", "esp32s3", program]);
    assert_eq!(code, 1);
    assert!(err.contains("E0305"), "{err}");
    let (code, _, _) = grizzly(&["check", "--target", "host", program]);
    assert_eq!(code, 0);
}

/// The folder with the toolchain of a chip, as the suite looks for it.
fn has_board(target: &str) -> bool {
    std::env::var_os("GRIZZLY_BOARDS_REQUIRED").is_some()
        || std::env::var_os("GRIZZLY_BOARDS").is_some_and(|d| Path::new(&d).join(target).is_dir())
}

/// Runs a program that never ends, until its serial port has sent `want`
/// after receiving `sent`.
fn talks(args: &[&str], sent: &str, want: &str) {
    talks_every(args, sent, want, Duration::from_secs(120));
}

/// The same, sending again after each `pause` with no answer: the emulator
/// tells of a byte when it comes, and not of the ones that came before the
/// program asked for the interrupt.
fn talks_every(args: &[&str], sent: &str, want: &str, pause: Duration) {
    let mut start = Command::new(env!("CARGO_BIN_EXE_grizzly"));
    // A group of its own, to stop the emulator with the command, as Ctrl+C.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut start, 0);
    let mut child = start
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .arg("run")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("grizzly runs");
    let mut input = child.stdin.take().unwrap();
    input.write_all(sent.as_bytes()).unwrap();
    input.flush().unwrap();
    let mut output = child.stdout.take().unwrap();
    let (tell, told) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut block = [0; 256];
        while let Ok(n @ 1..) = output.read(&mut block) {
            if tell.send(block[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut got = Vec::new();
    let text = |got: &[u8]| String::from_utf8_lossy(got).replace('\r', "");
    let end = Instant::now() + Duration::from_secs(120);
    while !text(&got).contains(want) {
        let left = end.saturating_duration_since(Instant::now());
        match told.recv_timeout(left.min(pause)) {
            Ok(more) => got.extend(more),
            Err(RecvTimeoutError::Timeout) if left > pause => {
                let _ = input.write_all(sent.as_bytes());
                let _ = input.flush();
            }
            Err(_) => break,
        }
    }
    let id = child.id().to_string();
    let _ = match cfg!(windows) {
        true => Command::new("taskkill")
            .args(["/T", "/F", "/PID", &id])
            .output(),
        false => Command::new("kill")
            .args(["-KILL", "--", &format!("-{id}")])
            .output(),
    };
    let _ = child.wait();
    drop(told);
    let _ = reader.join();
    let got = text(&got);
    assert!(got.contains(want), "{args:?} sent {got:?}");
}

const DRIVER: &str = "tests/etapa-8/build/b01_uart_driver";

/// SC-001: the driver of Chapter 29 answers what is typed.
#[test]
fn the_driver_of_chapter_29_answers() {
    if !has_board("esp32s3") {
        return;
    }
    talks(&[DRIVER], "ol\u{e1}\n", "Grizzly pronto\nol\u{e1}\n");
    talks(&["--release", DRIVER], "abc", "Grizzly pronto\nabc");
}

/// The network that reads digits gives, for each image that did not train it,
/// the answer of the same one in C, and its products are right at any address.
/// The instructions of both are in `docs/architecture/benchmarks.md`.
#[test]
fn a_network_reads_digits_as_the_one_in_c() {
    if !has_board("esp32s3") {
        return;
    }
    let want = "images: 397 the same as in C, 362 right\n";
    for mode in [&["--release"][..], &[]] {
        talks(&[mode, &["tests/boards/digits"]].concat(), "", want);
    }
}

/// Its files are the ones that the chapter builds.
#[test]
fn the_driver_is_the_one_of_the_book() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |p: &str| {
        std::fs::read_to_string(root.join(p))
            .unwrap()
            .replace("\r\n", "\n")
    };
    let book = read("docs/src/ch29-uart-driver.md");
    let pieces: Vec<&str> = book
        .split("```c,grizzly\n")
        .skip(1)
        .filter_map(|p| p.split("```").next())
        .collect();
    let main = read("tests/etapa-8/build/b01_uart_driver/src/main.grz");
    let main = main.lines().skip(2).collect::<Vec<_>>().join("\n") + "\n";
    assert!(pieces.contains(&main.as_str()));
    let board = read("tests/etapa-8/build/b01_uart_driver/src/board.grz");
    assert!(pieces.contains(&board.as_str()));
    // The driver is written in two steps.
    let uart = read("tests/etapa-8/build/b01_uart_driver/src/uart.grz");
    let steps = pieces.iter().filter(|p| {
        let inside = p.trim_end().trim_end_matches('}').trim_end();
        inside.contains("pub void write") && uart.contains(inside)
    });
    assert_eq!(steps.count(), 2);
}

const ECHO: &str = "tests/etapa-8/build/b03_echo_by_interrupt";

/// The echo by interrupt of Chapter 30 answers what is typed.
#[test]
fn the_echo_by_interrupt_of_chapter_30_answers() {
    if !has_board("esp32s3") {
        return;
    }
    let pause = Duration::from_secs(2);
    talks_every(&[ECHO], "ol\u{e1}\n", "ol\u{e1}\n", pause);
    talks_every(&["--release", ECHO], "abc", "abc", pause);
}

/// Its handler, its `main` and what the driver gains are the ones of the
/// chapter.
#[test]
fn the_echo_by_interrupt_is_the_one_of_the_book() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |p: &str| {
        std::fs::read_to_string(root.join(p))
            .unwrap()
            .replace("\r\n", "\n")
    };
    let book = read("docs/src/ch30-baixo-nivel.md");
    let mine = |file: &str| read(&format!("{ECHO}/src/{file}.grz"));
    let main = mine("main");
    let handler = main.find("struct SerialHandler").expect("the handler");
    let start = main.find("void main() {").expect("`main`");
    let uart = mine("uart");
    let types = uart.find("@as(u32)").expect("the registers");
    let init = uart.find("\n    pub void init").expect("`init`");
    let rx = uart.find("    pub void enable_rx").expect("the methods");
    let write = uart.find("\n    pub void write(").expect("`write`");
    for text in [
        &main[handler..start - 1],
        &main[start..],
        &format!("{}}}\n", &uart[types..init]),
        &uart[rx..write],
    ] {
        assert!(book.contains(&format!("```c,grizzly\n{text}```")), "{text}");
    }
    let line = "pub const usize GPIO = esp32s3.GPIO;";
    assert!(book.contains(line) && mine("board").contains(line));
}

const HEARTBEAT: &str = "tests/etapa-8/build/b02_heartbeat";

/// SC-001 of `specs/039-chip-tasks`: the program of Chapter 31 is one for the
/// computer and for the chip, where the clock of `task.sleep` is a timer.
#[test]
fn the_heartbeat_of_chapter_31_beats_on_both() {
    let beats = |n: u32| (0..n).fold(String::new(), |s, i| s + &format!("ligado h\u{e1} {i} s\n"));
    let start = Instant::now();
    // What the driver says of a GCC in place of Clang is not of the program.
    let (code, out, _) = grizzly(&["run", HEARTBEAT]);
    assert_eq!((code, out), (0, beats(5)), "the computer");
    assert!(start.elapsed() >= Duration::from_secs(4));
    let (code, _, said) = grizzly(&["check", "--all-targets", HEARTBEAT]);
    assert_eq!(code, 0, "{said}");
    if !has_board("esp32s3") {
        return;
    }
    let start = Instant::now();
    talks(&["--target", "esp32s3", HEARTBEAT], "", &beats(4));
    assert!(start.elapsed() >= Duration::from_secs(3));
    talks(
        &["--target", "esp32s3", "--release", HEARTBEAT],
        "",
        &beats(2),
    );
}

/// With the clock of the machine, a sleep of the chip may end late, and never
/// early. How late is shown: on some machines it is tens of milliseconds.
#[test]
fn a_sleep_never_ends_early() {
    if !has_board("esp32s3") {
        return;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_grizzly"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("GRIZZLY_BOARD_SUITE", "1")
        .args(["run", "--target", "esp32s3", "tests/boards/sleeps.grz"])
        .output()
        .expect("grizzly runs");
    let said = String::from_utf8_lossy(&out.stdout);
    println!("{said}");
    let error = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{said}{error}");
    assert_eq!(said.lines().filter(|l| l.contains("us late")).count(), 4);
}

/// Its files are the ones that the chapter builds, over the driver of
/// Chapter 29.
#[test]
fn the_heartbeat_is_the_one_of_the_book() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |p: &str| {
        std::fs::read_to_string(root.join(p))
            .unwrap()
            .replace("\r\n", "\n")
    };
    let book = read("docs/src/ch31-heartbeat.md");
    let mine = |file: &str| read(&format!("{HEARTBEAT}/{file}"));
    let main = mine("src/main.grz");
    let main = main.lines().skip(2).collect::<Vec<_>>().join("\n") + "\n";
    for text in [
        main,
        mine("src/uptime.grz"),
        mine("src/output.grz"),
        mine("src/screen.grz"),
    ] {
        assert!(book.contains(&format!("```c,grizzly\n{text}```")), "{text}");
    }
    assert!(book.contains(&format!("```toml\n{}```", mine("grizzly.toml"))));
    assert_eq!(
        mine("src/board.grz"),
        read(&format!("{DRIVER}/src/board.grz"))
    );
    let uart = mine("src/uart.grz");
    let line = uart.find("\n    pub void line").expect("the method");
    assert!(book.contains(&uart[line..]));
    let driver = read(&format!("{DRIVER}/src/uart.grz"));
    let same = uart[..line]
        .replace("import output: Output;\n", "")
        .replace("Uart : Output {", "Uart {");
    assert_eq!(same + "}\n", driver);
}

/// Rule 19: on the Uno, only the constants read by position alone stay in
/// the program memory.
#[test]
fn constants_read_by_position_stay_in_program_memory() {
    let c = |target: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_grizzly"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env("GRIZZLY_BOARD_SUITE", "1")
            .args(["emit-c", "--target", target])
            .arg("tests/etapa-8/pass/p09_constants.grz")
            .output()
            .expect("grizzly runs");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let kept = |c: &str, name: &str| {
        let line = c.lines().find(|l| l.contains(&format!("_{name} = {{")));
        line.unwrap_or_else(|| panic!("no {name}"))
            .contains("GRZ_FLASH")
    };
    let uno = c("atmega328p");
    for name in ["TABLE", "SONG", "RATIOS", "FLAGS", "GRID"] {
        assert!(kept(&uno, name), "{name}");
    }
    for name in ["NAME", "SLICED"] {
        assert!(!kept(&uno, name), "{name}");
    }
    assert!(!c("esp32s3").contains("GRZ_FLASH grz_arr"));
}

/// The vectors of a program in C with the function of the 18th.
const VECTOR_18: &str = "-DGRZ_VECTORS=\"    .rept 17\\n    jmp 2f\\n    .endr\\n    jmp __vector_18\\n    .rept 7\\n    jmp 2f\\n    .endr\\n\"";

/// The program memory of one of the programs of `tests/boards/uno` written
/// in C, with the flags, the start and the linker of a Grizzly program.
fn size_in_c(name: &str, dir: &Path) -> u64 {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let boards = root.join("src/rt/boards");
    let tools = grizzly::boards::tools::find(Target::Atmega328p).expect("the toolchain");
    let done = |cmd: &mut Command| {
        let out = cmd.output().expect("the tool runs");
        assert!(out.status.success(), "{out:?}");
    };
    let program = root.join(format!("tests/boards/uno/{name}.c"));
    let objects = [(program, "c.o"), (boards.join("atmega328p.c"), "start.o")];
    // The program by interrupt has the function of one of them.
    let vectors = match name {
        "echo_irq" => &[VECTOR_18][..],
        _ => &[],
    };
    let objects = objects.map(|(source, object)| {
        let object = dir.join(object);
        done(
            Command::new(&tools.clang)
                .args(grizzly::boards::flags(Target::Atmega328p, true))
                .args(["-Wall", "-DGRZ_BOARD=1", "-DGRZ_SMALL=1", "-I"])
                .arg(root.join("src/rt"))
                .args(vectors)
                .arg("-c")
                .arg(source)
                .arg("-o")
                .arg(&object),
        );
        object
    });
    let out = dir.join("c.elf");
    done(
        Command::new(&tools.linker)
            .args(["--gc-sections", "-T"])
            .arg(boards.join("atmega328p.ld"))
            .args(objects)
            .arg(tools.builtins.as_ref().unwrap())
            .arg("-o")
            .arg(&out),
    );
    let bytes = std::fs::read(out).expect("the program");
    u64::from(Elf::read(&bytes).expect("an ELF file").kept())
}

/// SC-002 (IMP-008): a program for the Uno takes at most 1.3 times the
/// program memory of the same one in C.
#[test]
fn blink_and_echo_are_near_the_size_of_c() {
    if !has_board("atmega328p") {
        return;
    }
    let dir = std::env::temp_dir().join(format!("grizzly-uno-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["blink", "echo", "echo_irq"] {
        let program = format!("tests/boards/uno/{name}.grz");
        let out = dir.join("grizzly.elf");
        let out = out.to_str().unwrap();
        let target = ["build", "--release", "--target", "atmega328p"];
        let (code, told, said) = grizzly(&[&target[..], &[&program, "-o", out]].concat());
        assert_eq!(code, 0, "{said}");
        let size = told
            .split("program memory: ")
            .nth(1)
            .and_then(|s| s.split(' ').next()?.parse::<u64>().ok())
            .unwrap_or_else(|| panic!("no size in {told:?}"));
        let c = size_in_c(name, &dir);
        println!("{name}: {size} bytes, and {c} in C");
        assert!(size * 10 <= c * 13, "{name}: {size} bytes, and {c} in C");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The echo answers in the emulator of the Uno, and the one by interrupt.
#[test]
fn the_echo_of_the_uno_answers() {
    if !has_board("atmega328p") {
        return;
    }
    let by_interrupt = "tests/boards/uno/echo_irq.grz";
    talks(&["--target", "atmega328p", by_interrupt], "abc", "abc");
    talks(
        &["--target", "atmega328p", "--release", by_interrupt],
        "abc",
        "abc",
    );
    talks(
        &["--target", "atmega328p", "tests/boards/uno/echo.grz"],
        "ol\u{e1}\n",
        "Grizzly pronto\nol\u{e1}\n",
    );
}

/// Rules 17 and 18: what does not fit in the chip is an error of the build,
/// and the stack of `main` is part of it.
#[test]
fn what_does_not_fit_is_refused() {
    let dir = std::env::temp_dir().join(format!("grizzly-fit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ends = "    while (true) {\n    }\n}\n";
    let endless = format!(
        "u16 sum(u16 n) {{\n    if (n == 0) {{\n        return 0;\n    }}\n    return n + sum(n - 1);\n}}\n\nvoid main() {{\n    u16 total = sum(3);\n    assert(total == 6);\n{ends}"
    );
    // The chip writes positions that the C compiler does not know.
    let wide = "import std.hardware: Reg;

void main() {
    ref Reg<u8> port = unsafe hardware.at(0xC6);
    u8[2040] all = {};
    while (true) {
        u8 at = port.read();
        all[at] = at;
        port.write(all[usize(at) * 4]);
    }
}
"
    .to_string();
    for target in ["esp32s3", "atmega328p"] {
        if !has_board(target) {
            continue;
        }
        for (name, text) in [("endless", &endless), ("wide", &wide)] {
            let source = dir.join(name).with_extension("grz");
            std::fs::write(&source, text).unwrap();
            let out = dir.join(format!("{name}-{target}.elf"));
            let (code, _, err) = grizzly(&[
                "build",
                "--target",
                target,
                source.to_str().unwrap(),
                "-o",
                out.to_str().unwrap(),
            ]);
            let fits = name == "wide" && target == "esp32s3";
            assert_eq!(code == 0, fits, "{target} {name}: {err}");
            assert!(
                fits || err.contains("error[E0512]"),
                "{target} {name}: {err}"
            );
            assert_eq!(out.exists(), fits, "{target} {name}");
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// What a program sent before its trap is shown whole, with letters typed
/// that it never read.
#[test]
fn nothing_is_lost_before_a_trap() {
    if !has_board("esp32s3") {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let from = root.join("tests/etapa-8/build/b01_uart_driver");
    let to = std::env::temp_dir().join(format!("grizzly-lost-{}", std::process::id()));
    std::fs::create_dir_all(to.join("src")).unwrap();
    for file in ["grizzly.toml", "src/board.grz", "src/uart.grz"] {
        std::fs::copy(from.join(file), to.join(file)).unwrap();
    }
    let main = std::fs::read_to_string(from.join("src/main.grz")).unwrap();
    let (start, _) = main.split_once("    while (true)").unwrap();
    let end = "    for (i in 0..300) {\n        serial.write(\"one more line\\n\");\n    }
    u8[2] all = { 1, 2 };\n    usize n = 2;\n    while (true) {\n        assert(all[n] == 1);\n    }\n}\n";
    std::fs::write(to.join("src/main.grz"), format!("{start}{end}")).unwrap();
    for _ in 0..8 {
        let mut child = Command::new(env!("CARGO_BIN_EXE_grizzly"))
            .arg("run")
            .arg(&to)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("grizzly runs");
        let mut input = child.stdin.take().unwrap();
        let typing = std::thread::spawn(move || {
            // The command ends before it takes everything.
            let _ = input.write_all(&[b'x'; 100_000]);
        });
        let out = child.wait_with_output().unwrap();
        typing.join().unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert_eq!(said.matches("one more line\n").count(), 300, "{out:?}");
        assert!(said.contains("trap: bounds at"), "{out:?}");
        assert_eq!(out.status.code(), Some(101));
    }
    let _ = std::fs::remove_dir_all(to);
}
