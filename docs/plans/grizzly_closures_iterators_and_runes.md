---
plan_id: grizzly_closures_iterators_and_runes
project: grizzly
title: Closures, iterators and runes
version: v0.6.0
status: in_progress
author: LeviGuilherme
created_at: '2026-12-24T03:41:58'
updated_at: '2026-12-24T05:09:46'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-031
- FEAT-032
- FEAT-096
spec_dir: specs/024-closures-iterators-and-runes
milestones:
- name: Book
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Functions as values
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Closures
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Closures that are kept
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Interfaces
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Iterators
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Runes
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: hex-dump
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Docs and close
  done: false
status_log:
- at: '2026-12-24T03:41:58'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-24T04:11:48'
  by: LeviGuilherme
  note: 'Milestone ''Book'' completed: Approved by the owner on 2026-12-24 with the three proposals; chapters 21 and 22 written'
- at: '2026-12-24T04:11:49'
  by: LeviGuilherme
  note: Milestone 'Functions as values' completed
- at: '2026-12-24T04:11:49'
  by: LeviGuilherme
  note: Milestone 'Closures' completed
- at: '2026-12-24T04:19:29'
  by: LeviGuilherme
  note: Milestone 'Closures that are kept' completed
- at: '2026-12-24T04:41:00'
  by: LeviGuilherme
  note: Milestone 'Interfaces' completed
- at: '2026-12-24T04:55:27'
  by: LeviGuilherme
  note: 'Milestone ''Iterators'' completed: The chain costs the same as the hand-written loop with the same state; against a loop that leaves with break instead of the done flag it is about 10% slower, a weak point for the fifth plan.'
- at: '2026-12-24T05:04:12'
  by: LeviGuilherme
  note: 'Milestone ''Runes'' completed: in a first measure, a walk of 100 MB takes from 8% less to 9% more than chars() of Rust, which is the noise of the machine; the library no longer writes grz_site before a call that cannot trap'
- at: '2026-12-24T05:09:46'
  by: LeviGuilherme
  note: Milestone 'hex-dump' completed
---

# Closures, iterators and runes

The complete detail lives in `specs/024-closures-iterators-and-runes/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The second of the five plans of stage 6 (v0.6.0): functions as values, closures that borrow or carry what they capture, interfaces with parameters and methods with a body, the iterators of Chapter 22, a type for a letter of a text, and the reading by blocks and formats that complete `hex-dump`. It asks for no memory and gives no new error code.

Proposed, for the owner to confirm with the approval: a `Closure<F, N>` is moved and what it carries is only read; `{b:c}` writes `�` for a byte from 128 up; letters are `'ã'`, `rune.from(n)` and `t.push(r)`.

## Detail

Nine milestones, in the order of the dependencies: the book first, then functions, closures, closures that are kept, interfaces, iterators, runes, `hex-dump`, and the documents. The cost of a chain of iterators is measured in its own milestone, not at the end.
