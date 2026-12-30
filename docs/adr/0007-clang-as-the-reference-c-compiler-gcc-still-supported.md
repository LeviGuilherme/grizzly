---
id: 7
title: Clang as the reference C compiler, GCC still supported
status: accepted
date: '2026-12-10'
version: null
subsystems: [compiler, runtime, acceptance]
supersedes: []
superseded_by: []
amends: [3]
amended_by: [18, 21, 66]
---

# ADR-0007: Clang as the reference C compiler, GCC still supported

## Context

[ADR-0003](0003-emit-c11-and-rely-on-an-existing-c-compiler.md) makes Grizzly emit C11 for an existing C compiler, but does not say which one the project targets and tests first. The vision names two kinds of target: computers (Linux, macOS, Windows) and microcontrollers, with the ESP32-S3 (Xtensa) and the Arduino Uno (AVR) as examples. One compiler for all of them keeps the flags, the warnings and the behaviour of the runtime the same everywhere, and lets the `grizzly` command install it for the person instead of asking them to find a toolchain per chip.

Today (2026-12): Clang/LLVM generates code for x86, ARM, RISC-V and AVR (an official LLVM target since 2020); the Xtensa back end is upstream but still experimental, and Espressif ships a Clang build for the ESP32 family. GCC is the most mature compiler on microcontrollers (it is what Arduino and ESP-IDF use), but needs a separate cross compiler per chip. `zig cc` brings a C library for every desktop system, but has no C library for AVR and needs a source build for Xtensa.

## Decision

Clang is the reference C compiler. When `CC` is not set, the driver looks for `clang` first, then `cc` and `gcc`. CI runs the suite with Clang on Linux, macOS and Windows, and with GCC on Linux, both with the sanitizers where they exist. GCC stays supported: an accepted program that GCC refuses is a defect, like one that Clang refuses.

Targets other than the host come with a `--target` option (backlog): the command selects Clang with the target's triple and C library (upstream Clang and avr-libc for AVR, Espressif's Clang build for Xtensa while the upstream back end is experimental) and can download them. CI compiles the suite for each microcontroller target without running it.

## Alternatives Considered

- **GCC per target**: the most mature on microcontrollers, but one toolchain per chip, each with its own version and flags, and no single compiler to install.
- **`zig cc`**: one download with a C library for every desktop system, but not usable today for AVR or Xtensa.
- **No reference compiler** (any C11 compiler, as before): leaves the tested combination undefined and the person to find a toolchain for each chip.

## Consequences

The runtime may keep relying on the GCC and Clang builtins (spec 001, D35). Windows CI moves from MinGW GCC to Clang. The ESP32 path depends on Espressif's Clang until upstream Xtensa leaves experimental; this ADR is revisited then. Chips that only have a vendor GCC remain reachable through `CC`.
