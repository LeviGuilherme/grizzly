---
plan_id: grizzly_c_both_ways
project: grizzly
title: C both ways, and chips described by others
version: v0.8.0
status: completed
author: LeviGuilherme
created_at: '2026-12-31T01:08:07'
updated_at: '2026-12-31T05:14:05'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-042
- FEAT-120
- IMP-049
- ADJ-020
spec_dir: specs/040-c-both-ways
milestones:
- name: Book
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
- name: Pointers
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
- name: Calling C
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
- name: Descriptions
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
- name: Called by C
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
- name: Chips by others
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-31'
  by: LeviGuilherme
status_log:
- at: '2026-12-31T01:08:07'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-31T01:34:03'
  by: LeviGuilherme
  note: Milestone 'Book' completed
- at: '2026-12-31T02:01:07'
  by: LeviGuilherme
  note: Milestone 'Pointers' completed
- at: '2026-12-31T03:16:16'
  by: LeviGuilherme
  note: Milestone 'Calling C' completed
- at: '2026-12-31T03:16:17'
  by: LeviGuilherme
  note: Milestone 'Descriptions' completed
- at: '2026-12-31T03:29:50'
  by: LeviGuilherme
  note: Milestone 'Called by C' completed
- at: '2026-12-31T04:08:52'
  by: LeviGuilherme
  note: Milestone 'Chips by others' completed
- at: '2026-12-31T05:14:05'
  by: LeviGuilherme
  note: Milestone 'Docs and close' completed
- at: '2026-12-31T05:14:05'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

The complete detail lives in `specs/040-c-both-ways/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The fourth of the six plans of stage 8 (v0.8.0): a program calls a library of C by its header, a file beside the header makes the calls safe, a package of Grizzly becomes a library for C, Python and other languages, and a package can describe a chip that Grizzly does not know.

To be confirmed by the owner with the approval: `--lib` builds a static and a shared library; a library has no tasks for now; a trap in a library ends the process; OpenCL and HIP stand for the headers of CUDA; the chip that proves the packages of others is an ARM Cortex-M3 in the emulator, and it does not come with `grizzly`.

## Detail

Seven milestones: the book, pointers, calling C, descriptions, called by C, chips by others, and the documents.
