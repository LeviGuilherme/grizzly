---
plan_id: grizzly_the_two_boards
project: grizzly
title: The two boards
version: v0.8.0
status: in_progress
author: LeviGuilherme
created_at: '2026-12-30T00:47:39'
updated_at: '2026-12-30T01:15:45'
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
  done: false
- name: Book
  done: false
- name: Targets
  done: false
- name: Unsafe and registers
  done: false
- name: ESP32-S3
  done: false
- name: Arduino Uno
  done: false
- name: Docs and close
  done: false
status_log:
- at: '2026-12-30T00:47:39'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-30T01:15:45'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-30
---

The complete detail lives in `specs/037-boards/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The first of the six plans of stage 8 (v0.8.0): a program is compiled for the ESP32-S3 or the Arduino Uno, runs in an emulator from the same command, and reaches registers through a signed address. `uart-driver` runs as Chapter 29 shows, and blink and serial echo on the Uno are within 1.3 times the size of C.

Confirmed by the owner with the approval on 2026-12-30: the two target packages come inside `grizzly`; a real board is written only when its port is named; the ESP32-S3 uses Espressif's Clang; a trap on the Uno leaves a number that the emulator's run translates; the size is compared with the same C built by the same Clang; a `u32` is converted to `usize` in writing on the Uno.

## Detail

Seven milestones: the toolchains on the three systems, the book, the targets, `unsafe` and registers, the ESP32-S3, the Uno, and the documents.
