# Implementation Plan: Performance against Rust

**Branch**: `levix/project-thread-ohu5wk` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/026-performance/spec.md`

## Summary

Six causes explain the eight programs in which Rust is ahead, and each one was tried by hand before this plan (research.md). The compiler passes the line of a library trap as a parameter (R1), checks the sums of a loop once for each block of turns (R2) and writes a chain of iterators as one loop (R3). The library takes a key out of a map without moving the others (R4), protects it from keys chosen by an attacker (R7) and writes numbers and copies texts by blocks (R5). The alignment of loops is decided at the end (R6).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11

**Primary Dependencies**: none

**Storage**: N/A

**Testing**: cases in `tests/etapa-6/{pass,fail}/`, the whole acceptance suite, the compiler's fuzzer against the build of `dev`, `bench/`

**Target Platform**: Linux, macOS and Windows (ADR-0005), and the boards of the book

**Project Type**: compiler

**Performance Goals**: SC-001 to SC-005

**Constraints**: one crate, no dependencies, no `unsafe`; no check is dropped (ADR-0022); existing tests do not change

**Scale/Scope**: `check`, `emit`, `bounds`, `driver`, `std/map.grz`, `std/text.grz`, `std/mem.grz`, `rt/grz_rt.h`

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | Each cause is one change, in the place it belongs, measured alone. |
| II. Simplicity First | Nothing new in the language. Only shapes that programs write every day are treated. |
| III. Architecture Style: pipeline | The proofs stay in `bounds`, the shapes of the C in `emit`. |
| IV. Development Cycle | Cases of the edges first, then code, by milestone. |
| Product requirements (TECH_SPEC) | The same behaviour on the three systems, checks always on. |
| Architecture decisions | Follows ADR-0001 to ADR-0042. Adds ADR-0043 (the sums of a loop check their room once for a block of turns) and ADR-0044 (a map keeps the place of a key that left). |

## Project Structure

### Documentation (this feature)

```text
specs/026-performance/
├── checklists/requirements.md
├── plan.md
├── research.md
├── spec.md
└── tasks.md
```

**Structure Decision**: the existing single crate, with no new phase.

## Complexity Tracking

No violation to justify.

## Dev Cycle Protocol

### Backlog items and release

BUG-049, BUG-057, IMP-036, IMP-037, IMP-053, IMP-063, IMP-066, IMP-068, IMP-069, IMP-070, IMP-071, IMP-072, IMP-073 and IMP-074, in release v0.6.0, "Closures and pools". IMP-053 leaves the plan of the text functions, which comes next.

### Tests (quality-assurance)

- The edges of each rule, with the line of the trap, under the sanitizers on Linux and macOS.
- The fuzzer runs each program with the compiler of `dev` and with this one, and compares the output and the traps.
- The map against a simple list of pairs, with thousands of random operations.
- **Manual tests**: none new.

### Documentation (architecture-docs, user-docs)

- ADR-0043 and ADR-0044; `docs/architecture/compiler.md`, `runtime.md` and `benchmarks.md`.
- The book: `hash()` in Chapter 18 and the keys from outside in Chapter 16, with their translations.

### CI, release and observability (devops-release)

- No new job. Version impact: minor, inside v0.6.0.

### Security, migration and rollback

- No check is lost, and a map resists chosen keys. Migration: a program that kept the number of `hash()` from one run to another has to stop; the release notes say so. Rollback: each milestone is its own commit and can be reverted alone.

## Milestones

1. **Numbers and texts**: R5.
2. **Library traps**: R1.
3. **Map**: R4 and R7, SC-003.
4. **Sums and positions**: R2.
5. **Chains**: R3.
6. **Alignment**: R6, and BUG-049.
7. **Docs and close**: measures of SC-001 to SC-005, ADRs, protocol checks, pull request.
