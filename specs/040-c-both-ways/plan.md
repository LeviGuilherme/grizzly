# Implementation Plan: C both ways, and chips described by others

**Branch**: `feat/040-c-both-ways` | **Date**: 2026-12-31 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/040-c-both-ways/spec.md`

## Summary

The fourth of the six plans of stage 8. A program calls a library of C by reading its header with the Clang that comes with `grizzly` (R1), and a file beside the header makes the calls safe. A package gives its functions to C as a library and a header (R4). A package can describe a chip that Grizzly does not know (R5).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002); generated C11

**Primary Dependencies**: none in the crate; the pinned Clang, also to read headers

**Storage**: what was read of each header, in the cache of the builds

**Testing**: cases in `tests/etapa-8/{pass,trap,fail,build}/`; a test of `--lib` with C and Python; SQLite, zlib and the headers of ggml, OpenCL and HIP, pinned by hash; QEMU's `lm3s6965evb`

**Target Platform**: Linux, macOS and Windows (ADR-0005), the two chips, and one described by a package

**Project Type**: compiler

**Performance Goals**: SC-003, SC-004 and SC-005

**Constraints**: one crate, no dependencies, no `unsafe` in the compiler; `check` of a program with no `import c` calls no C compiler, as Chapter 34 says; tests check codes and lines; the book first

**Scale/Scope**: a new module `src/cheader/`, `parser`, `modules`, `sigs`, `check`, `borrow`, `emit`, `project`, `target`, `boards`, `cache`, `driver`, `lsp`, `complete`, `explain`; `src/std/{pointer,hardware}.grz`; `src/rt/`; Chapters 30 and 34 and Appendices B to F, with translations

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | What a header has becomes signatures, as a module of Grizzly. The checks after that do not know where a function came from. |
| II. Simplicity First | No parser of C (R1). One new error code, `E0805`, for what does not cross the border. |
| III. Architecture Style: pipeline | Reading a header is a part of loading the modules. No phase after it changes place. |
| IV. Development Cycle | The book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | Every check stays. Three systems. |
| Architecture decisions | Follows ADR-0001 to ADR-0075. Adds an ADR for the border with C, one for libraries, and one for packages of targets. |

## Project Structure

```text
specs/040-c-both-ways/
├── checklists/requirements.md
├── plan.md
├── research.md
├── spec.md
└── tasks.md
```

**Structure Decision**: the existing single crate. New: `src/cheader/`, `src/std/pointer.grz`, `src/library_c.rs` for the static library and its header.

## Complexity Tracking

A second C file for each header imported (R3). Without it, a macro of the header changes the generated C, and a difference between the two declarations is seen by nobody.

## Dev Cycle Protocol

### Backlog items and release

FEAT-042, FEAT-120, IMP-049 and ADJ-020 close, in release v0.8.0, "Hardware and C". One item is added, for later: tasks and several threads in a library.

### Tests (quality-assurance)

- A case for each rule and each refusal, seen failing first; the stories and the edge cases.
- The calculation with ggml (SC-002) and the libraries of the system in the integration round, where the network is allowed; the headers in the suite.
- The cases of stage 7 on the Cortex-M3 (SC-006), in the Boards workflow.
- The C of the suite against `dev` (SC-005), and two programs of calls for SC-004 in the performance suite, against C, C++, Rust and Go here and Blood in the workflow.
- **Manual tests**: the C project with one module replaced (SC-008), in the Candidate workflow.

### Documentation (architecture-docs, user-docs)

- The three ADRs; the compiler, runtime, targets and distribution pages of `docs/architecture/`; README, with the example of ADJ-020.
- The book, its three translations, and the paragraphs of the specification.

### CI, release and observability (devops-release)

- The Boards workflow gains QEMU for ARM. No new job in the CI of a pull request.
- Version impact: minor, inside v0.8.0.

### Security, migration and rollback

- Security: a dependency compiles C and, as a target, runs the program of its `run`. `c_flags` has a list of what is accepted (R7), files stay inside the package, and `check --unsafe` shows the lines of every `.bind.toml`.
- Migration: `std.pointer` is a new module, and `c` after `import` is not a name of a package. Rollback: revert the merge.

## Milestones

1. **Book**: the rules of the specification in Chapters 30 and 34 and the appendices.
2. **Pointers**: rules 1 to 3.
3. **Calling C**: rules 4 to 15.
4. **Descriptions**: rules 16 to 21; SQLite.
5. **Called by C**: rules 22 to 29; Python and the C project.
6. **Chips by others**: rules 30 to 35; the Cortex-M3.
7. **Docs and close**: ggml, OpenCL and HIP, editor, translations, specification, ADRs, protocol checks, pull request.
