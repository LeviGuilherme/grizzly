---
plan_id: grizzly_at_compile_time
project: grizzly
title: At compile time
version: v0.8.0
status: in_progress
author: LeviGuilherme
created_at: '2026-12-30T04:13:49'
updated_at: '2026-12-30T04:19:04'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-043
spec_dir: specs/038-at-compile-time
milestones:
- name: Book
  done: false
- name: Conditions
  done: false
- name: Targets and options
  done: false
- name: Evaluator
  done: false
- name: Assertions and sizes
  done: false
- name: Reflection
  done: false
- name: Docs and close
  done: false
status_log:
- at: '2026-12-30T04:13:49'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-30T04:19:04'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-30
---

The complete detail lives in `specs/038-at-compile-time/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The second of the six plans of stage 8 (v0.8.0): an `if` with a constant condition keeps one side, so one package serves several targets and has options; ordinary functions compute constants while the program compiles; and a template goes over the fields of a type.

Confirmed by the owner with the approval on 2026-12-30: variants with their value; `@named` and `@skip` on fields; `switch` keeps one case too; two different values for an option of one package are an error; `--all-options` changes one option at a time; only the operations of floating point with one exact result run at compile time.

## Detail

Seven milestones: the book, the conditions, the targets and options, the evaluator, the assertions and sizes, reflection, and the documents.
