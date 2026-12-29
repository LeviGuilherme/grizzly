---
plan_id: grizzly_elements_of_a_local_array
project: grizzly
title: The elements of a local array keep their range
kind: feature
version: v0.7.0
status: planned
author: LeviGuilherme
created_at: '2026-12-28T20:19:28'
updated_at: '2026-12-28T20:21:43'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-103
milestones:
- name: The range of the elements
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
status_log:
- at: '2026-12-28T20:19:28'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-28T20:21:43'
  by: LeviGuilherme
  note: Milestone 'The range of the elements' completed
---

# Plan: the elements of a local array stay in the range of what is written to them

Stage 7 (v0.7.0). Approved by the owner on 2026-12-28. Backlog: IMP-103, from the study of IMP-096.

## What was found

loop_runtime sums `values[order[i]]`: the position comes from another array, so Grizzly keeps the check. On a hosted runner (EPYC 9V74) Grizzly takes 0.515 s, C 0.434 s and Blood 0.423 s; Rust, which also keeps the check, 0.561 s.

**How Blood does it.** Its prover (`compiler/prove/domain/walk.blood`, `slot_elem_span`) walks each function twice. The first walk joins, for each local array that only the function itself writes, the range of every value stored into it, starting from the value it is created with. The second walk gives that range to every element read from the array. In loop_runtime every element of `order` is written from `(i * 389) % 1024`, so each one is in 0..1024, and `values[order[i]]` needs no check. The check is not skipped: it is proved.

**What it is worth here.** In the C that Grizzly generates for loop_runtime, with that one check removed by hand, the inner loop is the same machine code as C's:

| Build (here, best of 25, interleaved) | Time |
| --- | --- |
| C | 0.395 s |
| Grizzly today | 0.447 s |
| Grizzly without the check that would be proved | 0.382 s |

## Change

Grizzly's bounds pass already does this for the private fields of a struct: it finds candidate ranges, checks every write against them and then trusts the reads (`src/bounds.rs`, `fields`). The same idea goes to the elements of a local array:

1. **Candidates.** A local array of integers (`T[N]`) declared in the function and only read and written by position there: never given by reference, never passed to a call, never copied whole into from another value, never sliced for writing.
2. **The range.** The join of the value it starts with (`{}` is zero, or the values listed) and of the range the pass already knows for every value written by `a[i] = v` and `a[i] op= v`. A write whose value has no known range leaves the array with no range.
3. **The reads.** `a[i]` of such an array has that range, and everything the pass already does with a range follows: a position, a sum that always fits, a remainder.
4. Nothing changes for an array that leaves the function in any way; no check is dropped without the proof.

The book: Chapter 6 names the cases where a check costs nothing. If this case is not covered by what it says today, it gets a sentence there first, with its translations.

Acceptance: `pass/` cases for an array of positions filled by a remainder, by a mask and by listed values, each read as a position, with the generated C showing no check (as the existing cases of proved positions do); `trap/` cases where the proof must not hold: one write out of range, a write through a reference, an array passed to a function that changes it, each still trapping `bounds` at its line.

## Stop rule

If the hosted table does not show loop_runtime within 3% of C, or any program slower by more than 2% that is not code placement, or compile time of the suite up by more than 5%, the change is not merged and the measure is recorded in IMP-096.

## Not in this plan

Arrays inside structs, slices, lists and maps of positions: each needs its own proof of who writes, and is recorded as a follow-up if this one measures well.
