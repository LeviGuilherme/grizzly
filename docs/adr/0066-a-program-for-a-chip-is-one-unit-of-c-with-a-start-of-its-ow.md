---
id: 66
title: A program for a chip is one unit of C with a start of its own, from an official Clang and no SDK
status: accepted
date: '2026-12-30'
version: v0.8.0
subsystems: [compiler, runtime, distribution, acceptance]
supersedes: []
superseded_by: []
amends: [7, 21, 63]
amended_by: [72, 74, 78]
---

# ADR-0066: A program for a chip is one unit of C with a start of its own, from an official Clang and no SDK

## Context

Stage 8 takes Grizzly to two chips with no operating system: the ESP32-S3 (Xtensa, 512 KB of memory) and the ATmega328P of the Arduino Uno (AVR, 2 KB). [ADR-0007](0007-clang-as-the-reference-c-compiler-gcc-still-supported.md) already names both, and [ADR-0021](0021-the-clang-of-the-installation-is-the-only-supported-c-compil.md) supports only the Clang of the installation. LLVM knows the AVR; the Xtensa back end that makes programs for the ESP32-S3 is in the Clang that Espressif publishes. The usual way to either chip is the SDK of its manufacturer, which brings its own compiler, C library, build system and hundreds of megabytes.

What was measured is in `specs/037-boards/research.md`: an image with one header and a start of a few registers is accepted by the ROM of the ESP32-S3, and the echo for the Uno runs with a start in assembly and no `avr-libc`.

## Decision

- **A target is a value the phases ask** (`src/target.rs`): the size of `usize`, whether there is an operating system. The language is the same in the three; what a target does not have is `E0305` where it is used, and the error says why.
- **The C of a board is one unit**, with `-ffreestanding` and no C library. The runtime header is divided: the checks are in every program, and the part with files, console and heap only on the computer. The start, the linker script and the trap of each chip are files of Grizzly (`src/rt/boards/`), under the licence of the runtime.
- **The compilers are official builds, trimmed**: Espressif's Clang for the ESP32-S3, and the pinned LLVM of [ADR-0021](0021-the-clang-of-the-installation-is-the-only-supported-c-compil.md) for the Uno, which only needs the operations the chip has no instruction for. LLVM's Clang for Windows has no AVR in the build Grizzly installs, so one with only that back end is built from the pinned sources. `grizzly toolchain <chip>` downloads them with the rules of [ADR-0063](0063-the-command-finds-or-downloads-its-c-compiler-and-a-package.md), and a build in a terminal offers it.
- **`grizzly run` opens an emulator**, Espressif's QEMU or the common one, and reads the end of the program from the memory of the chip through QEMU's protocol. `--port` is the only way to write to a device, with the manufacturer's program.
- **On a chip of 16 bits a trap is a number**, with its kind and its place; the table of places stays in the `.elf`, outside the chip. On the ESP32-S3 it is the line of every other target, by the serial port.
- **On the Uno a constant read only by position stays in program memory**, found over the whole program (`src/emit/flash.rs`). A slice is one address and cannot say in which memory it is, so a constant given as one is copied at the start.
- **The stack of `main` is added up** as the one of a task ([ADR-0058](0058-the-stack-of-a-task-is-added-up-from-the-c-and-only-a-group.md)), and one that has no size, or does not fit in what the variables leave, stops the build.

## Alternatives Considered

- **ESP-IDF and `avr-gcc`**: what the manufacturers support, and a second and a third build system, compiler and C library to install, pin and explain. Drivers of the manufacturer are for the stage's plan of C both ways.
- **GCC for the AVR**: up to 60 bytes smaller in the programs measured, and a compiler whose warnings, flags and builtins the runtime does not follow ([ADR-0021](0021-the-clang-of-the-installation-is-the-only-supported-c-compil.md)).
- **Two kinds of slice on the Uno**, one for each memory: every signature of the library would exist twice.
- **The text of a trap on the Uno**: 1.5 times the C in the echo, over the limit of 1.3.
- **The size of the stack left to the program**: on a chip nothing stops a stack that grows over the variables.

## Consequences

Blink is 206 bytes against 202 of the same C, and the echo 398 against 360; `tests/boards.rs` holds both under 1.3. The programs of the suite that the chip can hold give the same output in the emulator of the ESP32-S3 as on the computer, and compile for the Uno. The C for the computer did not change. The Boards workflow runs all of it on Linux, macOS and Windows. The emulators are not the chips: a cache that the emulator does not model, and `--port`, were not tried on a board. Each release publishes six more archives, at most 99 MB each.
