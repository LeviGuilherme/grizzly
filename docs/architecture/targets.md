---
title: Targets
summary: 'What a program is compiled for: the computer, the ESP32-S3 or the ATmega328P, and how a program for a chip is built and run.'
code: [src/target.rs, src/absent.rs, src/boards.rs, src/boards, src/emit/board.rs, src/emit/flash.rs, src/emit/interrupts.rs, src/waits.rs, src/rt/boards, src/rt/grz_board.h, src/rt/grz_board_library.c, src/rt/grz_decimal.h, installer/toolchain/boards]
---

# Targets

What a program is compiled for: the computer, the ESP32-S3 or the ATmega328P, and how a program for a chip is built and run.

## Responsibilities

The differences between the targets, and everything between the C of a program for a chip and its first letter by the serial port: the start, the memory map, the trap, the C compiler and the linker of each chip, the file the board takes, the emulator and the writing to a board. The language and its checks are of the [compiler](compiler.md), the operations that may fail are of the [runtime](runtime.md), and the packing and the download of the toolchains are of the [distribution](distribution.md).

## Structure

```mermaid
flowchart LR
    T[target.rs] --> C[Phases of the compiler]
    C --> E[One unit of C]
    S[rt/boards: start, trap, linker script] --> B
    E --> B[boards.rs: Clang and ld.lld of the chip]
    B --> F[.elf and .bin or .hex]
    F --> Q[emulator.rs: QEMU, or the board with --port]
```

| Part | Role |
| --- | --- |
| `src/target.rs` | The targets, their names and the bits of `usize`; the target of the compilation of a thread, which every phase asks |
| `src/absent.rs` | `E0305`: the names of a program that its target does not have |
| `src/sigs/chips.rs` | The `Chip` of the package that describes the target: that it is there, has the interface of `std.hardware` that the program needs, and does not wait |
| `src/emit/board.rs` | What the C of a chip has besides the modules: its files, `grz_board_main` and, on a chip of 16 bits, the table of the places of the traps, in a section of the `.elf` that does not go to the chip |
| `src/emit/flash.rs` | The constants that stay in the program memory of the Uno: the ones whose every use is a read by position. A use it does not know keeps the constant in the working memory, where all of them are right |
| `src/boards.rs` | The build: compiles, links, adds up the stack of `main`, writes the two files and says the memory used |
| `src/boards/tools.rs` | Where the compiler, the linker, the emulator and the manufacturer's program are |
| `src/boards/image.rs` | Reads the ELF file, of 32 or 64 bits, and writes the image of the ESP32-S3 and the Intel HEX of the Uno |
| `src/boards/emulator.rs` | Runs the program, joins its serial port to the terminal and reads how it ended; `--port` |
| `src/rt/grz_board.h`, `grz_decimal.h` | What stands in place of the C library: the memory functions, the end of a program, and numbers to and from text |
| `src/rt/grz_board_library.c` | What a library for C has in place of the start: the message and the end of a trap, as weak functions that the program may define |
| `src/rt/boards/` | The start, the trap, the serial port and the linker script of each chip; `described.c` and `described_tasks.h` are what a chip of a package has in their place |
| `src/rt/grz_board_text.c`, `grz_board_memory.c`, `grz_irqs.h` | What the chips share: the line of a trap, the memory functions, and the table of handlers |
| `src/std/esp32s3.grz`, `src/std/atmega328p.grz` | The module of each chip, which only a program for it uses: its interrupts, pins and watchdog, and the DMA of the ESP32-S3 |
| `installer/toolchain/boards/` | The toolchains: what is downloaded, trimmed and built ([distribution](distribution.md)) |

## Behavior

- **The target** comes from `--target`, or from `target` or the first of `targets` in `[build]`, or is `host`. `grizzly test` always runs on the computer.
- **Several targets**: `targets` in `[build]` lists the ones of a package; `check --all-targets` runs the phases once for each, and a dependency that lists its own and does not have the one of the program is `E0307`. `std.target` and `std.build` are modules of constants (`src/std/target.grz`, `src/std/build.grz`) that `target.rs` and the command fill in, and an `if` on them leaves the other side out ([ADR-0070](../adr/0070-a-side-that-is-not-kept-is-not-in-the-program-and-a-template.md)).
- **The C of a chip is one unit**, in both kinds of build, with `GRZ_BOARD` defined and, on a chip of 16 bits, `GRZ_SMALL`. `-O1` for the ESP32-S3 in development, `-O2` in a release, and `-Os` always for the Uno.
- **The ESP32-S3** starts from an image that the ROM reads into the fast memory. The start turns the watchdogs off, turns on the unit of `f32`, maps the pages of flash with the code and the constants, and calls `main`. A trap writes its line to serial port 0.
- **The Uno** starts at address 0 with the table of interrupts, copies the constants and the variables, and calls `main`. A trap leaves a number of 16 bits in `grz_board_state`: four bits of kind and twelve of place.
- **The serial port in the emulator** is a second local socket, not the emulator's console, which on Windows loses a letter that comes before the program has read the one before it. Before the emulator is stopped, the socket is read until nothing comes for 40 ms: a connection that closes with letters typed and never read drops what was still on its way.
- **The end of a program**: the emulator is asked through QMP, over a local socket, for `grz_board_state`, which is 0 while the program runs. The Uno writes that number in two steps, so it says in `grz_board_done`, of one byte, how many numbers are whole, and only then is one read. A jump comes before the `sleep` that ends it: QEMU keeps no place at a `sleep`, and runs again what came since the last jump. `grizzly run` then ends with 101, and on the Uno writes the line of the trap from the table of the `.elf`.
- **The stack of `main`** is added up from the C as the one of a task, with the report of the C compiler, and compared with the memory between the variables and the top.
- **Interrupts and tasks**: a program that uses them brings the scheduler of the chips ([runtime](runtime.md), [ADR-0072](../adr/0072-a-chip-has-a-scheduler-of-its-own-and-an-interrupt-is-a-hand.md)). The start of the ESP32-S3 then has a table of vectors in the fast memory, and the one of the Uno calls `grz_vector` from each place of its table, or has the handlers there.
- **Every stack has room for an interrupt**: what the chip keeps, and the deepest handler (`stacks::Sizes`). `grizzly build --stacks` shows the stack of each task.
- **`on_trap`** ([ADR-0074](../adr/0074-a-function-of-the-main-module-runs-after-the-message-of-a-tr.md)): its stack is checked as the one of `main`, whose memory it uses. The number of the trap stays in `grz_board_state`, the end of `on_trap` is in `grz_board_then`, and the emulator waits up to a second for it.
- **A chip that a package describes** (`Target::Described`, rules 30 to 35 of `specs/040-c-both-ways`): `project.rs` reads `[target]`, `deps.rs` finds the target among the dependencies once the graph is there, and the description lives as long as the process, so a `Target` stays a value that is copied. `target::PROCESSORS` lists the processors, each with its triple, the bits of an address and what an interrupt may write in a stack. Nothing else of the compiler knows a chip: its flags, its start and its linker script come from the package, and the library calls `write`, `end` and the functions of the scheduler through one value of `Chip` (`emit/board.rs`). The C goes through the Clang of the computer, or the one of the ESP32-S3 for an Xtensa, and `ld.lld`. The package calls `grz_board_main` and `grz_interrupt`, and the stack that the second returns is the change of task. A name that the linker does not find is told as something the package has to bring. There is no `.bin`: `run` takes the ELF.
- **The suite on a chip**: `GRIZZLY_BOARD_SUITE` and `GRIZZLY_SUITE_TARGET` (`tests/README.md`).

## Interfaces

- Called by: `driver`, for `build` and `run` with a target that is not the computer; `sigs`, `check` and `emit` read `target::current()`.
- Calls: the Clang and the `ld.lld` of the chip, `qemu-system-xtensa` or `qemu-system-avr`, and `esptool` or `avrdude`, as child processes.

## Decisions

- [ADR-0066](../adr/0066-a-program-for-a-chip-is-one-unit-of-c-with-a-start-of-its-ow.md): one unit of C with a start of its own, official compilers, an emulator behind `run`, and a trap that is a number where a text does not fit.
- [ADR-0067](../adr/0067-the-word-unsafe-signs-calls-and-turns-no-check-off-and-a-reg.md): how a program reaches the hardware.
- [ADR-0072](../adr/0072-a-chip-has-a-scheduler-of-its-own-and-an-interrupt-is-a-hand.md): a scheduler for the chips, and interrupts as handlers.
- [ADR-0073](../adr/0073-the-form-of-a-struct-is-written-and-memory-given-to-the-hard.md): the form of a struct, and memory lent to the hardware.
- [ADR-0074](../adr/0074-a-function-of-the-main-module-runs-after-the-message-of-a-tr.md): `on_trap`.
- [ADR-0077](../adr/0077-a-package-becomes-a-library-for-c-that-one-thread-uses-at-a-t.md): a library on a chip.
- [ADR-0078](../adr/0078-a-package-describes-a-chip-and-the-library-asks-it-for-a-few.md): the chips that packages describe.
