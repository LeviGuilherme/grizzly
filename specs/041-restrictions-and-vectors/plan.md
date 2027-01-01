# Implementation Plan: Restrictions and vectors

**Branch**: `feat/041-restrictions-and-vectors` | **Date**: 2026-12-31 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/041-restrictions-and-vectors/spec.md`

## Summary

The fifth of the six plans of stage 8. A package, or one function, promises what it does not do, and the compiler holds it to that. The library gains vectors (R1), a product that uses the instructions of the ESP32-S3 (R4) and types for quantized data. A small neural network runs on the chip.

## Technical Context

**Language/Version**: Rust, stable (ADR-0002); generated C11

**Primary Dependencies**: none in the crate

**Storage**: N/A

**Testing**: cases in `tests/etapa-8/{pass,trap,fail,build}/`, on the computer and on the four chips; the 65,536 values of each short float against the C compiler; the network against the same in C

**Target Platform**: Linux, macOS and Windows (ADR-0005), and the chips

**Project Type**: compiler and library

**Performance Goals**: SC-001 to SC-005 and SC-007

**Constraints**: one crate, no dependencies, no `unsafe` in the compiler; tests check codes and lines; the book first; no check is dropped

**Scale/Scope**: `project`, `sigs`, `check`, `depth`, `traps`, `bounds`, `emit`, `driver`, `complete`, `explain`, `doc`; `src/std/{vector,quant,text}.grz`; `src/rt/`; Chapters 18, 30 and 34 and Appendices A, C, D and F, with translations

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The restrictions read what the phases already know: the calls of `depth`, and the places of `check --traps`. |
| II. Simplicity First | No new basic type and no new keyword. Vectors are a struct of the library (R1). |
| III. Architecture Style: pipeline | `trap` is checked after the emission, from the C, as `check --traps` is. No phase changes place. |
| IV. Development Cycle | The book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | Every check stays. Three systems. |
| Architecture decisions | Follows ADR-0001 to ADR-0078. Adds one for the restrictions, and one for vectors, the same digits and `--cpu`. |

## Project Structure

```text
specs/041-restrictions-and-vectors/
├── checklists/requirements.md
├── plan.md
├── research.md
├── spec.md
└── tasks.md
```

**Structure Decision**: the existing single crate. New: `src/restrict.rs`, `src/std/vector.grz` and `src/std/quant.grz`.

## Complexity Tracking

Nothing to justify.

## Dev Cycle Protocol

### Backlog items and release

FEAT-044, FEAT-090, FEAT-085, FEAT-086, IMP-051, IMP-104 and BUG-088 close, in release v0.8.0, "Hardware and C". One item is added, for later: masks, division and vectors of the length of the processor.

### Tests (quality-assurance)

- A case for each rule and each refusal, seen failing first; the stories and the edge cases.
- The C of the suite against `dev` (SC-007).
- Three programs more in the performance suite: the products of `f32` and of `i8`, and the checked sum of `i32`, against C, C++, Rust, Go and Blood, with time, size and peak memory.
- **Manual tests**: the network in the emulator of the ESP32-S3, in the Candidate workflow.

### Documentation (architecture-docs, user-docs)

- The two ADRs; the compiler, runtime and targets pages of `docs/architecture/`; README.
- The book, its three translations, and the paragraphs of the specification.

### CI, release and observability (devops-release)

- The network runs in the Boards workflow. No new job in the CI of a pull request.
- Version impact: minor, inside v0.8.0.

### Security, migration and rollback

- Security: `--cpu` accepts a name of letters, digits, `-`, `_` and `.`, so it never becomes another option of the C compiler.
- Migration: rule 18 may change the last digit of an `f32` or `f64` on arm64 and on the ESP32-S3. `std.vector` and `std.quant` are new modules. Rollback: revert the merge.

## Milestones

1. **Book**: the rules of the specification in Chapters 18, 30 and 34 and the appendices.
2. **Small forms**: rules 19, 20 and 27; `text_parts`.
3. **Restrictions**: rules 1 to 12.
4. **Vectors**: rules 13 to 18, 25 and 26.
5. **Quantized data**: rules 21 to 24.
6. **The network**: the instructions of the ESP32-S3, and the network on it.
7. **Docs and close**: performance, editor, translations, specification, ADRs, protocol checks, pull request.
