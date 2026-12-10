---
plan_id: compiler-core
project: grizzly
title: Compiler core
kind: feature
version: v0.1.0
status: completed
author: LeviGuilherme
created_at: '2026-12-10T19:21:36'
updated_at: '2026-12-10T19:49:40'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-001
- FEAT-002
- FEAT-003
- FEAT-004
- FEAT-005
- FEAT-006
- FEAT-007
spec_dir: specs/001-nucleo
milestones:
- name: Setup
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
- name: Foundational
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
- name: Compile and run
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
- name: Clear errors
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
- name: Compound data
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
- name: Several modules
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
- name: Debug in the source
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
- name: The book as the test
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
- name: Polish
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
status_log:
- at: '2026-12-10T19:21:36'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-10T19:22:31'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-10T19:43:28'
  by: LeviGuilherme
  note: Milestone 'Foundational' completed
- at: '2026-12-10T19:43:30'
  by: LeviGuilherme
  note: Milestone 'Compile and run' completed
- at: '2026-12-10T19:43:31'
  by: LeviGuilherme
  note: Milestone 'Clear errors' completed
- at: '2026-12-10T19:43:33'
  by: LeviGuilherme
  note: Milestone 'Compound data' completed
- at: '2026-12-10T19:43:34'
  by: LeviGuilherme
  note: Milestone 'Several modules' completed
- at: '2026-12-10T19:49:35'
  by: LeviGuilherme
  note: Milestone 'Setup' completed
- at: '2026-12-10T19:49:37'
  by: LeviGuilherme
  note: Milestone 'Debug in the source' completed
- at: '2026-12-10T19:49:39'
  by: LeviGuilherme
  note: Milestone 'The book as the test' completed
- at: '2026-12-10T19:49:40'
  by: LeviGuilherme
  note: Milestone 'Polish' completed
- at: '2026-12-10T19:49:40'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Compiler core

## Goal and decisions

Deliver `v0.1.0`: the stage 1 compiler of the roadmap. A person writes Grizzly programs with primitive types, structs, fixed arrays, functions, control flow and modules, compiles them to C11 on Linux, macOS or Windows, and `hello-world` and `hailstone` run as the book shows. The detail is in the spec folder `specs/001-nucleo` (spec, plan and tasks), which this plan envelops.

Decisions taken in discovery (recorded as D27 to D31 in the spec):

- Windows is supported from this release, with the C compiler from `CC` or the `PATH` (ADR-0005).
- `std.io` gets `io.ask_<T>` for integer types, because the book's `hailstone` reads numbers (FR-072).
- Format texts accept field paths such as `{item.name}` (FR-073).
- When input ends before `io.ask_<T>` reads a number, the program stops with a new trap kind, `input` (FR-074), as the author decided.

## Design

Pipeline style (ADR-0001), as in `specs/001-nucleo/plan.md`: reading, signatures, bodies and emission as separate phases with explicit types between them, a driver that runs them, and the C runtime `grz_rt.h` embedded in the binary. Diagnostics are values collected per phase; nothing panics on user input.

## Affected surfaces and files

New: `Cargo.toml`, `src/`, `tests/suite.rs`, `tests/book/`, `docs/tools/extract_cases.py`, `.github/workflows/ci.yml`. Changed: `tests/README.md` (the `stdin` directive), new cases in `tests/etapa-1/`. The existing 38 cases are not changed.

## Tests

The acceptance suite (`tests/etapa-1/`, 38 cases plus the new ones) and the cases extracted from Chapters 1 to 4, run by `cargo test`, once with `-Wall -Wextra -Werror` and once with sanitizers on Linux and macOS. Unit tests per module. Manual: a `gdb` breakpoint on a Grizzly line (SC-004), recorded in the manual test suite.

## Documentation

The compiler and runtime pages in `docs/architecture/` are checked against the code at the end. The README gets an "Install and run" section for the compiler.

## CI, release and observability

A new `ci.yml` workflow: `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test` on Ubuntu, macOS and Windows, plus the extractor check. Version `0.1.0` in `Cargo.toml` (`devops.version_files`). The release candidate `v0.1.0-rc.1` is tagged on `dev` when the plan is done.

## Security, migration and rollback

No secrets, no data, no network. Rollback is reverting the merge on `dev`.

## Execution steps and milestones

The phases of `specs/001-nucleo/tasks.md`, in order, with tests first.
