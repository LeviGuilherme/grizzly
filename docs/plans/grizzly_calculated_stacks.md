---
plan_id: grizzly_calculated_stacks
project: grizzly
title: Calculated stacks
kind: feature
version: v0.7.0
status: active
author: LeviGuilherme
created_at: '2026-12-27T04:13:08'
updated_at: '2026-12-27T04:13:08'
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
  done: false
- name: Book
  done: false
- name: Calculation
  done: false
- name: Stacks from an allocator
  done: false
- name: Declared size
  done: false
- name: Docs and close
  done: false
status_log:
- at: '2026-12-27T04:13:08'
  by: LeviGuilherme
  status: active
  note: Plan created
---

The complete detail lives in `specs/030-calculated-stacks/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The third of the six plans of stage 7 (v0.7.0): the stack of each task calculated from the report of the C compiler, shown by `grizzly build --stacks`, used by the groups whose stacks come from an allocator, and a declared size that is also a ceiling.

- A task of `task.group()` keeps the stack that grows, with the area below it that traps; the exact size is for `task.group_in`.
- `spawn_sized` is the ceiling: a calculated stack that passes it does not build.
- In `group_in`, a stack that can be neither calculated nor declared is `E0512` on every target.

## Detail

Six milestones: the proof of the two open points, the book, the calculation, the stacks from an allocator, the declared size, and the documents. If the proof fails, the plan comes back to the owner before anything else is built.
