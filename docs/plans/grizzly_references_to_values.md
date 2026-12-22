---
plan_id: grizzly_references_to_values
project: grizzly
title: References to one value, and a faster Map
kind: feature
version: v0.5.0
status: completed
author: LeviGuilherme
created_at: '2026-12-20T18:08:24'
updated_at: '2026-12-20T20:01:46'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-089
- IMP-052
spec_dir: specs/021-references-to-values
milestones:
- name: Book
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: References
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Map
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
status_log:
- at: '2026-12-20T18:08:24'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-20T18:13:06'
  by: LeviGuilherme
  status: in_progress
  note: 'Approved by the owner on 2026-12-20 with the proposed answers: find and edit, a reference local bound once, results and locals only, no new List methods, pools in stage 6, backward-shift remove with one hash per put and a one-step integer hash, no new codes; gate 3 reports installer/toolchain/llvm.env as before (accepted); implementation started.'
- at: '2026-12-20T18:20:47'
  by: LeviGuilherme
  note: 'Milestone ''Book'' completed: Chapters 6, 10, 16, 24 and Appendix E; translations; Tree-sitter grammar'
- at: '2026-12-20T18:36:17'
  by: LeviGuilherme
  note: 'Milestone ''References'' completed: Ty::Ref, ref_value in check, loans of reference locals in borrow, pointers in C; 32 new cases and a debugger test'
- at: '2026-12-20T18:36:17'
  by: LeviGuilherme
  note: 'Milestone ''Map'' completed: find and edit on both forms; backward-shift remove; one hash per put; grz_hash_int; map_lookup 0.407 s to 0.252 s (1.79x to 1.11x C)'
- at: '2026-12-20T20:01:45'
  by: LeviGuilherme
  note: 'Milestone ''Docs and close'' completed: ADR-0035, architecture pages, README, protocol checks; merged into dev'
- at: '2026-12-20T20:01:45'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
- at: '2026-12-20T20:01:46'
  by: LeviGuilherme
  status: completed
  note: Status completed -> completed
---

# Implementation Plan: References to one value, and a faster Map

**Branch**: `feat/021-references-to-values` | **Date**: 2026-12-20 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/021-references-to-values/spec.md`

## Summary

This is the fourth plan of stage 5. A function can return `const ref T` or `ref T`, a local can hold one, and `const ref? T` and `ref? T` are the optional forms. The rules are the nine of the spec. `Map` gains `find` and `edit`, and its `remove`, `put` and integer hash get faster.

- **The type** (R1): `Ty::Ref`, parsed for results and locals, refused elsewhere.
- **Origins** (R2): the borrow phase treats a reference local as a slice variable of one element.
- **C** (R3): a pointer, null for `none`.
- **Map** (R4, R5): `find` and `edit`; `remove` without rebuilding the table; one hash per `put`; a one-step integer hash.

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11

**Primary Dependencies**: none

**Storage**: N/A

**Testing**:
- `cargo test` with the sanitizers.
- `pass/` and `fail/` cases for every rule and every adversarial case in `tests/etapa-5/`.
- The book's new examples, extracted into `tests/book/`.
- `tests/debugger.rs` for a reference's value.
- `bench/run.py --only map_lookup` against `dev`.

**Target Platform**: Linux, macOS and Windows (ADR-0005)

**Project Type**: compiler

**Performance Goals**: `map_lookup` at most 1.25 times C. Every other program of `bench/` is unchanged against `dev`.

**Constraints**:
- One crate, no dependencies, no `unsafe`.
- Tests check the code and line, never the text.
- The book comes first.
- No check is dropped.

**Scale/Scope**:
- Code: `ast`, `parser`, `types`, `sigs`, `check`, `tast`, `borrow`, `emit`, `fmt`, `std/map.grz` and the runtime's hash.
- Book: Chapters 6, 10, 16 and 24, and Appendix E.
- Tools: the Tree-sitter grammar and the skill (generated).

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | One new type case with three fields. The borrow phase reuses its loans, and the map changes inside `std/map.grz` and the hash of integers. |
| II. Simplicity First | No new operator, no new analysis and no new code. A reference is bound once. |
| III. Architecture Style: pipeline | Each phase does its part: `parser` reads, `sigs` and `check` type and refuse, `borrow` follows origins, `emit` writes pointers. No new module. |
| IV. Development Cycle | The rules are written as a numbered list, then in the book, then as failing cases, and only then as code. Each adversarial case runs under the sanitizers. |
| Product requirements (TECH_SPEC) | Memory safety without a collector, C as the output, and three systems. |
| Architecture decisions | Follows ADR-0001 to ADR-0034. Adds ADR-0035: references to one value as results and locals, bound once, with the origin rules of slices, and the optional form `ref? T`. |

Re-checked after the design: no violation.

## Project Structure

### Documentation (this feature)

```text
specs/021-references-to-values/
├── plan.md
├── research.md
├── spec.md
└── tasks.md
```

### Source Code (repository root)

```text
src/ast.rs, src/parser.rs, src/fmt.rs     # the forms of rule 1
src/types.rs, src/sigs.rs, src/check.rs   # Ty::Ref, where it may appear, reading through it
src/borrow.rs                             # origins of reference locals and results
src/emit.rs                               # pointers
src/std/map.grz, src/rt/grz_rt.h          # find, edit, remove, put, the integer hash
editors/tree-sitter/grammar.js            # `ref?`
tests/etapa-5/{pass,fail,run}/            # the rules and the adversarial cases
```

**Structure Decision**: the existing single crate, with no new module.

## Complexity Tracking

No violation to justify.

## Dev Cycle Protocol

### Backlog items and release

FEAT-089 and IMP-052, in release v0.5.0, "Packages and tools". The book writes the pools' `find` and `edit` now, and stage 6 builds them (v0.6.0).

### Tests (quality-assurance)

- **Acceptance**:
  - One `pass/` and one `fail/` case for each of the nine rules.
  - The adversarial cases of the spec, under the sanitizers.
  - The new examples of the book.
  - A map case that removes and puts across a wrapped cluster.
- **Integration**: the debugger shows the value a reference names.
- **Performance**: `map_lookup` against `dev` and C, and the whole suite of `bench/` against `dev`.
- **Manual tests**: none new. A program decides everything this plan changes.

### Documentation (architecture-docs, user-docs)

- ADR-0035, plus `docs/architecture/compiler.md` (the type, the borrow phase, the C) and `runtime.md` (the integer hash).
- The README's feature list.
- The book: Chapters 6, 10, 16 and 24, and Appendix E, with translations. The skill is generated again.

### CI, release and observability (devops-release)

- No new job. The suite, the book's checks and the Tree-sitter job cover the change.
- Version impact: minor, inside v0.5.0.

### Security, migration and rollback

- This is a memory-safety feature. Every rule has an adversarial case, and the analysis is the one already used for slices.
- No migration: no program changes meaning. `get` stays.
- Rollback: revert the merge.

## Milestones

1. **Book**: the rules in Chapters 6 and 10, the map in Chapter 16, the pools in Chapter 24 and the grammar.
2. **References**: the type, the checks, the origins, the C, and the cases of the rules and the adversarial cases.
3. **Map**: `find` and `edit`, then `remove`, `put` and the integer hash, with the measurement.
4. **Docs and close**: the tools, ADR-0035, the architecture pages, the README and the protocol checks.
