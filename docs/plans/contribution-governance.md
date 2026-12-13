---
plan_id: contribution-governance
project: grizzly
title: Contribution governance
kind: feature
version: null
status: completed
author: LeviGuilherme
created_at: '2026-12-13T22:01:39'
updated_at: '2026-12-13T22:07:04'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-003
spec_dir: specs/007-contribution-governance
milestones:
- name: Protection
  done: true
  done_at: '2026-12-13'
  by: LeviGuilherme
- name: Conformance check
  done: true
  done_at: '2026-12-13'
  by: LeviGuilherme
- name: Architecture
  done: true
  done_at: '2026-12-13'
  by: LeviGuilherme
- name: Documentation
  done: true
  done_at: '2026-12-13'
  by: LeviGuilherme
status_log:
- at: '2026-12-13T22:01:39'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-13T22:01:48'
  by: LeviGuilherme
  status: planned
  note: Plan updated
- at: '2026-12-13T22:01:55'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-13T22:07:03'
  by: LeviGuilherme
  note: Milestone 'Protection' completed
- at: '2026-12-13T22:07:03'
  by: LeviGuilherme
  note: Milestone 'Conformance check' completed
- at: '2026-12-13T22:07:03'
  by: LeviGuilherme
  note: Milestone 'Architecture' completed
- at: '2026-12-13T22:07:04'
  by: LeviGuilherme
  note: Milestone 'Documentation' completed
- at: '2026-12-13T22:07:04'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Contribution governance

## Goal and decisions

Nothing reaches `dev` or `main` without a pull request approved by the owner and green CI; force pushes and deletions are refused for everyone. Every pull request declares its path of the protocol, and a conformance check in CI requires the documentation that path needs (spec folder and plan for a full-path change, a backlog item for a short-path change, an ADR or the compiler page for a new module, the contributor agreement sentence on a first contribution). A test enforces the phase order of ADR 0001. The decision is recorded in ADR 0013.

## Backlog items

- IMP-003 Contribution governance

## Specification

`specs/007-contribution-governance/` (spec, plan, research, data model, contract, quickstart, tasks).

## Milestones

1. Protection: rulesets and code owners.
2. Conformance check: script, tests, workflow, template.
3. Architecture: phase test.
4. Documentation: CONTRIBUTING.md, ADR 0013, compiler page, manual test, constitution.
