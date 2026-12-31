---
id: 78
title: A package describes a chip, and the library asks it for a few functions
status: accepted
date: '2026-12-31'
version: v0.8.0
subsystems: [compiler, runtime, targets]
supersedes: []
superseded_by: []
amends: [66, 72]
amended_by: []
---

# ADR-0078: A package describes a chip, and the library asks it for a few functions

## Context

The two chips of ADR-0066 are inside the compiler: their flags, their start, their scheduler. Chapter 30 promises that anyone adds a chip with a package, and the compiler cannot know every chip.

## Decision

- **A dependency with `[target]` is a target**, by its name. Its project file has the processor, the flags, the C files of the start, the linker script and the program that runs the result.
- **The library asks for a struct `Chip`** with interfaces of `std.hardware`: `Chip` (`write`, `end`) for every program, `Scheduler` (`now`, `alarm`, `rest`, `stack`, `turn`) for one with tasks or time, `Interrupts` (`listen`, `mute`) for one with handlers. A program that needs one the package does not have is `E0305`. The functions are called with the interrupts off, and never wait (`E0803`).
- **An interrupt gives its stack and receives one.** The vectors of the package keep the registers on the stack that was running and call `grz_interrupt(number, stack)`; the stack it returns may be of another task. The change of task is never written in the library.
- **The processor is one of a list** (`arm32`, `arm64`, `riscv32`, `riscv64`, `x64`, `xtensa`), since the size of an address and what an interrupt takes of a stack are of the processor. A chip with addresses of 16 bits is not described by a package: its messages, its constants and its stacks are of the compiler.
- **The two chips of the compiler stay as they are.** The part of the runtime that is the same for all is in files of its own.

## Alternatives Considered

- **A plugin or a file of rules for the compiler**: a second language to describe what an interface and a linker script already say.
- **The change of task in the library, by processor**: how the registers are kept depends on the unit of floating point, on the modes of the processor and on the controller of interrupts, which are of the chip.
- **The library brings the 64-bit division and `f64` of every processor**: a compiler library for each one. The package brings the few functions that its programs need, and the build names the one that is missing.

## Consequences

`tests/chips` has two packages, for an ARM Cortex-M3 and for a RISC-V of 64 bits, and the suite runs on both in QEMU with no name of theirs in the compiler. A dependency that is a target runs a program of its own at `grizzly run`, as any package whose C is compiled already could at the first run. `grizzly toolchain` and `--port` stay for the chips that come with `grizzly`.
