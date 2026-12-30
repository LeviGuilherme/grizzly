---
plan_id: grizzly_chip_tasks
project: grizzly
title: Interrupts and tasks on the chip
version: v0.8.0
status: completed
author: LeviGuilherme
created_at: '2026-12-30T19:16:15'
updated_at: '2026-12-30T23:56:31'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-041
- FEAT-060
- IMP-045
- BUG-079
- BUG-080
- BUG-081
- BUG-082
spec_dir: specs/039-chip-tasks
milestones:
- name: Book
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Bits and layout
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Tasks and time
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Interrupts
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Waits and lent memory
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Traps
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
- name: Docs and close
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
status_log:
- at: '2026-12-30T19:16:15'
  by: LeviGuilherme
  status: active
  note: Plan created
- at: '2026-12-30T19:20:16'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-30
- at: '2026-12-30T19:46:20'
  by: LeviGuilherme
  note: Milestone 'Book' completed
- at: '2026-12-30T19:46:22'
  by: LeviGuilherme
  note: Milestone 'Bits and layout' completed
- at: '2026-12-30T20:28:49'
  by: LeviGuilherme
  note: Milestone 'Tasks and time' completed
- at: '2026-12-30T21:49:26'
  by: LeviGuilherme
  note: Milestone 'Interrupts' completed
- at: '2026-12-30T21:49:26'
  by: LeviGuilherme
  note: Milestone 'Waits and lent memory' completed
- at: '2026-12-30T21:49:27'
  by: LeviGuilherme
  note: Milestone 'Traps' completed
- at: '2026-12-30T23:55:43'
  by: LeviGuilherme
  note: Milestone 'Docs and close' completed
- at: '2026-12-30T23:55:43'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
- at: '2026-12-30T23:56:31'
  by: LeviGuilherme
  status: completed
  note: All seven milestones done; the pull request goes to dev
---

The complete detail lives in `specs/039-chip-tasks/`: the rules in `spec.md`, the technical plan in `plan.md`, the evidence in `research.md` and the work in `tasks.md`.

## Goal and decisions

The third of the six plans of stage 8 (v0.8.0): the tasks, channels and times of the library work on the ESP32-S3 and on the Arduino Uno; interrupts reach the program through handlers that never wait; registers have bits with names; buffers are lent to the hardware; and a program says what happens at a trap.

Confirmed by the owner with the approval on 2026-12-30: target packages written by others move to plan 4; the program runs in one processor of the ESP32-S3; the Uno has tasks too; `on_trap` receives the number of the trap on the Uno; deep sleep stays for later.

## Detail

Seven milestones: the book, bits and layout, tasks and time, interrupts, waits and lent memory, traps, and the documents.
