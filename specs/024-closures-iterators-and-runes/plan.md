# Implementation Plan: Closures, iterators and runes

**Branch**: `levix/project-thread-ohu5wk` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/024-closures-iterators-and-runes/spec.md`

## Summary

The second of the five plans of stage 6. Functions become values (R1), a closure borrows what it captures (R2, R3) or carries it in a `Closure<F, N>` (R4), interfaces get parameters and methods with a body (R5), and with them come the iterators of Chapter 22 (R6). A text is walked by letters, with the type `rune` (R7). The reading by blocks and the formats complete `hex-dump`, the first program of the stage (R8).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11

**Primary Dependencies**: none

**Storage**: N/A

**Testing**: cases in `tests/etapa-6/{pass,fail,trap}/`, the programs of Chapters 21 and 22, a test of the crate for `rune` over every number, a program of `bench/` for the chain and one for the letters

**Target Platform**: Linux, macOS and Windows (ADR-0005)

**Project Type**: compiler

**Performance Goals**: SC-002, SC-003 and SC-005

**Constraints**: one crate, no dependencies, no `unsafe`; tests check codes and lines, never the text; the book first

**Scale/Scope**: `lexer`, `parser`, `ast`, `types`, `sigs`, `ifaces`, `check`, `borrow`, `bounds`, `emit`, `fmt`, `modules`, `docs`, `uses`, `complete`, `std/iter.grz` and `std/closure.grz` (new), `std/text.grz`, `std/list.grz`, `std/decl/`, `rt/grz_rt.h`, the debugger's scripts, the editors' grammars; Chapters 6, 16, 18, 21 and 22 and Appendices A to F, with translations

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | A closure becomes a function and a struct in `check`, so the later phases learn little. |
| II. Simplicity First | One `fn` type, no new code, and the iterators written in the language itself. |
| III. Architecture Style: pipeline | Each phase does its part; no new phase. |
| IV. Development Cycle | The book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | No undefined behaviour, no hidden memory, three systems. |
| Architecture decisions | Follows ADR-0001 to ADR-0038. Adds ADR-0039 (functions as values and closures), ADR-0040 (interfaces with parameters, methods with a body and iterators) and ADR-0041 (`rune`). |

## Project Structure

### Documentation (this feature)

```text
specs/024-closures-iterators-and-runes/
├── checklists/requirements.md
├── plan.md
├── research.md
├── spec.md
└── tasks.md
```

**Structure Decision**: the existing single crate, with no new module of the compiler and two of the library, `std.iter` and `std.closure`.

## Complexity Tracking

No violation to justify.

## Dev Cycle Protocol

### Backlog items and release

FEAT-031, FEAT-032 and FEAT-096, in release v0.6.0, "Closures and pools".

### Tests (quality-assurance)

- A `pass/` case per rule and a `fail/` case per refusal, seen failing first; the scenarios and the edge cases of the four stories, under the sanitizers on Linux and macOS.
- The programs that keep a closure longer than what it captured are written as an attack on rules 6, 8, 10 and 11, through fields, lists, results, templates and other closures.
- `rune.from`, `runes` and `push` held against Rust's `char` over every number up to U+110000.
- The compiler's fuzzer (`tests/fuzz/`) gains closures and iterators in the programs it writes.
- **Manual tests**: none new.

### Documentation (architecture-docs, user-docs)

- ADR-0039 to ADR-0041; `docs/architecture/compiler.md`, `runtime.md` and `benchmarks.md`; README (closures, iterators, letters); `grizzly help E0215` and `E0216`.
- The book and its three translations.

### CI, release and observability (devops-release)

- No new job. Version impact: minor, inside v0.6.0. The release notes say that `rune` is now a word of the language, so a program cannot use it as a name.

### Security, migration and rollback

- What a file holds is untrusted: `read` never writes past the block. A closure that outlives a variable would be a hole in the promise of the language; the attack cases above are part of the acceptance.
- Migration: only the name `rune`. Rollback: revert the merge.

## Milestones

1. **Book**: rules 1 to 27 in the chapters and appendices.
2. **Functions as values**: the type, the call, tables (rules 1 to 6).
3. **Closures**: the four forms, capture and loans (rules 7 to 9), and the bound by a `fn` type (rule 13).
4. **Closures that are kept**: `Closure<F, N>` (rules 10 to 12).
5. **Interfaces**: parameters, methods with a body, methods with parameters (rules 14 to 16).
6. **Iterators**: `for`, the library, SC-002 (rules 17 to 19).
7. **Runes**: the type, `runes`, `push`, SC-005 (rules 20 to 24).
8. **hex-dump**: `read` and the formats (rules 25 to 27).
9. **Docs and close**: tools and editors, translations, ADRs, measurement, protocol checks, pull request.
