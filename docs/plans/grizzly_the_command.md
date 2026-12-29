---
plan_id: grizzly_the_command
project: grizzly
title: The command
kind: feature
version: v0.7.0
status: completed
author: LeviGuilherme
created_at: '2026-12-27T20:25:45'
updated_at: '2026-12-28T00:19:51'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-102
- FEAT-105
- IMP-080
- IMP-081
spec_dir: specs/034-the-command
milestones:
- name: Book
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
- name: The path of the program
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
- name: The version of the project
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
- name: The C compiler
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
status_log:
- at: '2026-12-27T20:25:45'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-28T00:00:39'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-28
- at: '2026-12-28T00:03:58'
  by: LeviGuilherme
  note: 'Milestone ''Book'' completed: Rules 1 to 18 in Chapters 2, 14, 26 and 34 and Appendix C'
- at: '2026-12-28T00:03:59'
  by: LeviGuilherme
  note: 'Milestone ''The path of the program'' completed: std.process, asked outside a stack that does not grow; tests/place.rs'
- at: '2026-12-28T00:05:46'
  by: LeviGuilherme
  note: 'Milestone ''The version of the project'' completed: E0310, before any other error of the file'
- at: '2026-12-28T00:13:08'
  by: LeviGuilherme
  note: 'Milestone ''The C compiler'' completed: gcc and cc last, grizzly toolchain and the question in the terminal; suite on a machine with only GCC'
- at: '2026-12-28T00:19:51'
  by: LeviGuilherme
  note: 'Milestone ''Docs and close'' completed: Translations, ADR-0063, architecture, CI and the installers'' workflow'
- at: '2026-12-28T00:19:51'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
- at: '2026-12-28T00:19:51'
  by: LeviGuilherme
  status: completed
  note: Status completed -> completed
---

The complete detail lives in `specs/034-the-command/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The fifth of the six plans of stage 7 (v0.7.0): a program knows where its file is, a project says the version of Grizzly it needs, and the command always finds or offers a C compiler.

- `process.executable()` asks the system once and keeps the answer, with no allocator.
- `grizzly = "0.7"` in `[package]`; another version stops with one error, `E0310`. `grizzly new` writes the field.
- `gcc` and `cc` are the last compilers tried, with a warning. `grizzly toolchain` downloads the Clang of the version, and a build without a compiler offers it in a terminal.

## Detail

Five milestones: the book, the path of the program, the version of the project, the C compiler, and the documents.
