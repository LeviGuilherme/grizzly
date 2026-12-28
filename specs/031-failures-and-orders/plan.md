# Implementation Plan: Failures and orders

**Branch**: `feat/031-failures-and-orders` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

## Summary

The fourth of the six plans of stage 7. A trap in a supervised group ends one task and drops what it owned (R1, R2). A part of the program that is stuck is found while the rest works (R3). `grizzly test --schedules` runs the tests of tasks in many orders over a virtual clock, and `--seed` repeats one (R4).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11

**Primary Dependencies**: none

**Testing**: cases in `tests/etapa-7/{pass,fail,trap,test}/`, `tests/tasks/`, a trap at each check of each program of tasks, repeated runs

**Target Platform**: Linux, macOS and Windows, on x86_64 and arm64

**Performance Goals**: SC-004

**Constraints**: one crate, no dependencies, no `unsafe`; tests check codes and lines; the book first

**Scale/Scope**: `emit` (the list of the values alive), `check`, `driver` (the options of `test`), `src/std/task.grz`, `src/rt/grz_sched.c`; Chapters 26, 27 and 34 and the appendices, with translations

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | `supervised` and `failed` are functions of the library; the compiler gains the list of what is alive. |
| II. Simplicity First | One mechanism ends a failed task, on every system. The names and options are the ones the book has. |
| III. Architecture Style: pipeline | No new phase. |
| IV. Development Cycle | The proof of the open points, the book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | A defect stays a trap; what is isolated shares nothing. |
| Architecture decisions | Follows ADR-0001 to ADR-0058. Adds one: how a task that failed ends, and how an order is chosen; it amends ADR-0052. |

## Dev Cycle Protocol

- **Backlog items and release**: FEAT-039 and FEAT-109, v0.7.0.
- **Tests**: a `pass/` case per rule and a `fail/`, `trap/` or `test/` case per refusal, seen failing first. **Manual tests**: none new.
- **Documentation**: the ADR, the compiler, runtime and tools pages, the book and its translations.
- **CI and release**: the traps at each check (SC-002) join the `Tasks` workflow. Version impact: minor, inside v0.7.0.
- **Security, migration and rollback**: nothing existing changes. Rollback: revert the merge.

## Milestones

1. **Proof**: the cost and the completeness of the list of values alive, and the holder of each end. If one fails, the plan comes back to the owner before anything else is built.
2. **Book**: rules 1 to 14.
3. **Supervised groups**: rules 1 to 8.
4. **Deadlock in part**: rules 9 and 10.
5. **Chosen orders**: rules 11 to 14.
6. **Docs and close**: the traps at each check in the CI, editor, translations, ADR, protocol checks, pull request.
