---
plan_id: grizzly_stage_evaluation
project: grizzly
title: Stage evaluation
kind: feature
version: v0.3.0
status: completed
author: LeviGuilherme
created_at: '2026-12-14T23:40:11'
updated_at: '2026-12-15T00:39:18'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-025
- IMP-018
- ADJ-001
spec_dir: specs/013-stage-evaluation
milestones:
- name: Five languages and two more programs
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
- name: More than time
  done: true
  done_at: '2026-12-15'
  by: LeviGuilherme
- name: Safety and diagnostics
  done: true
  done_at: '2026-12-15'
  by: LeviGuilherme
- name: The report and the v0.3.0 evaluation
  done: false
status_log:
- at: '2026-12-14T23:40:11'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-14T23:40:13'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-14T23:55:16'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-14; implementation started.
- at: '2026-12-14T23:59:27'
  by: LeviGuilherme
  note: 'Milestone ''Five languages and two more programs'' completed: C++ versions of the five programs; modules, print_heavy and startup in five languages; run.py builds C++ and programs of several files.'
- at: '2026-12-15T00:04:10'
  by: LeviGuilherme
  note: 'Milestone ''More than time'' completed: Peak memory through bench/measure.c, size, build time of three clean builds, spread and lines of code in every row.'
- at: '2026-12-15T00:08:00'
  by: LeviGuilherme
  note: 'Milestone ''Safety and diagnostics'' completed: Seven defect programs and many_errors in five languages; bench/safety.py classifies each version.'
- at: '2026-12-15T00:39:18'
  by: LeviGuilherme
  status: completed
  note: Merged; first evaluation saved for v0.3.0.
---

# Stage evaluation

## Goal and decisions

IMP-025 with IMP-018 and ADJ-001, release v0.3.0: the performance suite grows into an evaluation of the language that runs at the end of every stage, before its release candidate. It compares Grizzly with C, Rust, C++ and Go, in that order of priority, on speed, memory and size, start-up, safety, the cost of the checks against the target of `TECH_SPEC.md`, compile time, predictability, diagnostics and code size, each measure joining when the stage can support it. It ends with the weak points it found; the session writes the cause and a proposal for each, in the spirit of the language (prove more and check less, never drop a check), and the owner decides which become backlog items.

Decisions with alternatives are R1 to R10 of `specs/013-stage-evaluation/plan.md`: C++ as an ordinary programmer writes it with the system's compiler; two programs for IMP-018 (several modules, a lot of printing) and a start-up program; peak memory through `os.wait4`; safety decided only by running seven defect programs and one with three compile errors in each language; the checks left counted in the generated C until `grizzly check --traps` exists; a new ADR-0022 extends ADR-0014. Nothing in the compiler changes.

## Detail

Specification, plan with the research decisions, and tasks: `specs/013-stage-evaluation/`.
