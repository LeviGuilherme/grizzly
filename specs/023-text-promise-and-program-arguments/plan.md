# Implementation Plan: The promise of text, and the arguments of a program

**Branch**: `levix/project-thread-ohu5wk` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/023-text-promise-and-program-arguments/spec.md`

## Summary

The first of the five plans of stage 6. A `str` becomes a type of its own, always valid UTF-8, with the functions to make one from bytes and to cut one by size (R1, R2), and the readings of a line keep the promise (R2a); a value that holds a file is no longer created empty (R3); `main` receives the arguments (R4), which `grizzly run` hands over (R5); and the command stops panicking on a closed pipe and on an argument that is not UTF-8 (R5, R6), while files with accents open on Windows (R7).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11

**Primary Dependencies**: none; on Windows, functions of the system the runtime declares itself

**Storage**: N/A

**Testing**: cases in `tests/etapa-6/{pass,fail}/`; a directive `// args:` in `tests/suite.rs`; `tests/args.rs` and `tests/pipe.rs` for what the suite cannot express (`grizzly run`, bytes that are not UTF-8, a reader that goes away); the examples of the book

**Target Platform**: Linux, macOS and Windows (ADR-0005)

**Project Type**: compiler

**Performance Goals**: no program of `bench/` more than 3% slower than in `dev` (SC-005)

**Constraints**: one crate, no dependencies, no `unsafe`; tests check codes and lines, never the text; the book first

**Scale/Scope**: `types`, `sigs`, `check`, `borrow`, `bounds`, `ifaces`, `emit`, `traps`, `lsp`, `main.rs`, `bin/grz.rs`, `driver`, `watch`, `fuzz`, `manage`, a new `out`, `std/text.grz`, `std/decl/`, `rt/grz_rt.h`; Chapters 5, 6, 8, 12, 16, 20, 21 and 34 and Appendices B, C and F, with translations

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | Writing to the terminal gets one place (`out`); the split at `--` happens once, before any option is read. |
| II. Simplicity First | One new type, one code and one trap, each for a rule of the book. The functions share one walk. A program without arguments pays nothing for them. |
| III. Architecture Style: pipeline | `sigs` checks the form of `main`, `check` the empty values, `emit` writes the entry point, the runtime talks to the system. |
| IV. Development Cycle | Bugs first; the book, then failing cases, then code; one regression case per bug. |
| Product requirements (TECH_SPEC) | No undefined behaviour from any bytes; three systems. |
| Architecture decisions | Follows ADR-0001 to ADR-0036. Adds ADR-0037 (a `str` is always valid UTF-8) and ADR-0038 (the arguments of `main` and of `grizzly run`). |

## Project Structure

### Documentation (this feature)

```text
specs/023-text-promise-and-program-arguments/
├── checklists/requirements.md
├── plan.md
├── research.md
├── spec.md
└── tasks.md
```

### Source Code (repository root)

```text
src/main.rs, src/bin/grz.rs, src/driver.rs, src/watch.rs   # the arguments of the command
src/out.rs                                                 # standard output and error of the command
src/sigs.rs, src/check.rs, src/emit.rs                     # main, empty values, the entry point
src/types.rs, src/borrow.rs, src/bounds.rs, src/traps.rs   # the type `str` and the trap `utf8`
src/std/text.grz, src/std/decl/                            # from_utf8, utf8_prefix, set_lossy, fit, NotText
src/rt/grz_rt.h                                            # the check of a cut and of a line, grz_args, paths on Windows
tests/etapa-6/, tests/args.rs, tests/pipe.rs, tests/suite.rs
docs/src/ and docs/po/                                     # the book and its translations
```

**Structure Decision**: the existing single crate, with one new module, `out`.

## Complexity Tracking

No violation to justify.

## Dev Cycle Protocol

### Backlog items and release

BUG-040, BUG-041, BUG-028, BUG-030, BUG-042 and FEAT-101, in release v0.6.0, "Closures and pools".

### Tests (quality-assurance)

- **Text**: a `pass/`, a `fail/` or a `trap/` case for each of rules 1 to 9, and `from_utf8` held against Rust's `str::from_utf8` over every sequence of one to three bytes and the boundaries of four, in a test of the crate.
- **Regression**: one case per bug, seen failing first; the one of BUG-041 on Windows in CI.
- **Acceptance**: the scenarios of the four stories, under the sanitizers on Linux and macOS.
- **Performance**: the C of `bench/` compared with `dev`, and the table of `bench/run.py` in the pull request.
- **Manual tests**: none new; the Candidate workflow gains the arguments and the accented path with the installed candidate.

### Documentation (architecture-docs, user-docs)

- ADR-0037 and ADR-0038; `docs/architecture/compiler.md` (the entry point, `out`), `runtime.md` (`grz_args`, lines, paths) and `acceptance.md` (`// args:`); `tests/README.md`.
- README: the arguments in the example of use. `grizzly help run`.
- The book: Chapters 5, 6, 8, 12, 16, 20, 21 and 34 and Appendices B, C and F, with the three translations.

### CI, release and observability (devops-release)

- No new job. Version impact: minor, inside v0.6.0. The release notes list what stops compiling: a `str` made from bytes, `{}` for a type that holds a file, and a `switch` over `fs.Error` without the new case.

### Security, migration and rollback

- An argument is untrusted input: its length and count are whatever the system gives, and the runtime computes the sizes of its blocks with an overflow check.
- Migration: a `str` made from bytes calls `str.from_utf8`, or the variable becomes a `const u8[]`; `E0202` names both. A program that created a file empty gives it a value, uses `fs.File?`, or declares `Zero`.
- Rollback: revert the merge.

## Milestones

1. **Book**: the rules in the chapters and appendices above.
2. **Text**: the type, the cut, the functions, the lines, and the measurement (BUG-040).
3. **Empty values**: `E0212` (BUG-028).
4. **The command**: `out`, the arguments it reads (BUG-030, BUG-042).
5. **Arguments**: `main`, the runtime, `grizzly run`, the paths on Windows (FEAT-101, BUG-041).
6. **Docs and close**: translations, ADRs, architecture pages, README, protocol checks, pull request.
