# Implementation Plan: The two boards

**Branch**: `feat/037-boards` | **Date**: 2026-12-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/037-boards/spec.md`

## Summary

The first of the six plans of stage 8. A program is compiled for a chip with no operating system and runs in an emulator, from the same command (R1, R4, R7). Registers are described by a struct and reached by a signed address. The compiler learns the size of `usize` of each target, and the runtime loses its need of a C library with files (R11). `uart-driver` runs as Chapter 29 shows, and the Uno gets its two programs in at most 1.3 times the size of C (R6).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002); generated C11; a start in C or assembly for each chip

**Primary Dependencies**: none in the crate; Espressif's Clang 22.1.4 and QEMU 9.2.2, the pinned LLVM 23.1.5, QEMU's `arduino-uno`

**Storage**: N/A

**Testing**: cases in `tests/etapa-8/{pass,trap,fail}/`, with a directive that names the target; the programs of Chapter 29; the size of blink and echo; `tests/toolchain.rs` for the downloads

**Target Platform**: programs for `esp32s3` and `atmega328p`, built on Linux, macOS and Windows (ADR-0005)

**Project Type**: compiler

**Performance Goals**: SC-002 and SC-006

**Constraints**: one crate, no dependencies, no `unsafe` in the compiler; the C for the computer does not change (SC-004); tests check codes and lines; the book first

**Scale/Scope**: `lexer`, `parser`, `types`, `sigs`, `check`, `emit`, `modules`, `project`, `driver`, `stacks`, `toolchain`, `fmt`, `complete`, `explain`; a new `src/target/`; `src/std/hardware.grz`; `src/rt/`; Chapters 4, 29, 30 and 34 and Appendices A, C, D and E, with translations; the editors' grammars

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | What is of one chip is in its target folder: start, memory map, flags, image. The language and the library name no chip. |
| II. Simplicity First | No new error code: `E0305`, `E0801` and `E0802` are in the book, the others exist. No C library is brought for the chips. |
| III. Architecture Style: pipeline | The target is read before the checks and goes with the program through the phases. No new phase. |
| IV. Development Cycle | The book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | Every check stays on every target. Three systems. |
| Architecture decisions | Follows ADR-0001 to ADR-0065. Adds an ADR for the targets, their compilers and emulators, which amends ADR-0007, ADR-0021 and ADR-0063, and one for `unsafe` and registers. |

## Project Structure

```text
specs/037-boards/
├── checklists/requirements.md
├── plan.md
├── research.md
├── spec.md
└── tasks.md
```

**Structure Decision**: the existing single crate. `src/target/` has the description of each target and the writing of the images; `src/rt/boards/` has the start and the memory map of each chip. `grz_rt.h` is divided in checks, for every target, and system, for computers.

## Complexity Tracking

No violation to justify.

## Dev Cycle Protocol

### Backlog items and release

FEAT-040, FEAT-054, IMP-008 and ADJ-015, in release v0.8.0, "Hardware and C". FEAT-041 and IMP-045 begin here and close with plan 3.

### Tests (quality-assurance)

- A case for each rule and each refusal, seen failing first; the stories and the edge cases.
- The suite compiled for the two targets, and run on the emulated ESP32-S3 (SC-003).
- The sizes on the Uno against C, checked in CI (SC-002).
- **Manual tests**: `uart-driver` typed as a reader on the three systems, in the Candidate workflow. A real ESP32-S3 only if the owner offers it.

### Documentation (architecture-docs, user-docs)

- The two ADRs; a page of `docs/architecture/` for the targets; the compiler, runtime and distribution pages; README.
- The book, its three translations, and the paragraphs of the specification.

### CI, release and observability (devops-release)

- A new job on Linux, `boards`, with the toolchain and the emulators in the cache.
- The release packs the toolchain of each chip, with its hash in `SHA256SUMS`. Version impact: minor, inside v0.8.0.
- `grizzly build` says the memory used; `--version --target` names the C compiler.

### Security, migration and rollback

- Security: downloads follow ADR-0063. `--port` is the only way to write to a device. `check --unsafe` shows what each dependency signs.
- Migration: `unsafe` is already a word of the language. A project without `[build]` builds as before. Rollback: revert the merge.

## Milestones

1. **Toolchains**: the compilers and emulators tried on the three systems, R5 confirmed, `grizzly toolchain <target>`.
2. **Book**: rules 1 to 22.
3. **Targets**: rules 1 to 6, and the runtime divided.
4. **Unsafe and registers**: rules 7 to 16.
5. **ESP32-S3**: rules 17 to 22 on it; `uart-driver`.
6. **Arduino Uno**: rules 17 to 22 on it; blink, echo and their size.
7. **Docs and close**: editor, translations, specification, ADRs, protocol checks, pull request.
