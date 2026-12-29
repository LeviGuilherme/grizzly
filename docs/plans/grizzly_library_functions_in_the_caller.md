---
plan_id: grizzly_library_functions_in_the_caller
project: grizzly
title: Library functions in the caller
kind: feature
version: v0.7.0
status: completed
author: LeviGuilherme
created_at: '2026-12-27T18:40:38'
updated_at: '2026-12-28T19:26:33'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-093
- IMP-094
spec_dir: specs/033-library-functions-in-the-caller
milestones:
- name: Map lookups
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Text appends
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
status_log:
- at: '2026-12-27T18:40:38'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-27T19:12:05'
  by: LeviGuilherme
  note: Milestone 'Map lookups' completed
- at: '2026-12-27T19:14:24'
  by: LeviGuilherme
  note: Milestone 'Text appends' completed
- at: '2026-12-28T19:26:33'
  by: LeviGuilherme
  status: completed
  note: Both milestones merged into dev
---

# Plan: small library functions are placed in their caller

Approved by the owner on 2026-12-27. Backlog: IMP-093 (the map with an allocator), rewritten with what was measured; IMP-094 for the texts afterwards. Target: v0.7.0.

## Why

After the heap that keeps its memory (ADR-0059), map_lookup takes Grizzly 0.053 s on a hosted runner against 0.037 s for Blood. What is left is in the lookups: with the room reserved, the 6000 lookups of each round cost Grizzly about three times what they cost Blood.

The map with control bytes was measured again with `trailing_zeros` and with one walk for each put (branch `feat/032-map-control-bytes-v2`). Locally, 1000 rounds: the whole program growing takes 79 ms against 96 ms of today's map, but with the room reserved it takes 55 ms against 36 ms. It reads memory three times for each search (control bytes, table, pairs) where today's map reads twice. It is not at or under today's map in every part, so by the rule of its plan it stops.

Today's map loses somewhere simpler: `get` is a call. The C compiler does not place it in the caller on its own, so each lookup pays the call, six registers saved and restored, and the key passed through memory. Measured on the generated C of the program with the room reserved, built as the driver builds it:

| | Clang | GCC |
| --- | --- | --- |
| Today | 36 ms | 51 ms |
| `get` and the search placed in the caller | 24 ms | 46 ms |

The executable does not grow (21 960 bytes before, 21 912 after).

## What changes

1. An attribute that only the standard library may use, `@inline`, beside the ones it already has (`@walk`, `@release`, `@sequence`). A function marked with it is emitted with the instruction to the C compiler to place it in every caller (Clang and GCC both have it). It is not part of the language: a program cannot write it, and the book does not change.
2. The lookups of the map with an allocator are marked: `get`, `find`, `edit`, `has` and the search they share.
3. Measured on a hosted runner, the whole suite beside Blood and Rust, with the size of each executable. A function stays marked only where it measures a gain and no program grows by more than a few percent.
4. With the same attribute, the fast path of appending to a text (IMP-094) is measured next, in its own pull request.

## Records

- IMP-093 is rewritten: the control bytes stopped, with the numbers above; what goes on is the lookup in the caller and the map that starts with room for 16 pairs.
- A decision record: how the library asks for a function in its caller, with the alternatives (leave it to the C compiler; a size rule inside the compiler with no attribute; an attribute any program may write).
- The compiler page and the acceptance suite: a case that a program cannot write `@inline`.

## Risks

- A function placed in many callers makes the executable larger. The size of every program of the suite is in the report, and the mark is taken off where it costs.
- GCC gains less than Clang here (Clang is the reference compiler); both are measured.

## Not in this plan

Pairs kept inside the table, as Blood and Rust do: it changes the order in which a map is walked and ADR-0044, and stays as an idea in IMP-093.
