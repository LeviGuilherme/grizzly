# Implementation Plan: The command

**Branch**: `feat/034-the-command` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

## Summary

The fifth of the six plans of stage 7. A program asks the system where its file is (R1, R2). A project says the version of Grizzly it needs (R3). `grizzly` finds GCC when there is no Clang, and downloads its own Clang when asked (R4 to R7).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11

**Primary Dependencies**: none in the crate; the system's `curl` or `wget`, and `tar`, only for the download

**Testing**: cases in `tests/etapa-7/`, `tests/packages.rs`, a local server and a false toolchain for the download, the workflow of the installers

**Target Platform**: Linux, macOS and Windows, on x86_64 and arm64

**Performance Goals**: SC-005

**Constraints**: one crate, no dependencies, no `unsafe`; tests check codes and lines; the book first

**Scale/Scope**: `src/std/decl/process.grz` and `src/rt/grz_rt.h`, `src/project.rs` and `src/deps.rs`, a new `src/toolchain.rs` with the search that is in `src/driver.rs`; Chapters 2, 14, 26 and 34 and Appendix C, with translations

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The search and the download of the C compiler leave the driver for a file of their own. |
| II. Simplicity First | The rule of versions, the archives and the hashes are the ones that exist. One new command. |
| III. Architecture Style: pipeline | No new phase; `toolchain.rs` is part of the command. |
| IV. Development Cycle | The book, then failing cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | A path is a text that lives as long as the program; nothing is downloaded without a yes. |
| Architecture decisions | Follows ADR-0001 to ADR-0062. Adds ADR-0063, the search and the download of the C compiler, which amends ADR-0009 and ADR-0021, and the field `grizzly`, which amends ADR-0031. |

## Dev Cycle Protocol

- **Backlog items and release**: FEAT-102, FEAT-105, IMP-080 and IMP-081, v0.7.0.
- **Tests**: each rule with a case seen failing first. **Manual tests**: the installation without its Clang, on the three systems, run by the Candidate workflow.
- **Documentation**: the ADR, the compiler, runtime and distribution pages, the README, the book and its translations.
- **CI and release**: `grizzly toolchain` joins the workflow of the installers, and a job without `clang` runs the suite with the `gcc` it finds. Version impact: minor, inside v0.7.0.
- **Security, migration and rollback**: a download runs only after a yes or the command, over HTTPS, and is refused without the right hash. A project without the field builds as before. Rollback: revert the merge.

## Milestones

1. **Book**: rules 1 to 18.
2. **The path of the program**: rules 1 to 5.
3. **The version of the project**: rules 6 to 11.
4. **The C compiler**: rules 12 to 18.
5. **Docs and close**: CI, editor, `grizzly help`, translations, ADR, protocol checks, pull request.
