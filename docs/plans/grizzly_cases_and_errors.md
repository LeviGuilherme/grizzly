---
plan_id: grizzly_cases_and_errors
project: grizzly
title: Cases and errors
kind: feature
version: v0.3.0
status: completed
author: LeviGuilherme
created_at: '2026-12-13T23:29:15'
updated_at: '2026-12-14T22:34:35'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-014
- FEAT-015
- FEAT-016
- FEAT-017
spec_dir: specs/009-cases-and-errors
milestones:
- name: Enums and switch
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
- name: Optionals
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
- name: Error unions
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
- name: defer checked and panic
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
- name: Contracts and ranged types
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
- name: Book editors and docs
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
status_log:
- at: '2026-12-13T23:29:15'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-13T23:59:06'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-14T00:03:19'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-13, with the three readings of the book in research.md (fs.write keeps trap io, fs.Error variants, contracts checked at the call site); implementation started.
- at: '2026-12-14T01:19:54'
  by: LeviGuilherme
  note: 'Milestone ''Enums and switch'' completed: Enums, switch with patterns, is; E0601 and E0603'
- at: '2026-12-14T01:19:54'
  by: LeviGuilherme
  note: 'Milestone ''Optionals'' completed: T?, none, is some, else value and block, E0602; else emitted directly, lower.rs comes with error unions'
- at: '2026-12-14T02:05:16'
  by: LeviGuilherme
  note: 'Milestone ''Error unions'' completed: T!E, try, try else, ok and err patterns, the wrap into a carrying variant, the error path, fs.Error (ADR-0015, ADR-0016); checked comes along for the config-reader'
- at: '2026-12-14T05:12:28'
  by: LeviGuilherme
  note: 'Milestone ''defer checked and panic'' completed: defer interleaved with cleanups at every exit, panic and grz_panic, conversions inside checked; etapa-3 p09-p11, t01-t02, f20-f24; Chapter 12 cases up to Contratos'
- at: '2026-12-14T22:15:18'
  by: LeviGuilherme
  note: 'Milestone ''Contracts and ranged types'' completed: where contracts checked at compile time when the arguments are known (E0214) and at the call site otherwise (trap contract); type ... in lo..hi with Name(x), Name.sat(x) and the zero rule; bounds intervals remove the checks of percent * 2 and table[slot]; etapa-3 p13-p15, f25-f31, t05-t06; Chapter 12 complete in tests/book*'
- at: '2026-12-14T22:34:35'
  by: LeviGuilherme
  note: 'Milestone ''Book editors and docs'' completed: Stage-3 sample in the editor snapshots, README features up to Chapter 12, lexer and parser unit tests for the new forms, MT-RUN-006 and MT-RUN-007, Appendix C checked (E0212 for {} of a range without zero, by the owner''s choice; ADJ-006 for four older codes it misses), review findings FEAT-081 and IMP-027 to IMP-029'
- at: '2026-12-14T22:34:35'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Cases and errors

## Goal and decisions

The language part of stage 3 of the roadmap (`specs/roteiro.md`), release v0.3.0: Chapters 9 to 12 of the book. Enums with data and the exhaustive `switch` (FEAT-014), optionals and error unions with `try` (FEAT-015), `defer`, `checked` and `panic` (FEAT-016), contracts with `where` and ranged types (FEAT-017). The programs `command-parser` and `config-reader` run as the book shows.

Decisions of the owner (2026-12-13, spec Clarifications): `std.fs` follows Chapter 12 and returns `T!fs.Error`, with the stage 2 cases that open files changed under ADR-0015; the trap handler (`on_trap`, `std.trap`) waits for stage 8, recorded as a backlog item in v0.8.0. Design decisions with alternatives are in `research.md` (R1 to R16); two new ADRs: ADR-0015 (`std.fs` errors) and ADR-0016 (error union layout, `try` lowered to statements, the error path).

## Detail

Specification, plan, research, data model, contracts, quickstart and tasks: `specs/009-cases-and-errors/`.
