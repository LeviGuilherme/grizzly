---
plan_id: grizzly_performance_suite
project: grizzly
title: Performance suite
kind: feature
version: v0.3.0
status: completed
author: LeviGuilherme
created_at: '2026-12-14T00:06:40'
updated_at: '2026-12-14T00:20:58'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-015
spec_dir: specs/010-performance-suite
milestones:
- name: Programs
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
- name: Runner
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
- name: CI docs and baseline
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
status_log:
- at: '2026-12-14T00:06:40'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-14T00:08:04'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-14T00:09:23'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-13; implementation started.
- at: '2026-12-14T00:20:57'
  by: LeviGuilherme
  note: Milestone 'Programs' completed
- at: '2026-12-14T00:20:57'
  by: LeviGuilherme
  note: Milestone 'Runner' completed
- at: '2026-12-14T00:20:58'
  by: LeviGuilherme
  note: Milestone 'CI docs and baseline' completed
- at: '2026-12-14T00:20:58'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Performance suite

## Goal and decisions

IMP-015, release v0.3.0: a permanent suite in `bench/` that measures the same programs in Grizzly, C, Rust (with and without overflow checks) and Go, starting from the five programs of the risk prototype. One Python command builds, checks that outputs agree, times alternately, compares with a saved baseline and saves the report per version.

Decided with the owner (2026-12-13): every milestone of a stage is measured locally and its pull request carries the table compared with `dev`; a workflow measures every release and can be run by hand, and never blocks a pull request, because the runners' noise is larger than the regressions to catch. It comes before milestone 1 of `grizzly_cases_and_errors`. ADR-0014 records the method.

## Detail

Specification, plan and tasks: `specs/010-performance-suite/`.
