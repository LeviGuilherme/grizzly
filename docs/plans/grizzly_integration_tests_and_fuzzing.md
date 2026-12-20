---
plan_id: grizzly_integration_tests_and_fuzzing
project: grizzly
title: Integration tests and fuzzing
kind: feature
version: v0.5.0
status: completed
author: LeviGuilherme
created_at: '2026-12-20T20:03:49'
updated_at: '2026-12-20T23:06:57'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-026
- IMP-044
spec_dir: specs/022-integration-tests-and-fuzzing
milestones:
- name: Book
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Integration tests
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Bytes tests
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Fuzzing
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Compiler fuzzing
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
status_log:
- at: '2026-12-20T20:03:49'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-20T20:33:56'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-20 as proposed (R1 to R5); implementation started.
- at: '2026-12-20T20:37:41'
  by: LeviGuilherme
  note: 'Milestone ''Book'' completed: Chapters 20 and 34, Appendices C and D, translations, explanations and the skill references'
- at: '2026-12-20T20:39:43'
  by: LeviGuilherme
  note: 'Milestone ''Integration tests'' completed: tests/ files are modules of their own that import the package by name; E0102 for a name clash; build, run and check do not read tests/'
- at: '2026-12-20T20:41:59'
  by: LeviGuilherme
  note: 'Milestone ''Bytes tests'' completed: @test with (const u8[] data); the empty input and every file of tests/inputs/<test>/ each in its own process; E0217 for other shapes and for @trap'
- at: '2026-12-20T21:13:14'
  by: LeviGuilherme
  note: 'Milestone ''Fuzzing'' completed: rt/grz_fuzz.h and src/fuzz.rs: coverage-guided search on Clang''s trace-pc-guard and trace-cmp, supervision through a mapped file, hangs, reduction, saving; tests/fuzz.rs passes on Linux, macOS and Windows in CI; the book''s example is found and reduced to its three bytes in under a second'
- at: '2026-12-20T21:13:15'
  by: LeviGuilherme
  note: 'Milestone ''Compiler fuzzing'' completed: tests/fuzz/fuzz.py with four oracles, the fourth front of the round with its budget and seed; first runs found BUG-020 and BUG-021, both fixed with cases; a 600 s run (1570 programs, 660 accepted) found no other defect'
- at: '2026-12-20T21:13:15'
  by: LeviGuilherme
  note: 'Milestone ''Docs and close'' completed: ADR-0036; compiler, runtime, tools and acceptance pages; README, AGENTS.md, tests/README.md, MANUAL_TESTS (MT-RUN-015 in the Candidate workflow); constitution regenerated; every checker clean. Items close on merge.'
- at: '2026-12-20T21:13:15'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
- at: '2026-12-20T23:06:57'
  by: LeviGuilherme
  status: completed
  note: PR merged into dev; FEAT-026 and IMP-044 delivered, with BUG-020 and BUG-021 found by the compiler fuzzer and fixed.
---

# Implementation Plan: Integration tests and fuzzing

**Branch**: `feat/022-integration-tests-and-fuzzing` | **Date**: 2026-12-20 | **Spec**: [spec.md](spec.md)

## Summary

The fifth plan of stage 5. `grizzly test` runs the tests of `tests/` (R1), a test may receive bytes (R2), `--fuzz` searches for inputs that break it with a coverage-guided engine in the runtime (R3), and the integration round attacks the compiler with generated and mutated programs (R4).

## Technical Context

**Language/Version**: Rust, stable (ADR-0002), with generated C11; Python 3.12 for the round

**Primary Dependencies**: none (Clang's coverage instrumentation for `--fuzz`)

**Testing**: `tests/etapa-5/test/` cases for integration tests and bytes tests; a Rust test (`tests/fuzz.rs`) that runs `--fuzz --seconds` on a planted three-byte defect and on a clean function; `tests/fuzz/test_fuzz.py` for the compiler fuzzer's oracles on known-bad inputs; the book's Chapter 20 example.

**Target Platform**: Linux, macOS and Windows (ADR-0005); `--fuzz` needs Clang

**Performance Goals**: the planted defect found within 60 s on a CI runner; a bytes test without `--fuzz` costs a common test per input

**Constraints**: one crate, no dependencies, no `unsafe`; tests check codes and lines; the book first

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The engine lives in the runtime, behind one entry point the emitter calls only in the fuzzing build. |
| II. Simplicity First | One test shape for bytes; no new code; the loader's dependency path serves `tests/`. |
| III. Pipeline | `driver` finds `tests/` and the inputs; `sigs` accepts the new test shape; `emit` writes the harness; the runtime runs the search. |
| IV. Development Cycle | Book, then failing cases, then code; the round's findings become bugs with cases. |
| Architecture decisions | Follows ADR-0001 to ADR-0035. Adds ADR-0036: integration tests as dependents, a fuzzing engine of our own on Clang's coverage, and the compiler fuzzer of the round. |

## Milestones

1. **Book**: Chapters 20 and 34, Appendices C and D, translations.
2. **Integration tests**: `tests/` in `grizzly test`, cases.
3. **Bytes tests and saved inputs**: the test shape, the runner, cases.
4. **Fuzzing**: the engine, reduction, `--fuzz`, `--seconds`, `tests/fuzz.rs`, three systems in CI.
5. **Compiler fuzzing**: `tests/fuzz/fuzz.py`, step 3 of the round, a first run with its findings handled.
6. **Docs and close**: ADR-0036, architecture pages (`tools.md`, `runtime.md`), README, `MANUAL_TESTS.md` (MT for `--fuzz`), protocol checks, PR.
