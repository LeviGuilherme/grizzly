---
plan_id: grizzly_text_promise_and_program_arguments
project: grizzly
title: Text promise and program arguments
version: v0.6.0
status: active
author: LeviGuilherme
created_at: '2026-12-24T01:20:17'
updated_at: '2026-12-24T01:20:17'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- BUG-040
- BUG-041
- BUG-028
- BUG-030
- BUG-042
- FEAT-101
spec_dir: specs/023-text-promise-and-program-arguments
milestones:
- name: Book
  done: false
- name: Text and empty values
  done: false
- name: The command
  done: false
- name: Arguments
  done: false
- name: Docs and close
  done: false
status_log:
- at: '2026-12-24T01:20:17'
  by: LeviGuilherme
  status: active
  note: Plan created
---

# The promise of text, and the arguments of a program

## Goal and decisions

The first of the five plans of stage 6 of the roadmap (`specs/roteiro.md`), release v0.6.0. The bugs of the release come first, with the feature that depends on them: what a `str` promises about its bytes (BUG-040), no file created empty inside a struct or an array (BUG-028), `grizzly` in a pipe and with an argument that is not UTF-8 (BUG-030, BUG-042), paths with accents on Windows (BUG-041), and the command line arguments as a parameter of `main` (FEAT-101). The book changes first (ADR-0004).

Decisions proposed (research R1 to R8): a `str` is bytes meant as UTF-8 and not checked, with `is_utf8` to ask; `{}` is `E0212` for a value that holds a file, except where a type declares `Zero`; `grizzly run` hands over the plain arguments after the file and everything after `--`; a closed pipe ends the command in silence with 141. Two new ADRs: 0037 (what a `str` promises) and 0038 (the arguments of `main` and of `grizzly run`). No new error code or trap.

The other plans of the stage, in order: closures, iterators and runes; the functions of text; pools, `Drop` and `Linear`; performance.

## Detail

Specification, plan, research and tasks: `specs/023-text-promise-and-program-arguments/`.
