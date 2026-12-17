---
plan_id: grizzly_generics_and_collections
project: grizzly
title: Generics and collections
kind: feature
version: v0.4.0
status: completed
author: LeviGuilherme
created_at: '2026-12-15T13:58:12'
updated_at: '2026-12-16T05:15:33'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-020
- FEAT-021
- FEAT-022
- FEAT-023
- IMP-020
- IMP-021
spec_dir: specs/015-generics-and-collections
milestones:
- name: Templates
  done: true
  done_at: '2026-12-15'
  by: LeviGuilherme
- name: Interfaces and dyn
  done: true
  done_at: '2026-12-15'
  by: LeviGuilherme
- name: Collections with a capacity
  done: true
  done_at: '2026-12-15'
  by: LeviGuilherme
- name: Text to number
  done: true
  done_at: '2026-12-15'
  by: LeviGuilherme
- name: Allocators
  done: true
  done_at: '2026-12-16'
  by: LeviGuilherme
- name: Origins of references
  done: true
  done_at: '2026-12-16'
  by: LeviGuilherme
- name: Book editors performance and docs
  done: true
  done_at: '2026-12-16'
  by: LeviGuilherme
status_log:
- at: '2026-12-15T13:58:12'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-15T14:02:40'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-15T14:06:17'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-15, with the standard library written in Grizzly, sorting in this stage, and the new codes E0706 and E0707; implementation started.
- at: '2026-12-15T16:00:18'
  by: LeviGuilherme
  note: 'Milestone ''Templates'' completed: Merged into dev'
- at: '2026-12-15T18:35:16'
  by: LeviGuilherme
  note: 'Milestone ''Interfaces and dyn'' completed: Merged into dev'
- at: '2026-12-15T22:41:07'
  by: LeviGuilherme
  note: 'Milestone ''Collections with a capacity'' completed: List, Text and Map with a capacity, written in Grizzly, merged into dev'
- at: '2026-12-15T23:56:46'
  by: LeviGuilherme
  note: 'Milestone ''Text to number'' completed: T.parse, T.parse_base and bool.parse, also on types with a range, merged into dev'
- at: '2026-12-16T02:26:32'
  by: LeviGuilherme
  note: 'Milestone ''Allocators'' completed: Merged in PR 83: std.mem with the arena and the heap, collections with an allocator, and the fixes of the review.'
- at: '2026-12-16T04:18:11'
  by: LeviGuilherme
  note: 'Milestone ''Origins of references'' completed: Merged in PR 84: from, E0506 and E0508, and the fixes of the review.'
- at: '2026-12-16T05:15:33'
  by: LeviGuilherme
  note: 'Milestone ''Book editors performance and docs'' completed: PR 86'
- at: '2026-12-16T05:15:33'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Generics and collections

## Goal and decisions

The language part of stage 4 of the roadmap (`specs/roteiro.md`), release v0.4.0: Chapters 15 to 18 of the book. Templates with type and value parameters, interfaces with `extend`, `dyn` and `from` (FEAT-020), `List`, `Text` and `Map` (FEAT-021), arenas and `mem.heap` (FEAT-022), and text to number conversion (FEAT-023), with a performance note for every new feature (IMP-020) and the compiler kept translatable to Grizzly (IMP-021). The programs `registry` and the `wire` queue run as the book shows. The proofs IMP-005, IMP-013 and IMP-014 are the stage's second plan, as the owner decided on 2026-12-15.

Design decisions with alternatives are in `research.md` (R1 to R21); three new ADRs: ADR-0025 (templates checked once and emitted per instance), ADR-0026 (the standard library written in Grizzly and embedded in the compiler) and ADR-0027 (a collection with an allocator is a reference to it). Two rules of Chapter 14 that stage 1 did not build (`E0304`, `E0507`) arrive here.

## Detail

Specification, plan, research, data model, contracts, performance notes, quickstart and tasks: `specs/015-generics-and-collections/`.
