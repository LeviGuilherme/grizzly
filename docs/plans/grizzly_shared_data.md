---
plan_id: grizzly_shared_data
project: grizzly
title: Shared data
kind: feature
version: v0.7.0
status: completed
author: LeviGuilherme
created_at: '2026-12-27T02:51:58'
updated_at: '2026-12-27T04:01:45'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-037
- FEAT-092
spec_dir: specs/029-shared-data
milestones:
- name: Book
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Atomic and globals
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Mutex
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Order of the locks
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Split
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
status_log:
- at: '2026-12-27T02:51:58'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-27T03:32:28'
  by: LeviGuilherme
  note: Milestone 'Book' completed
- at: '2026-12-27T03:32:29'
  by: LeviGuilherme
  note: Milestone 'Atomic and globals' completed
- at: '2026-12-27T03:32:30'
  by: LeviGuilherme
  note: Milestone 'Mutex' completed
- at: '2026-12-27T03:32:31'
  by: LeviGuilherme
  note: Milestone 'Order of the locks' completed
- at: '2026-12-27T03:32:31'
  by: LeviGuilherme
  note: Milestone 'Split' completed
- at: '2026-12-27T04:01:45'
  by: LeviGuilherme
  note: Milestone 'Docs and close' completed
- at: '2026-12-27T04:01:45'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

The complete detail lives in `specs/029-shared-data/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The second of the six plans of stage 7 (v0.7.0): `Atomic` and `Mutex`, two opposite orders of locks refused by the compiler, globals of the types made to be shared, and an array split between two tasks.

## Detail

Six milestones: the book, atomics and globals, the lock, the order of the locks, the split, and the documents.
