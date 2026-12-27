---
plan_id: grizzly_failures_and_orders
project: grizzly
title: Failures and orders
kind: feature
version: v0.7.0
status: completed
author: LeviGuilherme
created_at: '2026-12-27T05:44:02'
updated_at: '2026-12-27T20:18:36'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-039
- FEAT-109
spec_dir: specs/031-failures-and-orders
milestones:
- name: Proof
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Book
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Supervised groups
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Deadlock in part
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Chosen orders
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
status_log:
- at: '2026-12-27T05:44:02'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-27T18:45:15'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-27; the proof found a cost above SC-004, which goes back to the owner
- at: '2026-12-27T18:59:13'
  by: LeviGuilherme
  note: 'Milestone ''Proof'' completed: List of values alive kept, with its cost accepted by the owner; holders of ends hold on paper'
- at: '2026-12-27T19:00:47'
  by: LeviGuilherme
  note: 'Milestone ''Book'' completed: Chapters 12, 24, 26 and 34 and Appendix C; translations with the last milestone'
- at: '2026-12-27T19:31:24'
  by: LeviGuilherme
  note: 'Milestone ''Supervised groups'' completed: Rules 1 to 8: 13 cases, and about 3,500 traps forced at each check of 300 programs leave nothing behind.'
- at: '2026-12-27T19:59:25'
  by: LeviGuilherme
  note: 'Milestone ''Deadlock in part'' completed: Five cases (t17 to t20, p37); found in under 20 ms while others run; no false alarm in 60 runs of each program with the watcher looking without a pause; no change in the times of tests/tasks/speed.py.'
- at: '2026-12-27T20:10:15'
  by: LeviGuilherme
  note: 'Milestone ''Chosen orders'' completed: --schedules and --seed with a virtual clock; tests/schedules.rs finds and repeats the lost update, the stuck part and the two locks; every pass program of stage 7 gives the same in 25 chosen orders.'
- at: '2026-12-27T20:18:36'
  by: LeviGuilherme
  note: 'Milestone ''Docs and close'' completed: ADR-0062, the architecture pages, the three translations, grizzly help E0513 and the Tasks workflow. 1,216 cases pass.'
- at: '2026-12-27T20:18:36'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

The complete detail lives in `specs/031-failures-and-orders/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The fourth of the six plans of stage 7 (v0.7.0): a trap that ends one task and not the program, a `deadlock` found in a part of the program, and tests that try many orders of the tasks and repeat the one that failed.

- A task that failed drops what it owned from a list of the values alive, and not by the exceptions of the C compiler, which differ on each system.
- `stack` and `deadlock` stop the program in a supervised group too.
- `--schedules` and `--seed` run on a virtual clock, one task at a time. A plain `grizzly test` does not change.

## Detail

Six milestones: the proof of the open points, the book, the supervised groups, the `deadlock` in part, the chosen orders, and the documents. If the proof fails, the plan comes back to the owner before anything else is built.
