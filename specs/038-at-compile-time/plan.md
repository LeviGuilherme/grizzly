# Implementation Plan: At compile time

**Branch**: `feat/038-at-compile-time` | **Date**: 2026-12-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/038-at-compile-time/spec.md`

## Summary

The second of the six plans of stage 8. The compiler keeps one side of an `if` whose condition it knows, so one package serves several targets and has options. It runs ordinary functions to compute constants, with an evaluator over the typed tree (R1, R2), in the rounds that templates already use (R3). In a template it writes a `for` over the fields of a type once for each field.

## Technical Context

**Language/Version**: Rust, stable (ADR-0002); generated C11

**Primary Dependencies**: none

**Storage**: N/A

**Testing**: cases in `tests/etapa-8/{pass,trap,fail,build}/`; the programs of Chapters 31 and 32; a test that runs each function in the compiler and in the program and compares (SC-002); the fuzzer of `tests/fuzz/`

**Target Platform**: Linux, macOS and Windows (ADR-0005), and programs for `esp32s3` and `atmega328p`

**Project Type**: compiler

**Performance Goals**: SC-003 and SC-004

**Constraints**: one crate, no dependencies, no `unsafe` in the compiler; the C of a program that uses nothing of the plan does not change (SC-003); tests check codes and lines; the book first

**Scale/Scope**: `ast`, `parser`, `modules`, `project`, `target`, `sigs`, `check`, `borrow`, `emit`, `driver`, `cache`, `fmt`, `complete`, `lsp`, `explain`; a new `src/evaluate.rs`; `src/std/{target,build,types}.grz`; Chapters 12, 30 to 34 and Appendices A, C, D and E, with translations; the editors' grammars

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The evaluator is one module that receives the typed tree and gives a value or a reason. It knows no file, driver or C. |
| II. Simplicity First | No new syntax except `assert` outside functions, two attributes and the names that the book has. `E0901` to `E0904` are in the book. |
| III. Architecture Style: pipeline | The evaluator is in the phase of the bodies and reads only its tree. The rounds exist already. |
| IV. Development Cycle | The book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | Every check stays, at both times. Three systems and three targets. |
| Architecture decisions | Follows ADR-0001 to ADR-0067. Adds an ADR for the evaluator and what it refuses, and one for the sides left out, options and reflection. |

## Project Structure

```text
specs/038-at-compile-time/
├── checklists/requirements.md
├── plan.md
├── research.md
├── spec.md
└── tasks.md
```

**Structure Decision**: the existing single crate, with one new module, `src/evaluate.rs` (and a folder of the same name if it grows).

## Complexity Tracking

No violation to justify. The evaluator is a second meaning of the operations, which SC-002 watches; the alternatives of R1 cost more.

## Dev Cycle Protocol

### Backlog items and release

FEAT-043 closes, in release v0.8.0, "Hardware and C". FEAT-044 begins with `[options]` and closes with plan 5.

### Tests (quality-assurance)

- A case for each rule and each refusal, seen failing first; the stories and the edge cases.
- The comparison of the two times, over the suite and the fuzzer (SC-002), also in the integration round of the stage.
- The time of compilation against `dev`, and the C of the suite against `dev` (SC-003).
- **Manual tests**: none new; the programs of the chapters are in the suite.

### Documentation (architecture-docs, user-docs)

- The two ADRs, the compiler page of `docs/architecture/`, README.
- The book, its three translations, and the paragraphs of the specification.

### CI, release and observability (devops-release)

- No new job. The Boards workflow runs the new cases on the chips.
- Version impact: minor, inside v0.8.0.

### Security, migration and rollback

- Security: a function of a dependency that runs in the compiler reaches nothing of the machine, and has a limit of work.
- Migration: a side of an `if` with a constant condition is no longer checked, so a mistake there may pass where it did not before. No program that compiles stops compiling, except one with a module named `options`. Rollback: revert the merge.

## Milestones

1. **Book**: the rules of the specification in Chapters 12, 30 to 34 and the appendices.
2. **Conditions**: rules 1 to 5.
3. **Targets and options**: rules 6 to 11.
4. **Evaluator**: rules 12 to 17, with the comparison of SC-002.
5. **Assertions and sizes**: rules 18 and 19.
6. **Reflection**: rules 20 to 25.
7. **Docs and close**: editor, translations, specification, ADRs, protocol checks, pull request.
