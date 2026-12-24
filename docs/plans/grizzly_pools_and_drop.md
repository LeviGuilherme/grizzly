---
plan_id: grizzly_pools_and_drop
project: grizzly
title: Pools, Drop and Linear
version: v0.6.0
status: in_progress
author: LeviGuilherme
created_at: '2026-12-24T19:26:11'
updated_at: '2026-12-24T20:51:36'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-033
- FEAT-034
- ADJ-002
- IMP-006
- IMP-075
- IMP-076
- BUG-058
- BUG-059
- BUG-060
- BUG-061
- BUG-062
- BUG-063
spec_dir: specs/027-pools-and-drop
milestones:
- name: Book
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Left over
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Drop
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Linear
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Module pools
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: What a function changes
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Growing pools and pools in a struct
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Speed
  done: false
- name: Docs and close
  done: false
status_log:
- at: '2026-12-24T19:26:11'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-24T19:43:58'
  by: LeviGuilherme
  note: Milestone 'Book' completed
- at: '2026-12-24T19:43:59'
  by: LeviGuilherme
  note: Milestone 'Left over' completed
- at: '2026-12-24T19:47:20'
  by: LeviGuilherme
  note: Milestone 'Drop' completed
- at: '2026-12-24T19:55:46'
  by: LeviGuilherme
  note: Milestone 'Linear' completed
- at: '2026-12-24T20:51:35'
  by: LeviGuilherme
  note: Milestone 'Module pools' completed
- at: '2026-12-24T20:51:36'
  by: LeviGuilherme
  note: Milestone 'What a function changes' completed
- at: '2026-12-24T20:51:36'
  by: LeviGuilherme
  note: Milestone 'Growing pools and pools in a struct' completed
---

The complete detail lives in `specs/027-pools-and-drop/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The last of the five plans of stage 6 (v0.6.0): values that point to one another by handles, in pools of a module, pools that grow and pools inside a struct; types that say what happens when a value ends, or that a value cannot be forgotten; and what was left for the release, BUG-058, BUG-059 and the programs of `bench/` behind Rust.

Confirmed by the owner with the approval on 2026-12-24: a loop over `ids()` may change the values and not add or remove; the values still in module pools end with `main`; a `Linear` value is not kept in lists, pools, arrays or optionals in this release.

## Detail

Nine milestones: the book, what was left over, `Drop`, `Linear`, module pools, what a function changes, pools that grow and pools in a struct, the speed, and the documents.
