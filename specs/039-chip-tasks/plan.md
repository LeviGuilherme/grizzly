# Implementation Plan: Interrupts and tasks on the chip

**Branch**: `feat/039-chip-tasks` | **Date**: 2026-12-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/039-chip-tasks/spec.md`

## Summary

The third of the six plans of stage 8. The tasks, channels and times of stage 7 work on both chips, over a small scheduler of one processor (R5) that a timer and the interrupts call (R1 to R3). A handler of an interrupt is a value given to a group, and the compiler proves that it never waits. Registers get bits with names, buffers are lent to the hardware (R4), and a program says what happens at a trap.

## Technical Context

**Language/Version**: Rust, stable (ADR-0002); generated C11; assembly in the start of each chip

**Primary Dependencies**: none in the crate; the toolchains and emulators of plan 1

**Storage**: N/A

**Testing**: cases in `tests/etapa-8/{pass,trap,fail,build}/` with the directive of the target; the cases of stage 7 on the ESP32-S3; a long run in each emulator (SC-004); the size of the echo by interrupt (SC-003)

**Target Platform**: programs for `esp32s3` and `atmega328p`, built on Linux, macOS and Windows (ADR-0005); `on_trap`, `@packed`, `@align`, `@as` and the order of bytes on the computer too

**Project Type**: compiler

**Performance Goals**: SC-003, SC-005 and SC-006

**Constraints**: one crate, no dependencies, no `unsafe` in the compiler; the C of a program that uses nothing of the plan does not change; tests check codes and lines; the book first

**Scale/Scope**: `parser`, `sigs`, `check`, `borrow`, `changes`, `evaluate`, `absent`, `modules`, `emit`, `stacks`, `boards`, `fmt`, `complete`, `explain`; `src/std/{hardware,task,sync,trap}.grz` and one module for each chip; `src/rt/grz_sched_board.c` and `src/rt/boards/`; Chapters 12, 26, 30, 31 and 33 and Appendices B, C, D and E, with translations

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The scheduler of a chip gives the functions of `grz_sched.h`, so the emitter does not know which one runs. What is of one chip stays in its start and its module. |
| II. Simplicity First | No new word of the language and no new error code: `E0802` to `E0804` are in the book. What needs C waits for plan 4 (R7). |
| III. Architecture Style: pipeline | The proof that a handler does not wait uses the walk over calls that the checks of pools and locks have. No new phase. |
| IV. Development Cycle | The book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | Every check stays on every target. Three systems. |
| Architecture decisions | Follows ADR-0001 to ADR-0070. Adds an ADR for the scheduler of a chip and its interrupts, and one for bits, layout and lent memory. |

## Project Structure

```text
specs/039-chip-tasks/
├── checklists/requirements.md
├── plan.md
├── research.md
├── spec.md
└── tasks.md
```

**Structure Decision**: the existing single crate. One new C file, `src/rt/grz_sched_board.c`, and the modules `src/std/{trap,esp32s3,atmega328p}.grz`.

## Complexity Tracking

A second scheduler, with the interface of the first. One file for both would put threads, stealing and stacks that grow behind conditions in most of its functions (R5). SC-002 holds the two to the same answers.

## Dev Cycle Protocol

### Backlog items and release

FEAT-041, FEAT-060, IMP-045 and BUG-079 close, in release v0.8.0, "Hardware and C". Two items are added, for later: the second processor of the ESP32-S3, and deep sleep.

### Tests (quality-assurance)

- A case for each rule and each refusal, seen failing first; the stories and the edge cases.
- The cases of stage 7 on the ESP32-S3 (SC-002), and the long run (SC-004) in the Boards workflow and in the integration round.
- The C and the time of the suite against `dev` (SC-005).
- **Manual tests**: `heartbeat` typed as a reader, in the Candidate workflow. A real ESP32-S3 only if the owner offers it.

### Documentation (architecture-docs, user-docs)

- The two ADRs; the targets, runtime and compiler pages of `docs/architecture/`; README.
- The book, its three translations, and the paragraphs of the specification.

### CI, release and observability (devops-release)

- No new job. The Boards workflow runs the new cases on the three systems.
- Version impact: minor, inside v0.8.0.

### Security, migration and rollback

- Security: `lend` is `unsafe` and appears in `check --unsafe`. A handler cannot stop the program by waiting.
- Migration: a program with a module named `esp32s3` or `atmega328p`, or a function `on_trap` in the main module, stops compiling or changes. Rollback: revert the merge.

## Milestones

1. **Book**: the rules of the specification in Chapters 12, 26, 30, 31, 33 and the appendices.
2. **Bits and layout**: rules 1 to 8, and 29.
3. **Tasks and time**: rules 11 to 15; `heartbeat` on the ESP32-S3.
4. **Interrupts**: rules 9, 10 and 16 to 21; the echo by interrupt.
5. **Waits and lent memory**: rules 22 to 24.
6. **Traps**: rules 25 to 28.
7. **Docs and close**: editor, translations, specification, ADRs, protocol checks, pull request.
