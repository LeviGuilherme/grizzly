# Feature Specification: The two boards

**Feature Branch**: `feat/037-boards`

**Created**: 2026-12-30

**Status**: Approved

**Input**: The first of the six plans of stage 8 of the roadmap (`specs/roteiro.md`), release v0.8.0:

- **FEAT-054**: `--target`, and the C compiler of each target.
- **FEAT-040**: the ESP32-S3 and the Arduino Uno as targets.
- **IMP-008**: positions in the `usize` of the target, and the size of the programs of the Uno.
- **ADJ-015**: how a `u32` converts to a `usize` of 16 bits.
- The part of **FEAT-041** that Chapter 29 uses (`unsafe`, `Reg`, `ReadReg`, `hardware.at`, `@at`) and the part of **IMP-045** that runs `uart-driver` in the emulator. Both items close with plan 3.

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first. Chapter 29 already describes the feature.

## The six plans of the stage

| Plan | What it delivers | Items |
| --- | --- | --- |
| 1. The two boards (this one) | Programs for the ESP32-S3 and the Uno, built and run in an emulator; `unsafe` and registers; `uart-driver` runs | FEAT-040, FEAT-054, IMP-008, ADJ-015 |
| 2. At compile time | `if` with a constant condition, `std.target`, `std.build`, several targets, functions that run at compile time, `assert` of a module, `[options]`, reflection | FEAT-043, and `[options]` of FEAT-044 |
| 3. Interrupts and tasks on the chip | `@as`, `@bits`, `@packed`, `@align`, interrupt handlers, `Critical`, `Loan`, waits with a limit, tasks and time on the boards, target packages by others, `on_trap`; `heartbeat` runs | FEAT-041, FEAT-060, IMP-045 |
| 4. C on both sides | `Ptr`, `import c`, `.bind.toml`, `@export`, `build --lib`, `test --checked`; ggml, the CUDA headers and Python | FEAT-042, IMP-049, ADJ-020 |
| 5. Restrictions and vectors | `forbid`, `@no_traps`, `std.vector`, short floats and small integers, the neural network on the board, `text_parts` | FEAT-044, FEAT-090, FEAT-085, FEAT-086, IMP-051, IMP-104 |
| 6. The site and the documents | The specification of stages 1 to 6, the guide for who comes from C, the page side by side, the site; where the repository lives, decided first | FEAT-108, FEAT-111, FEAT-113, FEAT-115, ADJ-028 |

Each plan writes the specification paragraphs of its own rules. The evaluation of the stage, the integration round and the release candidate come after the sixth (ADR-0022, ADR-0030).

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| `[build] target`, `grizzly build` and `run` for a chip | Ch. 29 | `[build]` is refused as not delivered yet; there is no `--target` |
| `unsafe`, `check --unsafe`, `unsafe = true` in `[package]` | Ch. 29 and 30 | Not in the compiler |
| `Reg<T>`, `ReadReg<T>`, `hardware.at`, `@at` | Ch. 29 | No `std.hardware` |
| A module that does not exist for a target is `E0305` | Ch. 29 and 31 | Every module exists |
| `usize` of 16 bits, trap as a number, constants in program memory | Ch. 30 | The compiler takes `usize` as 64 bits; the runtime needs a C library with files and a system |

Not in this plan: what the table of plans gives to the others. Until plan 3, `std.task`, `std.sync` and `std.time` are refused on a board as not delivered yet.

## Clarifications

### Session 2026-12-30 (confirmed by the owner with the approval of the plan)

- Q: Where do the two target packages come from? → A: they come inside `grizzly`, as the standard library does. Only the C compiler of the chip and the emulator are downloaded, after a question, as `grizzly toolchain` does today. The sentence of Chapter 29 that says the package is downloaded changes. Packages written by others come in plan 3.
- Q: Does `grizzly run` write to a board that is connected? → A: only when its port is named, `--port COM3`; without it, always the emulator. The book says the board goes first when there is one. Naming it avoids writing to the wrong device, and works the same in every machine.
- Q: Which C compiler for the ESP32-S3? → A: Espressif's Clang, trimmed and published with the release as ours is. GCC gives smaller programs (520 bytes against 686 in the test of R2), but would be a second family of compiler to support.
- Q: What does a trap do on the Uno? → A: it stops the chip and leaves its number in memory, with nothing sent by the serial port. In the emulator `grizzly run` reads the number and shows the kind, the file and the line. Sending it would take the serial echo from 1.20 to 1.50 times C.
- Q: The 1.3 times C of IMP-008 is against which C? → A: the same program in C, built by the same Clang with the same flags. The size with `avr-gcc` is reported beside it.
- Q: How does a `u32` become a `usize` on the Uno? → A: it has to be written, `usize(n)`, which is checked. On the ESP32-S3 and on computers it stays implicit, because every `u32` fits (ADJ-015).

### Decided before

- Clang is the reference, and Espressif's build serves the Xtensa (ADR-0007). The supported compiler is the one Grizzly installs (ADR-0021).
- The boards run in an emulator; a real board only when the owner offers it (ADR-0030).
- The Uno is accepted when blink and serial echo are within 1.3 times C (IMP-008).

## The rules

### Targets

1. `target` in `[build]` of `grizzly.toml`, or `--target` in the command, which wins, names `host`, `esp32s3` or `atmega328p`. Another name is `E0306` in the file and a usage error in the command, with the list.
2. `build`, `run`, `check` and `emit-c` take the target. `grizzly test` runs the tests on the computer, and a test that reaches `std.hardware` is `E0305`.
3. `std.hardware` exists only on a target with no operating system. `std.io`, `std.fs`, `std.process` and `mem.heap` exist only on one that has it. Using what does not exist is `E0305`, at the use, with the name of the target.
4. `main` of a target with no operating system never returns: a path that reaches its end is `E0206`. It has no parameters (`E0305`) and gives no error (`E0206`).
5. The size of `usize` is the target's: 16 bits on `atmega328p`, 32 on `esp32s3`. A constant or a length that does not fit is an error at compile time, and the runtime checks positions in that size.
6. A `u32` converts to `usize` without being written only where `usize` has 32 bits or more. Elsewhere it is `E0202`, as every conversion that may lose a value, and the help writes `usize(n)`.

### `unsafe`

7. `unsafe` goes before an expression, as `try` does, and signs the calls of `unsafe` functions in it. Such a call without the word is `E0801`; so is an `unsafe` with nothing to sign.
8. It turns off no check of the language.
9. A function declared `unsafe` asks for the word from who calls it. Its body is checked as any other.
10. A package with `unsafe` in it says `unsafe = true` in `[package]`. Without it, the first `unsafe` is `E0801`, and the help gives the line. A program of one file needs nothing. Chapter 29 gains the line in its `grizzly.toml`.
11. `grizzly check --unsafe` lists every `unsafe` of the program and of its dependencies, by package, with file and line. The library's own are not in the list.

### Registers

12. `Reg<T>` has `read()` and `write(value)`, and `ReadReg<T>` only `read()`, for `T` in `u8`, `u16` and `u32`. Each call is one access of that width, never removed, repeated or put in another order with other accesses.
13. A register has no zero value and is not copied nor moved: a struct with one cannot be made (`E0212`).
14. `@at(offset)` puts a field at that many bytes from the start of the struct. Two fields that share a byte, or an offset that is not a multiple of the field's alignment, are `E0802`. A field without `@at` follows the one before, as in C. `@at` outside a field of a struct is `E0217`.
15. `hardware.at(address)` is `unsafe` and gives a `ref T`, with `T` from the place that receives it.
16. Two calls of `hardware.at` in one program with the same constant address are `E0501`, at the second.

### Building and running

17. `grizzly build` for a board writes the program (`.elf`) and what the board takes (`.bin` for the ESP32-S3, `.hex` for the Uno), and says how much of the program memory and of the working memory it uses. One that does not fit is an error.
18. The stack of `main` is added up as the one of a task (Chapter 26). One that cannot be calculated, or that does not fit in the memory left, is `E0512`.
19. On the ESP32-S3 the code and the constants stay in flash. On the Uno, a constant that is only read by position stays in program memory; one that is given as a slice or a text is also in working memory, and Chapter 30 says so.
20. `grizzly run` opens the emulator, shows what the serial port sends and sends what is typed. `--port` writes to the board at that port, with the manufacturer's program (`esptool`, `avrdude`) found in the `PATH`, and does the same with its serial port.
21. A trap on the ESP32-S3 writes the line of Chapter 4 to serial port 0 and stops. On the Uno it stops with a number, which `grizzly run` turns into the same line in the emulator. In both, `grizzly run` in the emulator ends with code 101.
22. `grizzly toolchain esp32s3` and `grizzly toolchain atmega328p` download what each target needs, with the rules of ADR-0063: asked in a terminal, never in a script, with the hash checked. A missing emulator is an error that says how to get it.

## User Scenarios & Testing

### User Story 1 - The first letter from a chip (Priority: P1)

**Independent Test**: `uart-driver`, whole.

1. **Given** the first `main` of Chapter 29, **When** `grizzly run uart-driver` runs, **Then** the terminal shows `A`.
2. **Given** the echo, **When** `olá` is typed, **Then** `Grizzly pronto` and `olá` are shown.
3. **Given** each program marked "Não compila", **Then** the code and the line are the book's.

### User Story 2 - A program on two kilobytes (Priority: P1)

1. **Given** blink and serial echo for the Uno, **Then** each is at most 1.3 times the size of the same C (IMP-008).
2. **Given** a position past the end in the echo, **Then** the chip stops, and `grizzly run` shows `trap: bounds` with the file and the line.

### User Story 3 - A machine without the compiler of the chip (Priority: P1)

1. **Given** an installation with nothing for the chip, **When** `grizzly run uart-driver` is typed in a terminal and the answer is Enter, **Then** what is missing is downloaded and the program runs. In a script, there is an error with the command to run.

### User Story 4 - Who answers for the addresses (Priority: P2)

1. **Given** `uart-driver`, **Then** `grizzly check --unsafe` lists its three places, and a dependency with an `unsafe` appears with its name.

### Edge Cases

- A register struct with one field far away; `@at(0)` twice; an offset that is not a constant; a register of 16 bits at an odd offset.
- `hardware.at` with an address calculated at run time; two constants with the same value and different names.
- An array of 40,000 bytes on the Uno; a `u32` index; a `for` up to `usize.max`; recursion in `main`.
- `List`, `Text`, `Map` with capacity in the type, arenas and `f32` on both boards.
- A trap before the serial port is set; two traps with the same line in different files.
- The port of `--port` does not exist; the emulator is closed by Ctrl-C.
- The same project built for the computer and for the chip, one after the other: neither uses the other's files.

## Success Criteria

- **SC-001**: `uart-driver` runs in the emulator as the book shows, built on Linux, macOS and Windows.
- **SC-002**: Blink and serial echo for the Uno are within 1.3 times C.
- **SC-003**: Every case of the suite that uses nothing of an operating system compiles for both targets with warnings as errors, and those with an expected output give it on the ESP32-S3 when their text is sent by the serial port.
- **SC-004**: The C of every program for the computer is the same as before.
- **SC-005**: Every rule has a case in `tests/etapa-8/` and a paragraph in `docs/spec/`.
- **SC-006**: What is downloaded for a chip is at most 100 MB, the emulator included.

## Assumptions

- A simulator does not show wrong timing nor a missing watchdog. The report says that no real board ran, unless the owner connects the ESP32-S3.
- Espressif keeps its releases published. Its Clang is also in ours; its emulator is not.
