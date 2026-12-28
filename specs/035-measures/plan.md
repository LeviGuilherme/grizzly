# Implementation Plan: The measures

**Branch**: `feat/035-measures` | **Date**: 2026-12-28 | **Spec**: [spec.md](spec.md)

## Summary

The last of the six plans of stage 7. A lock that many tasks want goes from twice the time of Go's to about half (R1 to R4), a program with tasks prints faster (R5), the performance suite gets six programs of tasks beside Go's (R6), and the fuzzer writes programs that mix owners and references (R7).

## Technical Context

**Language/Version**: C11 in the runtime, Python 3.12 in the tools, Go for the other side of the measures

**Primary Dependencies**: none in the crate

**Testing**: `tests/tasks/` (the lock under the thread sanitizer, `repeat.py`, `runtime.c`), `tests/schedules.rs`, cases in `tests/etapa-7/`, `bench/test_run.py`, `tests/fuzz/test_fuzz.py`

**Target Platform**: Linux, macOS and Windows

**Performance Goals**: SC-001 to SC-004 and SC-007

**Constraints**: a program that uses no tasks has the same C; the book first

**Scale/Scope**: `src/rt/grz_sched.c`, `src/rt/grz_sched.h`, the printing of `src/rt/grz_rt.h`; `bench/`; `tests/fuzz/`; one sentence of Chapter 26, with translations

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The lock keeps its three words and its two functions; only what happens when it is freed changes. |
| II. Simplicity First | The rule of the lock is Go's, known and measured. The generator needs no model. |
| III. Architecture Style: pipeline | The compiler does not change. |
| IV. Development Cycle | The book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | Nobody waits for ever at a lock; the text of two tasks never mixes. |
| Architecture decisions | Follows ADR-0001 to ADR-0063. Adds ADR-0064, who gets a lock that is freed, which amends ADR-0057. |

## Dev Cycle Protocol

- **Backlog items and release**: IMP-022, IMP-067, IMP-088 and IMP-097, v0.7.0.
- **Tests**: the lock under the thread sanitizer and in chosen orders; each defect of SC-005 put back. **Manual tests**: none.
- **Documentation**: the ADR, the runtime, benchmarks and acceptance pages, `bench/README.md`, `specs/performance-path.md`, the book and its translations.
- **CI and release**: the programs of tasks build and agree in the quick run of the suite; the generator joins the integration round. Version impact: minor, inside v0.7.0.
- **Security, migration and rollback**: no program changes its meaning; the order in which tasks get a lock was never the same between two runs. Rollback: revert the merge.

## Milestones

1. **The lock**: the book and rules 1 to 4.
2. **Printing**: rules 5 and 6.
3. **The programs of tasks**: rules 7 to 10.
4. **The generator**: rules 11 to 14.
5. **Docs and close**: ADR, translations, protocol checks, pull request.
