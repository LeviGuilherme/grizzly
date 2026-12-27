---
plan_id: grizzly_tasks_and_channels
project: grizzly
title: Tasks and channels
kind: feature
version: v0.7.0
status: completed
author: LeviGuilherme
created_at: '2026-12-26T18:17:01'
updated_at: '2026-12-27T02:51:27'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-035
- FEAT-036
- IMP-055
spec_dir: specs/028-tasks-and-channels
milestones:
- name: Split
  done: true
  done_at: '2026-12-26'
  by: LeviGuilherme
- name: Book
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Runtime
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Groups
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: What crosses
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Channels
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Select and deadlock
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Speed
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
status_log:
- at: '2026-12-26T18:17:01'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-26T18:17:07'
  by: LeviGuilherme
  status: draft
  note: Plan updated
- at: '2026-12-26T18:17:15'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-26T20:54:47'
  by: LeviGuilherme
  note: Milestone 'Split' completed
- at: '2026-12-27T00:15:54'
  by: LeviGuilherme
  note: Milestone 'Book' completed
- at: '2026-12-27T00:55:52'
  by: LeviGuilherme
  note: Milestone 'Groups' completed
- at: '2026-12-27T00:55:53'
  by: LeviGuilherme
  note: Milestone 'What crosses' completed
- at: '2026-12-27T00:55:54'
  by: LeviGuilherme
  note: Milestone 'Channels' completed
- at: '2026-12-27T00:55:54'
  by: LeviGuilherme
  note: Milestone 'Select and deadlock' completed
- at: '2026-12-27T01:29:25'
  by: LeviGuilherme
  note: Milestone 'Speed' completed
- at: '2026-12-27T01:53:46'
  by: LeviGuilherme
  note: Milestone 'Docs and close' completed
- at: '2026-12-27T02:51:27'
  by: LeviGuilherme
  note: Milestone 'Runtime' completed
- at: '2026-12-27T02:51:27'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

The complete detail lives in `specs/028-tasks-and-channels/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The first of the six plans of stage 7 (v0.7.0): functions that run at the same time in tasks of a group, values that pass between them by channels, `select`, timers and the trap `deadlock`. `sensor-pipeline` and `counter-server` run as Chapters 25 and 27 show. The three largest files of the compiler are split first (IMP-055).

Confirmed by the owner with the approval on 2026-12-26: a long loop gets another thread of the system, and is not interrupted; what one call prints stays whole; after `stop`, `receive` still gives what is in the queue; no memory for one more stack is the trap `stack`; `deadlock` is found for the whole program here, and per group in plan 4 of the release.

## Detail

Nine milestones: the split, the book, the runtime, groups, what crosses between tasks, channels, `select` and `deadlock`, the speed, and the documents.
