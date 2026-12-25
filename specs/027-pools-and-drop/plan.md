# Implementation Plan: Pools, `Drop` and `Linear`

**Branch**: `levix/project-thread-ohu5wk` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/027-pools-and-drop/spec.md`

## Summary

The last of the five plans of stage 6. A type of the program says what happens when a value ends (R4) or that it cannot be forgotten (R5). A pool keeps values that point to one another by handles (R1, R2), in a module, growing or inside a struct (R6). The compiler knows which pools each function changes (R3). What was left for the release is closed: BUG-058, BUG-059 and the three programs behind Rust (R7).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11

**Primary Dependencies**: none

**Storage**: N/A

**Testing**: cases in `tests/etapa-6/{pass,fail}/`, `task-graph` as a program of the suite, generated programs that count each `drop`, a new program in `bench/`

**Target Platform**: Linux, macOS and Windows (ADR-0005), and the boards of the book, which have only pools of fixed capacity

**Project Type**: compiler

**Performance Goals**: SC-002 to SC-005

**Constraints**: one crate, no dependencies, no `unsafe`; tests check codes and lines, never the text; the book first

**Scale/Scope**: `lexer`, `parser`, `sigs`, `check`, `ifaces`, `borrow`, `bounds`, `emit`, `modules`, `doc`, `lsp`, `complete`, a new module for what functions change, `std/pool.grz`, `rt/grz_rt.h`; Chapters 18, 23, 24, 26 and 33 and Appendices A, C, D and E, with translations; the grammars of the editors

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | `Drop` enters by the door the resources of the library use; `Linear` reads the graph `borrow` has. |
| II. Simplicity First | The words and the codes are the ones the book has. No new error code. |
| III. Architecture Style: pipeline | One new phase between `check` and `borrow`, with its place in `tests/architecture.rs`. |
| IV. Development Cycle | The book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | No hidden memory; every handle is checked or proven; three systems. |
| Architecture decisions | Follows ADR-0001 to ADR-0046. Adds ADR-0047 (pools and what a function changes) and ADR-0048 (`Drop`, `Linear` and the empty place). |

## Project Structure

```text
specs/027-pools-and-drop/
├── checklists/requirements.md
├── plan.md
├── research.md
├── spec.md
└── tasks.md
```

**Structure Decision**: the existing single crate, with one new module of the compiler, `src/changes.rs`, and one of the library, `std/pool.grz`.

## Complexity Tracking

No violation to justify.

## Dev Cycle Protocol

### Backlog items and release

FEAT-033, FEAT-034, ADJ-002, IMP-006, IMP-075, IMP-076, BUG-058, BUG-059, BUG-060, BUG-061, BUG-062 and BUG-063, in release v0.6.0, "Closures and pools".

### Tests (quality-assurance)

- A `pass/` case per rule and a `fail/` case per refusal, seen failing first; the four stories and the edge cases, under the sanitizers on Linux and macOS.
- Generated programs with moves, `take`, loops and early exits, which count each `drop`.
- The compiler's fuzzer gains pools, `Drop` and `Linear`.
- **Manual tests**: none new.

### Documentation (architecture-docs, user-docs)

- ADR-0047 and ADR-0048; a page of `docs/architecture/` where one is missing; README.
- The book and its three translations.

### CI, release and observability (devops-release)

- No new job. Version impact: minor, inside v0.6.0.

### Security, migration and rollback

- A handle that is no longer good stops the program and never reads the value of another.
- Migration: `pool` is already a word of the language. A type that declared `Linear`, accepted and not checked until now, starts to be checked. Rollback: revert the merge.

## Milestones

1. **Book**: rules 1 to 28 in the chapters and appendices.
2. **Left over**: BUG-058 and BUG-059. BUG-060 and BUG-061, found while writing `Drop`, come with it, and BUG-062, found while writing `Linear`. BUG-063 was found while writing the pools of a struct.
3. **Drop**: rules 16 to 19 and 21.
4. **Linear**: rules 22 to 28.
5. **Module pools**: rules 1 to 7 and 20, `task-graph`.
6. **What a function changes**: rules 12 to 15, `@pure` and `@changes`.
7. **Growing pools and pools in a struct**: rules 8 to 11.
8. **Speed**: IMP-075, IMP-076, the program of `bench/`, SC-002 to SC-005.
9. **Docs and close**: editor, translations, ADRs, protocol checks, pull request.
