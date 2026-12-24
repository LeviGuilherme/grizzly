---
plan_id: grizzly_text_promise_and_program_arguments
project: grizzly
title: Text promise and program arguments
version: v0.6.0
status: completed
author: LeviGuilherme
created_at: '2026-12-24T01:20:17'
updated_at: '2026-12-24T03:38:43'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- BUG-040
- BUG-041
- BUG-028
- BUG-030
- BUG-042
- FEAT-101
- BUG-043
- BUG-044
spec_dir: specs/023-text-promise-and-program-arguments
milestones:
- name: Book
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Text
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Empty values
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: The command
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Arguments
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
status_log:
- at: '2026-12-24T01:20:17'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-24T01:30:55'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-24T01:37:49'
  by: LeviGuilherme
  status: in_progress
  note: 'Approved by the owner on 2026-12-24: a str is always valid UTF-8, checked where it is cut, and a constant text cut in the middle of a letter is refused by the compiler'
- at: '2026-12-24T01:45:26'
  by: LeviGuilherme
  note: 'Backlog items added: BUG-043, BUG-044'
- at: '2026-12-24T03:38:34'
  by: LeviGuilherme
  note: Milestone 'Book' completed
- at: '2026-12-24T03:38:40'
  by: LeviGuilherme
  note: Milestone 'Text' completed
- at: '2026-12-24T03:38:41'
  by: LeviGuilherme
  note: Milestone 'Empty values' completed
- at: '2026-12-24T03:38:41'
  by: LeviGuilherme
  note: Milestone 'The command' completed
- at: '2026-12-24T03:38:42'
  by: LeviGuilherme
  note: Milestone 'Arguments' completed
- at: '2026-12-24T03:38:42'
  by: LeviGuilherme
  note: Milestone 'Docs and close' completed
- at: '2026-12-24T03:38:42'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
- at: '2026-12-24T03:38:43'
  by: LeviGuilherme
  status: completed
  note: 'Merged into dev on 2026-12-23 by the owner, with PR #147.'
---

# The promise of text, and the arguments of a program

## Goal and decisions

The first of the five plans of stage 6 of the roadmap (`specs/roteiro.md`), release v0.6.0. The bugs of the release come first, with the feature that depends on them: what a `str` promises about its bytes (BUG-040), no file created empty inside a struct or an array (BUG-028), `grizzly` in a pipe and with an argument that is not UTF-8 (BUG-030, BUG-042), paths with accents on Windows (BUG-041), and the command line arguments as a parameter of `main` (FEAT-101). The book changes first (ADR-0004).

Decisions proposed (research R1 to R8): a `str` is a type apart from `const u8[]`, always valid UTF-8, because the language must serve programs that handle a lot of text in many languages. A cut in the middle of a letter is the trap `utf8` (`E0402` when constant), and bytes become text only through `str.from_utf8`, `str.utf8_prefix` or `t.set_lossy`; `s.fit(n)` cuts by size without stopping. `fs.read_line` gains `fs.Error.NotText`. `{}` is `E0212` for a value that holds a file, except where a type declares `Zero`; `grizzly run` hands over the plain arguments after the file and everything after `--`; a closed pipe ends the command in silence with 141. Two new ADRs: 0037 (a `str` is always valid UTF-8) and 0038 (the arguments of `main` and of `grizzly run`).

The other plans of the stage, in order: closures, iterators and runes; the functions of text; pools, `Drop` and `Linear`; performance.

## Detail

Specification, plan, research and tasks: `specs/023-text-promise-and-program-arguments/`.

## Backlog items

### BUG-043: `try f() else panic(...)` on a function without a value stops at the C compiler
- **Severity**: low
- **Found**: 2026-12-24, v0.5.1, stage 6 plan 1
- **Description**: `try t.set("abc") else panic("full");`, where `set` returns `void!text.Error`, is accepted by the checks and the C compiler then refuses a variable of type `void`. The form with a block, `else { panic("full"); }`, works.

### BUG-044: The variants of `fs.Error` cannot be named
- **Severity**: medium
- **Found**: 2026-12-24, v0.5.1, stage 6 plan 1
- **Description**: `case fs.Error.NotFound:` is E0201 and `fs.Error.NotFound` as a value is E0101, so a program that reads a file cannot tell one error from another; the same names work for the enums of every other module. Chapter 12 prints them, and stage 6 adds `NotText`, which a program must be able to test for.
