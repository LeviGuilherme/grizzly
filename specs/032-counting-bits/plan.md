# Implementation Plan: Counting bits

**Branch**: `feat/032-counting-bits` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

## Summary

Three methods join the six bit methods of every integer type: `trailing_zeros`, `leading_zeros` and `count_ones`. They are entries of the table the compiler already has (`BitOp`), with no argument, the type `u32` and a function of the runtime over the builtins of Clang and GCC. After them the map with control bytes is taken up again and measured.

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11

**Primary Dependencies**: none

**Testing**: cases in `tests/etapa-1/{pass,fail}/`, the book's cases, the editor and language-server tests; for the map, its acceptance cases and the Bench workflow on a hosted runner

**Target Platform**: Linux, macOS and Windows, on x86_64 and arm64

**Performance Goals**: SC-002 and SC-003; FR-006 for the map

**Constraints**: one crate, no dependencies, no `unsafe`; tests check codes and lines; the book first

**Scale/Scope**: `src/tast.rs`, `src/check/given.rs`, `src/emit/expressions.rs`, `src/complete.rs`, `src/std/decl/language.grz`, `src/rt/grz_rt.h`; Chapter 4 with translations; later `src/std/map.grz`

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The methods are entries of the table of bit methods; no new construct, word or module. |
| II. Simplicity First | Three names, no argument, no check, one answer for every value. |
| III. Architecture Style: pipeline | No new module; each phase gains one arm for the three methods. |
| IV. Development Cycle | The book, then the cases, then code, by milestone. |
| Product requirements (TECH_SPEC) | No undefined behaviour: the runtime answers zero before the builtin, which has no result for it. |
| Architecture decisions | Follows ADR-0001 to ADR-0059. Adds ADR-0060: the three methods, their result for zero and their type. |

## Dev Cycle Protocol

- **Backlog items and release**: FEAT-119 and IMP-093, v0.7.0.
- **Tests**: a `pass/` case with every width and three `fail/` cases. **Manual tests**: none new.
- **Documentation**: ADR-0060, the runtime page, the README, the book and its translations.
- **CI and release**: no new job. Version impact: minor, inside v0.7.0.
- **Security, migration and rollback**: three new names on integers; no program can have them today, since an unknown method is an error. Rollback: revert the merge.

## Milestones

1. **Counting bits**: rules 1 to 6, from the book to the editor.
2. **Map with control bytes**: the search with `trailing_zeros`, measured in parts against today's map, Blood and Rust; merged only under FR-006.
