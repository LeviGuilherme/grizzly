---
plan_id: grizzly_risk_prototype
project: grizzly
title: Risk prototype
kind: feature
version: v0.3.0
status: completed
author: LeviGuilherme
created_at: '2026-12-13T22:18:05'
updated_at: '2026-12-13T22:41:16'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-013
spec_dir: specs/008-risk-prototype
milestones:
- name: Cost of the checks
  done: true
  done_at: '2026-12-13'
  by: LeviGuilherme
- name: Pool inference
  done: true
  done_at: '2026-12-13'
  by: LeviGuilherme
- name: Stack analysis
  done: true
  done_at: '2026-12-13'
  by: LeviGuilherme
- name: Arduino Uno size
  done: true
  done_at: '2026-12-13'
  by: LeviGuilherme
- name: Report
  done: true
  done_at: '2026-12-13'
  by: LeviGuilherme
status_log:
- at: '2026-12-13T22:18:05'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-13T22:26:06'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-13T22:28:10'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-13; implementation started.
- at: '2026-12-13T22:41:14'
  by: LeviGuilherme
  note: Milestone 'Cost of the checks' completed
- at: '2026-12-13T22:41:14'
  by: LeviGuilherme
  note: Milestone 'Pool inference' completed
- at: '2026-12-13T22:41:15'
  by: LeviGuilherme
  note: Milestone 'Stack analysis' completed
- at: '2026-12-13T22:41:15'
  by: LeviGuilherme
  note: Milestone 'Arduino Uno size' completed
- at: '2026-12-13T22:41:16'
  by: LeviGuilherme
  note: Milestone 'Report' completed
- at: '2026-12-13T22:41:16'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Risk prototype

## Goal and decisions

The risk prototype of the roadmap (`specs/roteiro.md`), FEAT-013, release v0.3.0: a throwaway study, run right after stage 2, that answers four questions before the stages that depend on them: the cost of the always-on checks, whether the pools each function changes can be inferred, whether a program fits the Arduino Uno, and whether the stack analysis closes. It delivers `specs/008-risk-prototype/report.md` with a verdict per question and the proposed changes.

Decisions of the owner (2026-12-13, spec Clarifications): the prototype's code is committed in `prototype/risk/`, outside the compiler, and removed by a later pull request after the author decides; the Arduino Uno is measured by building and reading sizes, without a board; each approved change becomes a backlog item in the release of the stage it affects; the cost is measured on Linux only, as a Grizzly to C ratio. No ADR: nothing in the system changes, and the decisions on method are in `research.md`.

## Detail

Specification, plan, research, contracts and tasks: `specs/008-risk-prototype/`.
