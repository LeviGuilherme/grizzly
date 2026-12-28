---
plan_id: grizzly_measures
project: grizzly
title: The measures
kind: feature
version: v0.7.0
status: completed
author: LeviGuilherme
created_at: '2026-12-28T00:29:53'
updated_at: '2026-12-28T05:32:41'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-022
- IMP-067
- IMP-088
- IMP-097
- IMP-098
- BUG-068
- BUG-070
- BUG-071
- BUG-072
spec_dir: specs/035-measures
milestones:
- name: The lock
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
- name: Printing
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
- name: The programs of tasks
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
- name: The generator
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
status_log:
- at: '2026-12-28T00:29:53'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-28T00:50:30'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-28
- at: '2026-12-28T00:59:10'
  by: LeviGuilherme
  note: 'Milestone ''The lock'' completed: 28 to 37 ns with four tasks, Go 62 ns; the longest wait is Go''s'
- at: '2026-12-28T01:10:30'
  by: LeviGuilherme
  note: 'Milestone ''Printing'' completed: From 2.7 to 1.7 times a program without tasks; the lock of the C library is most of what is left'
- at: '2026-12-28T01:51:13'
  by: LeviGuilherme
  note: 'Milestone ''The programs of tasks'' completed: Six programs in Grizzly and in Go, with a table of their own; the sensor pipeline goes from 9.6 s to 1.3 s and the counter server from 1.15 s to 0.27 s'
- at: '2026-12-28T05:32:40'
  by: LeviGuilherme
  note: 'Milestone ''The generator'' completed: Four defects found and corrected; the last hour (5,865 programs) found nothing'
- at: '2026-12-28T05:32:41'
  by: LeviGuilherme
  note: 'Milestone ''Docs and close'' completed: Documents, backlog and constitution current; CI green on the three systems'
- at: '2026-12-28T05:32:41'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
- at: '2026-12-28T05:32:41'
  by: LeviGuilherme
  status: completed
  note: Status completed -> completed
---

The complete detail lives in `specs/035-measures/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The last of the six plans of stage 7 (v0.7.0): what the tasks cost is measured beside Go, the two places where it was high are fixed, and the fuzzer writes programs that mix owners and references.

- A task that runs may take a lock that is free; one that has waited for more than 1 ms receives it first, as in Go. The prototype takes 31 ns, today 131 ns, Go 62 ns.
- What one call prints is still never mixed with another task's text, and costs less.
- Six programs of tasks in the performance suite, in Grizzly and in Go, with Go as the reference.
- A generator of programs with lists, texts, slices, closures, iterators and pools, checked by the sanitizers and by the two builds.

## Detail

Five milestones: the lock, printing, the programs of tasks, the generator, and the documents.
