# Implementation Plan: Shared data

**Branch**: `levix/project-thread-6ha4k4` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

## Summary

The second of the six plans of stage 7. `Atomic` and `Mutex` join `std.sync`, over the scheduler of plan 1 (R1, R2). The compiler finds the order in which the program takes its locks and refuses two opposite ones (R3). A module may have globals of the types made to be shared (R4). `split` gives two tasks one part each of an array (R5).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11

**Primary Dependencies**: none

**Testing**: cases in `tests/etapa-7/{pass,fail,trap}/`, `tests/tasks/runtime.c`, repeated runs, the thread sanitizer

**Target Platform**: Linux, macOS and Windows, on x86_64 and arm64

**Performance Goals**: SC-004 and SC-005

**Constraints**: one crate, no dependencies, no `unsafe`; tests check codes and lines; the book first

**Scale/Scope**: `parser`, `sigs`, `check`, `changes`, a new module for the locks, `borrow`, `emit`, `doc`, `complete`, `uses`, `explain`; `src/std/sync.grz`, a new `src/std/slice.grz`; `src/rt/grz_sched.c`; Chapter 26 and Appendices A, C and D, with translations; the grammars of the editors

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | `Atomic`, `Mutex` and `split` are types and functions of the library; the compiler gains the globals and the order of the locks. |
| II. Simplicity First | The names, the code `E0511` and the traps are the ones the book has. |
| III. Architecture Style: pipeline | One new module, in the phase of `changes`, in `tests/architecture.rs`. |
| IV. Development Cycle | The book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | No data race in a program that compiles, and no two locks in opposite orders. |
| Architecture decisions | Follows ADR-0001 to ADR-0053. Adds one: how a lock is named and its order found. |

## Dev Cycle Protocol

- **Backlog items and release**: FEAT-037 and FEAT-092, v0.7.0.
- **Tests**: a `pass/` case per rule and a `fail/` or `trap/` case per refusal, seen failing first; the new programs join the repeated runs. **Manual tests**: none new.
- **Documentation**: the ADR, the compiler and runtime pages, the book and its translations.
- **CI and release**: no new job. Version impact: minor, inside v0.7.0.
- **Security, migration and rollback**: `@pure` promises more, so a stored function that takes a lock is no longer accepted there; no program can have one today. Rollback: revert the merge.

## Milestones

1. **Book**: rules 1 to 17.
2. **Atomic and globals**: rules 1 to 3, 15 and 16.
3. **Mutex**: rules 4 to 8, in the runtime and the library.
4. **Order of the locks**: rules 9 to 14, and `grizzly doc`.
5. **Split**: rule 17.
6. **Docs and close**: speed beside Go, editor, translations, ADR, protocol checks, pull request.
