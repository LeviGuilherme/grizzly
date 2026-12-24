---
plan_id: grizzly_text_functions
project: grizzly
title: Text functions
version: v0.6.0
status: completed
author: LeviGuilherme
created_at: '2026-12-24T09:16:50'
updated_at: '2026-12-24T18:14:10'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- BUG-056
- FEAT-093
- FEAT-095
- FEAT-097
- FEAT-098
- FEAT-099
- FEAT-100
- IMP-033
spec_dir: specs/025-text-functions
milestones:
- name: Book
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Comparing
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Searching
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Spaces and case
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Replacing
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Walking
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Letters
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
status_log:
- at: '2026-12-24T09:16:50'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-24T17:58:27'
  by: LeviGuilherme
  note: Milestone 'Book' completed
- at: '2026-12-24T17:58:33'
  by: LeviGuilherme
  note: Milestone 'Comparing' completed
- at: '2026-12-24T17:58:33'
  by: LeviGuilherme
  note: Milestone 'Searching' completed
- at: '2026-12-24T17:58:34'
  by: LeviGuilherme
  note: Milestone 'Spaces and case' completed
- at: '2026-12-24T17:58:34'
  by: LeviGuilherme
  note: Milestone 'Replacing' completed
- at: '2026-12-24T17:58:35'
  by: LeviGuilherme
  note: Milestone 'Walking' completed
- at: '2026-12-24T17:58:36'
  by: LeviGuilherme
  note: Milestone 'Letters' completed
- at: '2026-12-24T18:14:10'
  by: LeviGuilherme
  note: 'Milestone ''Docs and close'' completed: Pull request 150'
- at: '2026-12-24T18:14:10'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

The complete detail lives in `specs/025-text-functions/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The fourth of the five plans of stage 6 (v0.6.0): compare and order two texts, search, trim, replace and walk them, and say what a letter is, so that text stands level with Rust. The names were decided with the owner on 2026-12-22. No function copies or asks for memory, except the ones that say so, and none takes more than linear time.

Confirmed by the owner with the approval on 2026-12-24: `==` compares any two texts, `str` or `Text`; `trim` and `words` see the spaces of every language; a search for an empty text never stops the program.

## Detail

Eight milestones: the book, comparing, searching, spaces and case, replacing, walking, letters, and the documents. The search was measured before the plan: 20 to 35 ms in 100 MB of mixed text, against 26 to 87 ms of Rust.
