---
plan_id: grizzly_at_compile_time
project: grizzly
title: At compile time
version: v0.8.0
status: completed
author: LeviGuilherme
created_at: '2026-12-30T04:13:49'
updated_at: '2026-12-30T08:03:28'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-043
spec_dir: specs/038-at-compile-time
milestones:
- name: Book
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Conditions
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Targets and options
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Evaluator
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Assertions and sizes
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Reflection
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
status_log:
- at: '2026-12-30T04:13:49'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-30T04:19:04'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-30
- at: '2026-12-30T04:21:51'
  by: LeviGuilherme
  note: 'Milestone ''Book'' completed: Chapters 31, 32, 34 and appendices C, D, E'
- at: '2026-12-30T04:52:35'
  by: LeviGuilherme
  note: 'Milestone ''Conditions'' completed: An if and a switch over a known value keep one side; std.target and std.build; a module only used in sides left out leaves the program'
- at: '2026-12-30T05:13:32'
  by: LeviGuilherme
  note: 'Milestone ''Targets and options'' completed: Rules 6 to 11 with cases p16 to p18 and f38 to f49; BUG-075 fixed on the way'
- at: '2026-12-30T05:51:27'
  by: LeviGuilherme
  note: 'Milestone ''Evaluator'' completed: Constants, lengths, arguments of templates, conditions and contracts call functions; E0901, E0902, const_steps; 10,089 generated functions give the same in the compiler and in the program; the time of compilation is the one of dev'
- at: '2026-12-30T06:06:41'
  by: LeviGuilherme
  note: 'Milestone ''Assertions and sizes'' completed: assert outside functions with E0903, the size and the alignment of every type held by the C compiler, BUG-077 and BUG-078 fixed; suite 1356 of 1356'
- at: '2026-12-30T06:18:27'
  by: LeviGuilherme
  note: 'Milestone ''Reflection'' completed: T.name, T.kind, T.fields, T.variants, T is Interface, get and set, @named and @skip; suite 1367 of 1367, board cases 110 of 110'
- at: '2026-12-30T08:03:28'
  by: LeviGuilherme
  note: 'Milestone ''Docs and close'' completed: The integration round found six cases of the suite whose output is of the computer alone and none was marked so for the boards; fixed with target: host. The other fronts passed.'
- at: '2026-12-30T08:03:28'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

The complete detail lives in `specs/038-at-compile-time/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The second of the six plans of stage 8 (v0.8.0): an `if` with a constant condition keeps one side, so one package serves several targets and has options; ordinary functions compute constants while the program compiles; and a template goes over the fields of a type.

Confirmed by the owner with the approval on 2026-12-30: variants with their value; `@named` and `@skip` on fields; `switch` keeps one case too; two different values for an option of one package are an error; `--all-options` changes one option at a time; only the operations of floating point with one exact result run at compile time.

## Detail

Seven milestones: the book, the conditions, the targets and options, the evaluator, the assertions and sizes, reflection, and the documents.
