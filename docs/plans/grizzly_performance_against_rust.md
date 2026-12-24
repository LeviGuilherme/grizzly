---
plan_id: grizzly_performance_against_rust
project: grizzly
title: Performance against Rust
version: v0.6.0
status: completed
author: LeviGuilherme
created_at: '2026-12-24T10:01:09'
updated_at: '2026-12-24T11:43:11'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- BUG-049
- BUG-057
- IMP-036
- IMP-037
- IMP-053
- IMP-063
- IMP-066
- IMP-068
- IMP-069
- IMP-070
- IMP-071
- IMP-072
- IMP-073
- IMP-074
spec_dir: specs/026-performance
milestones:
- name: Numbers and texts
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Library traps
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Map
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Sums and positions
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Chains
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Alignment
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-24'
  by: LeviGuilherme
status_log:
- at: '2026-12-24T10:01:09'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-24T10:17:42'
  by: LeviGuilherme
  note: 'Milestone ''Numbers and texts'' completed: text_build from 2.19 to at most 1.1 times Rust, print_heavy tied.'
- at: '2026-12-24T10:22:54'
  by: LeviGuilherme
  note: Milestone 'Library traps' completed
- at: '2026-12-24T10:30:53'
  by: LeviGuilherme
  note: Milestone 'Map' completed
- at: '2026-12-24T11:28:18'
  by: LeviGuilherme
  note: Milestone 'Sums and positions' completed
- at: '2026-12-24T11:28:19'
  by: LeviGuilherme
  note: Milestone 'Chains' completed
- at: '2026-12-24T11:28:19'
  by: LeviGuilherme
  note: Milestone 'Alignment' completed
- at: '2026-12-24T11:43:11'
  by: LeviGuilherme
  note: 'Milestone ''Docs and close'' completed: Pull request 149'
- at: '2026-12-24T11:43:11'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

The complete detail lives in `specs/026-performance/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The third of the five plans of stage 6 (v0.6.0), brought forward by the owner on 2026-12-24: no program of `bench/` takes more than 1.05 times the version in Rust in its release mode, and no check is lost. The text functions come next.

The language does not change. A check may wait for the end of a loop only when the program cannot tell the difference. A map keeps the order of insertion after a key is taken out, in constant time on average, and resists keys chosen by an attacker, as the owner asked on 2026-12-24.

## Detail

Seven milestones: numbers and texts, library traps, the map, sums and positions, chains, alignment, and the documents. Each cause was tried by hand on the generated C before the plan, and `research.md` has the measures.
