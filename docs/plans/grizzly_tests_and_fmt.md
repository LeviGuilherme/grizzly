---
plan_id: grizzly_tests_and_fmt
project: grizzly
title: Tests and fmt
kind: feature
version: v0.3.0
status: completed
author: LeviGuilherme
created_at: '2026-12-15T00:47:30'
updated_at: '2026-12-15T01:08:32'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-018
- FEAT-019
spec_dir: specs/014-tests-and-fmt
milestones:
- name: The book with attributes and assert
  done: true
  done_at: '2026-12-15'
  by: LeviGuilherme
- name: grizzly test
  done: true
  done_at: '2026-12-15'
  by: LeviGuilherme
- name: grizzly fmt
  done: true
  done_at: '2026-12-15'
  by: LeviGuilherme
- name: Docs and editors and manual tests
  done: true
  done_at: '2026-12-15'
  by: LeviGuilherme
status_log:
- at: '2026-12-15T00:47:30'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-15T00:47:35'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-15T00:50:17'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-15; implementation started.
- at: '2026-12-15T00:57:08'
  by: LeviGuilherme
  note: 'Milestone ''The book with attributes and assert'' completed: Attributes, E0217, assert in every function, tests left out of build; suite 331 cases'
- at: '2026-12-15T01:01:09'
  by: LeviGuilherme
  note: 'Milestone ''grizzly test'' completed: Test entry point, runner with filter, --list and --release, sanitizers, suite test/ folder with six cases; suite 338 cases'
- at: '2026-12-15T01:06:38'
  by: LeviGuilherme
  note: 'Milestone ''grizzly fmt'' completed: Comment-keeping lexer mode, src/fmt.rs with unit cases per rule and idempotence, grizzly fmt [--check], corpus test over tests and the book in four languages'
- at: '2026-12-15T01:08:32'
  by: LeviGuilherme
  note: 'Milestone ''Docs and editors and manual tests'' completed: ADR-0023, compiler, runtime and acceptance pages, README, editor sample, MT-RUN-008 and MT-RUN-009; every protocol checker passes'
- at: '2026-12-15T01:08:32'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Tests and fmt

## Goal and decisions

FEAT-018 and FEAT-019, release v0.3.0, the last features of stage 3: `@test`, `@trap(kind)`, `assert` and `grizzly test` for a file or a folder program, and `grizzly fmt` with `--check`. Packages, integration tests in `tests/`, fuzzing, schedules, `--watch` and `@bench` wait for their stages.

Decisions with alternatives are R1 to R9 of `specs/014-tests-and-fmt/plan.md`: one process per test, run in parallel by the driver; the outcome read from the exit code and the trap line; tests left out of the built program; `assert` as a builtin that stops like `panic`; attributes on functions with E0217 for every misuse; `fmt` from the token stream with comments kept and the author's line breaks kept; the style defined by the code of the book and of `tests/`, checked over the whole corpus; a `test/` folder kind in the acceptance suite. A new ADR-0023 records them.

## Detail

Specification, plan with the research decisions, and tasks: `specs/014-tests-and-fmt/`.
