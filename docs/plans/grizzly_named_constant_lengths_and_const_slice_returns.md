---
plan_id: grizzly_named_constant_lengths_and_const_slice_returns
project: grizzly
title: Named constant lengths and const slice returns
kind: feature
version: v0.5.0
status: completed
author: LeviGuilherme
created_at: '2026-12-20T02:32:39'
updated_at: '2026-12-20T03:20:48'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-082
- FEAT-083
- ADJ-012
spec_dir: specs/018-constant-lengths-slice-returns
milestones:
- name: Named lengths
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Const slices as types
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
- name: Vision
  done: true
  done_at: '2026-12-20'
  by: LeviGuilherme
status_log:
- at: '2026-12-20T02:32:39'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-20T02:36:50'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-20T02:39:56'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-20, with const T[] accepted wherever a type is written and a pub constant of another module accepted as a length; gate 3 reports installer/toolchain/llvm.env as before (version and SHA-256 sums only, accepted); implementation started.
- at: '2026-12-20T03:20:47'
  by: LeviGuilherme
  note: 'Milestone ''Named lengths'' completed: Merged into dev in PR 109'
- at: '2026-12-20T03:20:48'
  by: LeviGuilherme
  note: 'Milestone ''Const slices as types'' completed: Merged into dev in PR 109'
- at: '2026-12-20T03:20:48'
  by: LeviGuilherme
  note: 'Milestone ''Vision'' completed: Merged into dev in PR 109'
- at: '2026-12-20T03:20:48'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Named constant lengths and const slice returns

## Goal and decisions

The first of the four plans of stage 5 of the roadmap (`specs/roteiro.md`), release v0.5.0, in the order the owner chose on 2026-12-20. It closes the two gaps the integration round of v0.4.0 found between the grammar of Appendix E and the compiler: a `pub` constant of another module as the length of an array and as a value argument of a generic (FEAT-082), and `const T[]` as a type wherever a type is written, the result of a function included (FEAT-083). It also writes the AI direction the owner approved on 2026-12-19 into the vision (ADJ-012). The book changes first (ADR-0004); the compiler and the acceptance suite follow. No new ADR and no new error code: the grammar already allows both forms. Design decisions are in `research.md` (R1 to R4).

The next plans of the stage are packages (FEAT-024, FEAT-025, FEAT-030, IMP-006), diagnostics as data and the tools (IMP-046, FEAT-084, FEAT-029, FEAT-027, FEAT-028, FEAT-058, FEAT-057, IMP-047, IMP-048), and integration tests and fuzzing (FEAT-026, IMP-044).

## Detail

Specification, plan, research and tasks: `specs/018-constant-lengths-slice-returns/`.
