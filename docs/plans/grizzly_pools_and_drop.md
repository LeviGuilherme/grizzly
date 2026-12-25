---
plan_id: grizzly_pools_and_drop
project: grizzly
title: Pools, Drop and Linear
version: v0.6.0
status: completed
author: LeviGuilherme
created_at: '2026-12-24T19:26:11'
updated_at: '2026-12-24T22:38:59'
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
- BUG-064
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
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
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
- at: '2026-12-24T21:56:35'
  by: LeviGuilherme
  note: 'Backlog items added: BUG-064'
- at: '2026-12-24T22:38:50'
  by: LeviGuilherme
  note: Milestone 'Speed' completed
- at: '2026-12-24T22:38:59'
  by: LeviGuilherme
  note: Milestone 'Docs and close' completed
- at: '2026-12-24T22:38:59'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

The complete detail lives in `specs/027-pools-and-drop/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The last of the five plans of stage 6 (v0.6.0): values that point to one another by handles, in pools of a module, pools that grow and pools inside a struct; types that say what happens when a value ends, or that a value cannot be forgotten; and what was left for the release, BUG-058, BUG-059 and the programs of `bench/` behind Rust.

Confirmed by the owner with the approval on 2026-12-24: a loop over `ids()` may change the values and not add or remove; the values still in module pools end with `main`; a `Linear` value is not kept in lists, pools, arrays or optionals in this release.

## Detail

Nine milestones: the book, what was left over, `Drop`, `Linear`, module pools, what a function changes, pools that grow and pools in a struct, the speed, and the documents.

## Backlog items

### BUG-064: What was made for an expression is lost when a later try leaves it
- **Severity**: high
- **Found**: 2026-12-24, v0.5.1, by the generated programs of moves (SC-006)
- **Description**: f(make(1), try g()) with g failing never ends the value of make(1): the drop of a type with Drop does not run, and the memory of a list or a file is not given back. The same for the fields of a struct, the elements of an array and the value of an assignment whose place has a try.
