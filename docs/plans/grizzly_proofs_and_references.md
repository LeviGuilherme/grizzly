---
plan_id: grizzly_proofs_and_references
project: grizzly
title: Proofs and references
kind: feature
version: v0.4.0
status: completed
author: LeviGuilherme
created_at: '2026-12-16T05:19:37'
updated_at: '2026-12-19T03:40:29'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- BUG-008
- BUG-009
- IMP-005
- IMP-013
- IMP-014
- BUG-010
- BUG-011
- BUG-013
spec_dir: specs/016-proofs-and-references
milestones:
- name: Blocks end their variables
  done: true
  done_at: '2026-12-17'
  by: LeviGuilherme
- name: Elements taken out of a collection
  done: true
  done_at: '2026-12-18'
  by: LeviGuilherme
- name: Remainders and early exits
  done: true
  done_at: '2026-12-18'
  by: LeviGuilherme
- name: Ranges of private fields
  done: true
  done_at: '2026-12-18'
  by: LeviGuilherme
- name: Facts for Clang
  done: true
  done_at: '2026-12-19'
  by: LeviGuilherme
- name: Performance and docs
  done: true
  done_at: '2026-12-19'
  by: LeviGuilherme
- name: Views into elements
  done: true
  done_at: '2026-12-19'
  by: LeviGuilherme
status_log:
- at: '2026-12-16T05:19:37'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-16T05:19:51'
  by: LeviGuilherme
  status: planned
  note: Plan updated
- at: '2026-12-16T05:19:58'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-16T05:35:38'
  by: LeviGuilherme
  status: in_progress
  note: Plan updated
- at: '2026-12-17T15:56:13'
  by: LeviGuilherme
  note: 'Milestone ''Blocks end their variables'' completed: PR 88'
- at: '2026-12-18T20:07:54'
  by: LeviGuilherme
  status: in_progress
  note: Plan updated
- at: '2026-12-18T20:23:25'
  by: LeviGuilherme
  status: in_progress
  note: Plan updated
- at: '2026-12-18T20:33:45'
  by: LeviGuilherme
  note: 'Milestone ''Elements taken out of a collection'' completed: Completed via PR #89'
- at: '2026-12-18T20:44:30'
  by: LeviGuilherme
  note: 'Milestone ''Remainders and early exits'' completed: Completed via PR #90'
- at: '2026-12-18T20:51:36'
  by: LeviGuilherme
  note: 'Milestone ''Ranges of private fields'' completed: Completed via PR #91'
- at: '2026-12-18T21:03:54'
  by: LeviGuilherme
  status: in_progress
  note: Plan updated
- at: '2026-12-19T03:09:04'
  by: LeviGuilherme
  note: 'Milestone ''Facts for Clang'' completed: Completed via PR #92'
- at: '2026-12-19T03:29:54'
  by: LeviGuilherme
  note: 'Milestone ''Performance and docs'' completed: Completed via PR #93'
- at: '2026-12-19T03:40:29'
  by: LeviGuilherme
  note: 'Milestone ''Views into elements'' completed: Completed via PR #94'
- at: '2026-12-19T03:40:29'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Proofs and references

## Goal and decisions

This is the second plan of stage 4 of the roadmap, release v0.4.0, as the owner decided on 2026-12-15. It has two parts.

The two reference bugs found during the first plan come first, as bugs do:

- **BUG-008**: a reference into an inner block is checked when the block ends, and a later use is refused with `E0504`.
- **BUG-009**: an element taken out of a collection no longer borrows the collection, so the program is accepted.

Then the proofs that remove checks that cannot fail, with every check that can fail kept:

- **IMP-005**: an index `e % len`, and an index just compared with the length, need no check.
- **IMP-013**: the ranges of private fields are inferred over their module and proven by induction. This lets the queue of Chapter 17 and the ring buffer of Chapter 7 lose their index and overflow checks with the book's code unchanged.
- **IMP-014**: Clang is given the proven facts as assumptions. An assumption is kept only where it is measured not to slow any program down.

The language and the book do not change. The evaluation of the stage (ADR-0022) follows this plan.

Design decisions with alternatives are in `research.md` (R1 to R6). There are two new ADRs:

- **ADR-0028**: the ranges of private fields are inferred over their module.
- **ADR-0029**: proven facts are given to Clang as assumptions.

## Detail

The specification, plan, research, data model, contracts, quickstart and tasks are in `specs/016-proofs-and-references/`.

## Plan approval

Approved by the owner on 2026-12-16. Gate 3 reports `installer/toolchain/llvm.env` as a tracked credential file because of its extension. The file holds only the pinned LLVM version and SHA-256 sums, no secret; the owner accepted the alert.

## Added on 2026-12-18: a view into an element of a list

The review of BUG-009 found BUG-010: `u32[] d = &xs[0].items[0..2]` followed by `xs.clear()` compiled and read freed memory, on `dev` too. The owner chose to fix it in this plan, as a seventh milestone, "Views into elements": a place reached through a position of a slice now borrows what the slice refers to, and the block a `@release` collection owns, as a direct view of the block already did.

The review of the first cut of BUG-010 found more ways to the same hole (a list inside a list, a `Text` of a list shown as `str`, an element lent with its list to one call, a `dyn` of an element, a view through a slice a call returned) and BUG-011, a `for` over a slice expression that held no loan during its body. The owner chose to fix BUG-011 in this milestone too.

## Added on 2026-12-18: the order of the parts of an expression

The review of IMP-014 found BUG-013: `emit` wrote a call of a later part of an expression before the C expression and left an earlier read of memory inline, so `r.head + r.step()` read `head` after the call, against Chapter 4, on `dev` too. The ranges of private fields made it reach a proven position (`r.data[r.head] + r.step()`). It is fixed in the fifth milestone, where it was found.
