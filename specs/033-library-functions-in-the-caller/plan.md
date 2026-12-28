# Implementation Plan: Library functions in the caller

**Branch**: `feat/033-library-functions-in-the-caller` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

## Summary

The standard library marks a function with `@inline`; `sigs` records it in the function, the emission writes `GRZ_INLINE` before its C type, and the runtime defines it as the instruction of Clang and GCC in the build of a release. The lookups of the map with an allocator are the first marked. Measured on a hosted runner.

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11

**Primary Dependencies**: none

**Testing**: a `fail/` case, the acceptance suite of the maps, the Bench workflow on a hosted runner

**Target Platform**: Linux, macOS and Windows, on x86_64 and arm64

**Performance Goals**: SC-001 and SC-002

**Constraints**: one crate, no dependencies, no `unsafe`; tests check codes and lines; the language does not change

**Scale/Scope**: `src/sigs/` (the record of a function and the check of the attribute), `src/emit/header.rs`, `src/rt/grz_rt.h`, `src/std/map.grz`

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | One more attribute of the library, beside the four it has; nothing for a program to learn. |
| II. Simplicity First | A flag in the record of a function and a macro of the runtime. |
| III. Architecture Style: pipeline | No new module; `sigs` reads the mark and `emit` writes it. |
| IV. Development Cycle | Measured before it was written, the case first, then code. |
| Product requirements (TECH_SPEC) | Every check stays: the function placed in the caller is the same function. |
| Architecture decisions | Follows ADR-0001 to ADR-0060. Adds ADR-0061: how the library asks for a function in its caller. |

## Dev Cycle Protocol

- **Backlog items and release**: IMP-093, then IMP-094; v0.7.0.
- **Tests**: a `fail/` case for rule 3; the maps' cases for rule 1. **Manual tests**: none new.
- **Documentation**: ADR-0061, the compiler and runtime pages.
- **CI and release**: no new job. Version impact: none on the language.
- **Security, migration and rollback**: none; rollback is reverting the merge.

## Milestones

1. **Map lookups**: the mark, the emission, the lookups of the map, the measurement.
2. **Text appends**: the fast path of appending to a text with the same mark (IMP-094), in its own pull request.
