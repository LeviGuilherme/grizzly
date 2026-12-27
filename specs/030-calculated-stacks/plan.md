# Implementation Plan: Calculated stacks

**Branch**: `levix/project-thread-6ha4k4` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

## Summary

The third of the six plans of stage 7. The compiler adds up the stack of each task from the graph of calls and the report of the C compiler (R1, R2). `grizzly build --stacks` shows it, `task.group_in` packs the stacks of its tasks in an allocator with that size, and `spawn_sized` declares a size, which is also a ceiling (R4). The stacks that grow stay as they are (R3).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11

**Primary Dependencies**: none

**Testing**: cases in `tests/etapa-7/{pass,fail,trap}/`, `tests/tasks/`, the stack used against the calculated one, repeated runs

**Target Platform**: Linux, macOS and Windows, on x86_64 and arm64

**Performance Goals**: SC-003, SC-004 and SC-005

**Constraints**: one crate, no dependencies, no `unsafe`; tests check codes and lines; the book first

**Scale/Scope**: a new module for the graph of the stacks, `check`, `emit`, `driver`, `cache`; `src/std/task.grz`; `src/rt/grz_sched.c`; Chapters 26 and 34 and Appendix C, with translations

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | `group_in` and `spawn_sized` are functions of the library; the compiler gains the calculation. |
| II. Simplicity First | One way to declare a size serves as size and as ceiling. The names, `E0512` and `--stacks` are the ones the book has. |
| III. Architecture Style: pipeline | One new module, in the phase of `changes`, in `tests/architecture.rs`; the driver reads the report. |
| IV. Development Cycle | The proof of the two open points, the book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | A stack that ends is a trap or does not build, never a write in the memory of another. |
| Architecture decisions | Follows ADR-0001 to ADR-0057. Adds one: how a stack is calculated and where the size is used; it amends ADR-0052. |

## Dev Cycle Protocol

- **Backlog items and release**: FEAT-038, IMP-007 and ADJ-003, v0.7.0.
- **Tests**: a `pass/` case per rule and a `fail/` or `trap/` case per refusal, seen failing first. **Manual tests**: none new.
- **Documentation**: the ADR, the compiler and runtime pages, the book and its translations.
- **CI and release**: the check of SC-002 joins the `Tasks` workflow. Version impact: minor, inside v0.7.0.
- **Security, migration and rollback**: nothing existing changes. Rollback: revert the merge.

## Milestones

1. **Proof**: the sum against the stack used, on the five machines, and the change of stack on Windows. If one fails, the plan comes back to the owner before anything else is built.
2. **Book**: rules 1 to 8.
3. **Calculation**: rules 1, 2, 7 and 8.
4. **Stacks from an allocator**: rules 3 to 5.
5. **Declared size**: rule 6.
6. **Docs and close**: memory and speed beside Go, editor, translations, ADR, protocol checks, pull request.
