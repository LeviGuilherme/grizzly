# Implementation Plan: Tasks and channels

**Branch**: `levix/project-thread-6ha4k4` | **Date**: 2026-12-26 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/028-tasks-and-channels/spec.md`

## Summary

The first of the six plans of stage 7. Functions run at the same time in tasks, which belong to a group that has to be joined, over a few threads of the system (R1 to R4). Values pass between them by channels, `select` waits for several things, and a program that can only wait stops with `deadlock` (R7, R8). The rules of the references, which exist, refuse the data races (R5). Before that, the three largest files of the compiler are split (IMP-055).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11 and a few lines of assembly in the runtime

**Primary Dependencies**: none; the threads of the system (`pthread`, and the ones of Windows)

**Storage**: N/A

**Testing**: cases in `tests/etapa-7/{pass,fail}/`, `sensor-pipeline` and `counter-server` as programs of the suite, the runtime under the thread sanitizer, repeated runs

**Target Platform**: Linux, macOS and Windows (ADR-0005), on x86_64 and arm64 where Grizzly is published

**Project Type**: compiler

**Performance Goals**: SC-004 to SC-006

**Constraints**: one crate, no dependencies, no `unsafe` in the compiler; tests check codes and lines, never the text; the book first

**Scale/Scope**: `parser`, `sigs`, `check`, `changes`, `borrow`, `emit`, `modules`, `fmt`, `complete`, `lsp`, `explain`; `src/std/task.grz`, `sync.grz` and `time.grz`; `src/rt/grz_sched.h`; Chapters 25 to 28 and Appendices A, C and E, with translations; the grammars of the editors

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | Groups and channels are types of the library; the compiler gains `select` and one rule about allocators. |
| II. Simplicity First | The words, codes and traps are the ones the book has. No new error code. |
| III. Architecture Style: pipeline | No new phase. The split keeps the table of `tests/architecture.rs`. |
| IV. Development Cycle | The book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | No data race in a program that compiles; no hidden cost in a program with no task; three systems. |
| Architecture decisions | Follows ADR-0001 to ADR-0048. Adds ADR-0052 (the scheduler, its threads and stacks, as `specs/performance-path.md` A4 asks) and ADR-0053 (channels, `select` and what crosses between tasks). |

## Project Structure

```text
specs/028-tasks-and-channels/
├── checklists/requirements.md
├── plan.md
├── research.md
├── spec.md
└── tasks.md
```

**Structure Decision**: the existing single crate. `src/check/`, `src/sigs/` and `src/emit/` take the parts of their files; three modules of the library and one header of the runtime are new.

## Complexity Tracking

No violation to justify.

## Dev Cycle Protocol

### Backlog items and release

FEAT-035, FEAT-036 and IMP-055, in release v0.7.0, "Tasks". The trap `deadlock` of FEAT-038 begins here; the item closes with plan 3.

### Tests (quality-assurance)

- A `pass/` case per rule and a `fail/` case per refusal, seen failing first; the four stories and the edge cases, under the sanitizers.
- The runtime under the thread sanitizer, and each program of tasks run 1,000 times (SC-002, SC-003): a new job in CI, on Linux.
- **Manual tests**: none new.

### Documentation (architecture-docs, user-docs)

- ADR-0052 and ADR-0053; the runtime and compiler pages of `docs/architecture/`; README.
- The book and its three translations.

### CI, release and observability (devops-release)

- One new job, the thread sanitizer. Version impact: minor, inside v0.7.0.
- `deadlock` lists who waits for what; the debuggers show the function of each task.

### Security, migration and rollback

- Security: a stack that ends is a trap, and never the memory of a neighbour.
- Migration: `select` is already a word of the language. Rollback: revert the merge.

## Milestones

1. **Split**: IMP-055, in a pull request of its own, with the same C for every case.
2. **Book**: rules 1 to 25 in the chapters and appendices.
3. **Runtime**: the change of tasks tried on the three systems, then threads, queues, stacks and time (R1 to R4, R6).
4. **Groups**: rules 1 to 13 and 25.
5. **What crosses**: rules 14 to 18.
6. **Channels**: rules 19 to 22.
7. **Select and deadlock**: rules 23 and 24, `sensor-pipeline` and `counter-server`.
8. **Speed**: SC-004 to SC-006.
9. **Docs and close**: editor, translations, ADRs, protocol checks, pull request.
