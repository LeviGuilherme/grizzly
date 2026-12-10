---
plan_id: bit-methods
project: grizzly
title: Integer bit methods
kind: feature
version: v0.1.0
status: completed
author: LeviGuilherme
created_at: '2026-12-10T20:01:45'
updated_at: '2026-12-10T20:04:20'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-050
spec_dir: specs/002-bit-methods
milestones:
- name: Tests first
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
- name: Implementation
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
- name: Polish
  done: true
  done_at: '2026-12-10'
  by: LeviGuilherme
status_log:
- at: '2026-12-10T20:01:45'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-10T20:01:52'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-10T20:04:17'
  by: LeviGuilherme
  note: Milestone 'Tests first' completed
- at: '2026-12-10T20:04:19'
  by: LeviGuilherme
  note: Milestone 'Implementation' completed
- at: '2026-12-10T20:04:20'
  by: LeviGuilherme
  note: Milestone 'Polish' completed
- at: '2026-12-10T20:04:20'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

## Goal and decisions

Add the integer methods `bit`, `with_bit`, `field` and `with_field` of Chapter 4 to the stage 1 compiler (FEAT-050, release v0.1.0). Points the book leaves open were decided by the author on 2026-12-10 (spec Clarifications Q1 to Q6). No ADR.

## Detail

Specification, plan and tasks: `specs/002-bit-methods/`.
