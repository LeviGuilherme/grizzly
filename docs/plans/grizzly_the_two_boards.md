---
plan_id: grizzly_the_two_boards
project: grizzly
title: The two boards
version: v0.8.0
status: completed
author: LeviGuilherme
created_at: '2026-12-30T00:47:39'
updated_at: '2026-12-30T02:48:32'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-040
- FEAT-054
- IMP-008
- ADJ-015
spec_dir: specs/037-boards
milestones:
- name: Toolchains
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Book
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Targets
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Unsafe and registers
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: ESP32-S3
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Arduino Uno
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
status_log:
- at: '2026-12-30T00:47:39'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-30T01:15:45'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-30
- at: '2026-12-30T02:38:09'
  by: LeviGuilherme
  note: 'Milestone ''Toolchains'' completed: The archives of the two chips built for the three systems; echo and trap run from C in the emulators on GitHub''s runners'
- at: '2026-12-30T02:38:10'
  by: LeviGuilherme
  note: 'Milestone ''Book'' completed: Chapters 4, 29, 30, 31 and 34 and the appendices, with cases in tests/book'
- at: '2026-12-30T02:38:11'
  by: LeviGuilherme
  note: 'Milestone ''Targets'' completed: --target, target.name and the types that a target does not have'
- at: '2026-12-30T02:38:11'
  by: LeviGuilherme
  note: 'Milestone ''Unsafe and registers'' completed: unsafe, @at, Reg and ReadReg of std.hardware, and grizzly check --unsafe'
- at: '2026-12-30T02:38:12'
  by: LeviGuilherme
  note: 'Milestone ''ESP32-S3'' completed: uart-driver of Chapter 29 answers in the emulator, and 377 programs of the suite give their output there'
- at: '2026-12-30T02:38:13'
  by: LeviGuilherme
  note: 'Milestone ''Arduino Uno'' completed: Blink 206 bytes against 202 in C and the echo 398 against 360'
- at: '2026-12-30T02:48:31'
  by: LeviGuilherme
  note: 'Milestone ''Docs and close'' completed: Translations, specification, ADR-0066 and ADR-0067, docs/architecture/targets.md, the Candidate workflow and the integration round; the programs of the performance suite are the same bytes as on dev'
- at: '2026-12-30T02:48:31'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
- at: '2026-12-30T02:48:32'
  by: LeviGuilherme
  status: completed
  note: The seven milestones are done; FEAT-041 and IMP-045 end with the plan of interrupts and tasks on the chips
---

The complete detail lives in `specs/037-boards/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The first of the six plans of stage 8 (v0.8.0): a program is compiled for the ESP32-S3 or the Arduino Uno, runs in an emulator from the same command, and reaches registers through a signed address. `uart-driver` runs as Chapter 29 shows, and blink and serial echo on the Uno are within 1.3 times the size of C.

Confirmed by the owner with the approval on 2026-12-30: the two target packages come inside `grizzly`; a real board is written only when its port is named; the ESP32-S3 uses Espressif's Clang; a trap on the Uno leaves a number that the emulator's run translates; the size is compared with the same C built by the same Clang; a `u32` is converted to `usize` in writing on the Uno.

## Detail

Seven milestones: the toolchains on the three systems, the book, the targets, `unsafe` and registers, the ESP32-S3, the Uno, and the documents.
