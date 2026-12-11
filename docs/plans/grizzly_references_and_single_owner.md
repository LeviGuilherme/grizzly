---
plan_id: grizzly_references_and_single_owner
project: grizzly
title: References and single owner
kind: feature
version: v0.2.0
status: in_progress
author: LeviGuilherme
created_at: '2026-12-11T02:22:51'
updated_at: '2026-12-11T02:29:44'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-008
- FEAT-009
- FEAT-010
- FEAT-011
- FEAT-012
spec_dir: specs/006-references-single-owner
milestones:
- name: Slices and str
  done: false
- name: ref and const ref
  done: false
- name: The two rules of references
  done: false
- name: Single owner
  done: false
- name: Structs and methods
  done: false
- name: Bounds and rotations
  done: false
- name: Book and docs
  done: false
status_log:
- at: '2026-12-11T02:22:51'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-11T02:29:10'
  by: LeviGuilherme
  status: draft
  note: Plan updated
- at: '2026-12-11T02:29:44'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-11; implementation started.
---

# References and single owner

## Goal and decisions

Stage 2 of the roadmap, release v0.2.0: slices and `str`, `ref` and `const ref` with the two rules of references, single owner and move with a minimal `std.fs`, methods and named arguments, `E0210`, `rotl` and `rotr`, and the bounds-check removal Chapter 6 promises (FEAT-008 to FEAT-012). `probe` and `ring-buffer` run as the book shows. The owner answered the two open points on 2026-12-11 (spec Clarifications). New ADR-0011: references and moves are checked by a phase over the typed tree, with loans that live while a variable holding them is live.

## Detail

Specification, plan and tasks: `specs/006-references-single-owner/`.
