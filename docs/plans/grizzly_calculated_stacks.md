---
plan_id: grizzly_calculated_stacks
project: grizzly
title: Calculated stacks
kind: feature
version: v0.7.0
status: completed
author: LeviGuilherme
created_at: '2026-12-27T04:13:08'
updated_at: '2026-12-27T05:38:44'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-038
- IMP-007
- ADJ-003
spec_dir: specs/030-calculated-stacks
milestones:
- name: Proof
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Book
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Calculation
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Stacks from an allocator
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Declared size
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
status_log:
- at: '2026-12-27T04:13:08'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-27T05:22:16'
  by: LeviGuilherme
  note: 'Milestone ''Proof'' completed: 530 measures on five machines, none above the sum'
- at: '2026-12-27T05:22:17'
  by: LeviGuilherme
  note: 'Milestone ''Book'' completed: Chapters 26 and 34 and Appendix C, in four languages'
- at: '2026-12-27T05:22:18'
  by: LeviGuilherme
  note: 'Milestone ''Calculation'' completed: depth and stacks, --stacks, E0512'
- at: '2026-12-27T05:22:19'
  by: LeviGuilherme
  note: 'Milestone ''Stacks from an allocator'' completed: group_in on the three systems, 1.3 KiB a waiting task against 2.7 KiB of Go'
- at: '2026-12-27T05:22:19'
  by: LeviGuilherme
  note: 'Milestone ''Declared size'' completed: spawn_sized and start_sized, as size and as ceiling'
- at: '2026-12-27T05:38:44'
  by: LeviGuilherme
  note: 'Milestone ''Docs and close'' completed: ADR-0058, architecture, translations, speed beside Go'
- at: '2026-12-27T05:38:44'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

The complete detail lives in `specs/030-calculated-stacks/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The third of the six plans of stage 7 (v0.7.0): the stack of each task calculated from the report of the C compiler, shown by `grizzly build --stacks`, used by the groups whose stacks come from an allocator, and a declared size that is also a ceiling.

- A task of `task.group()` keeps the stack that grows, with the area below it that traps; the exact size is for `task.group_in`.
- `spawn_sized` is the ceiling: a calculated stack that passes it does not build.
- In `group_in`, a stack that can be neither calculated nor declared is `E0512` on every target.

## Detail

Six milestones: the proof of the two open points, the book, the calculation, the stacks from an allocator, the declared size, and the documents. If the proof fails, the plan comes back to the owner before anything else is built.
