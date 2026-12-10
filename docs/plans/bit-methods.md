---
plan_id: bit-methods
project: grizzly
title: Integer bit methods
kind: feature
version: v0.1.0
status: active
author: LeviGuilherme
created_at: '2026-12-10T20:01:45'
updated_at: '2026-12-10T20:01:52'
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
  done: false
- name: Implementation
  done: false
- name: Polish
  done: false
status_log:
- at: '2026-12-10T20:01:45'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-10T20:01:52'
  by: LeviGuilherme
  status: active
  note: Plan updated
---

## Goal and decisions

Add the integer methods `bit`, `with_bit`, `field` and `with_field` of Chapter 4 to the stage 1 compiler (FEAT-050, release v0.1.0). Points the book leaves open were decided by the author on 2026-12-10 (spec Clarifications Q1 to Q6). No ADR.

## Detail

Specification, plan and tasks: `specs/002-bit-methods/`.
