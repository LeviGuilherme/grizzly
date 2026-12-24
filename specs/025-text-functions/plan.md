# Implementation Plan: Text functions

**Branch**: `levix/project-thread-ohu5wk` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/025-text-functions/spec.md`

## Summary

The third of the five plans of stage 6. Two texts are compared and ordered (R2). A text is searched (R1), trimmed, changed (R4) and walked by words, parts and lines, with functions written in the library (R3). A letter says what it is, by tables that enter only the programs that ask (R5). A copy with one check serves them all (R6).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11

**Primary Dependencies**: none in the compiler; `unicodedata2` only in the tool that generates the table of digits

**Storage**: N/A

**Testing**: cases in `tests/etapa-6/{pass,fail}/`, a test of the crate over every code point, a comparison of each function with Rust over generated texts, a new program in `bench/`

**Target Platform**: Linux, macOS and Windows (ADR-0005), and the boards of the book

**Project Type**: compiler

**Performance Goals**: SC-002 to SC-006

**Constraints**: one crate, no dependencies, no `unsafe`; tests check codes and lines, never the text; the book first

**Scale/Scope**: `check`, `ifaces`, `emit`, `borrow`, `modules`, `complete`, `lsp`, `std/text.grz`, `std/mem.grz`, `std/list.grz`, two modules of the library (the walks and the letters), `std/decl/`, `rt/grz_rt.h`; Chapters 6, 15, 16, 22 and 33 and Appendices B and F, with translations

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The functions are library code over a few operations; the compiler learns one table of names. |
| II. Simplicity First | No new type, code or word of the language. |
| III. Architecture Style: pipeline | No new phase. |
| IV. Development Cycle | The book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | No hidden memory, linear time for any input, three systems. |
| Architecture decisions | Follows ADR-0001 to ADR-0042. Adds ADR-0043 (searching and comparing texts) and ADR-0044 (the tables of Unicode). |

## Project Structure

### Documentation (this feature)

```text
specs/025-text-functions/
├── checklists/requirements.md
├── plan.md
├── research.md
├── spec.md
└── tasks.md
```

**Structure Decision**: the existing single crate, with no new module of the compiler and two of the library.

## Complexity Tracking

No violation to justify.

## Dev Cycle Protocol

### Backlog items and release

BUG-056, FEAT-093, FEAT-095, FEAT-097, FEAT-098, FEAT-099, FEAT-100, IMP-033 and IMP-053, in release v0.6.0, "Closures and pools".

### Tests (quality-assurance)

- A `pass/` case per rule and a `fail/` case per refusal, seen failing first; the scenarios and the edge cases of the four stories, under the sanitizers on Linux and macOS.
- Every function against the one of Rust, over generated texts of few letters, where the matches are many, and of many languages.
- `is_letter` and the others against `char`, over every code point.
- The compiler's fuzzer gains the new functions.
- **Manual tests**: none new.

### Documentation (architecture-docs, user-docs)

- ADR-0043 and ADR-0044; `docs/architecture/compiler.md`, `runtime.md` and `benchmarks.md`; README.
- The book and its three translations.

### CI, release and observability (devops-release)

- No new job. Version impact: minor, inside v0.6.0.

### Security, migration and rollback

- The texts come from outside: no function stops the program because of what they hold, and none takes more than linear time.
- Migration: none; only programs that were refused change. Rollback: revert the merge.

## Milestones

1. **Book**: rules 1 to 24 in the chapters and appendices.
2. **Comparing**: `==`, the order, `Eq`, `Ord` and `Hash` (rules 1 to 4).
3. **Searching**: the search of the runtime and the functions over it (rules 5 to 8), SC-002 and SC-003.
4. **Spaces and case**: `mem.copy`, `trim`, the ASCII case (rules 9 to 12).
5. **Replacing**: rules 13 to 15.
6. **Walking**: `words`, `split` and `lines` (rules 16 to 19).
7. **Letters**: the tables and the ten functions (rules 20 to 22), SC-005.
8. **Docs and close**: editor, translations, ADRs, the program of `bench/`, protocol checks, pull request.
