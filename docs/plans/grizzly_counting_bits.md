---
plan_id: grizzly_counting_bits
project: grizzly
title: Counting bits and the map with control bytes
kind: feature
version: v0.7.0
status: completed
author: LeviGuilherme
created_at: '2026-12-27T14:54:26'
updated_at: '2026-12-28T19:26:32'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-119
- IMP-093
spec_dir: specs/032-counting-bits
milestones:
- name: Counting bits
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Map with control bytes
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
status_log:
- at: '2026-12-27T14:54:26'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-27T14:54:30'
  by: LeviGuilherme
  note: Milestone 'Counting bits' completed
- at: '2026-12-27T18:57:02'
  by: LeviGuilherme
  note: Milestone 'Map with control bytes' completed
- at: '2026-12-28T19:26:32'
  by: LeviGuilherme
  status: completed
  note: Both milestones merged into dev
---

# Plan: counting bits, and the map with control bytes after it

Approved by the owner on 2026-12-27. Backlog: FEAT-119 for the three methods; IMP-093 for the map. Target: v0.7.0, in two pull requests.

## Why

The prototype of the map with control bytes (branch `feat/032-map-control-bytes`) looks at 1.04 groups for each search and grows for less (42 ms against 53 ms), but each search costs 66 instructions against 45 in today's map. Of those, 17 only find which of the eight bytes agreed, with tests and shifts, because Grizzly has no operation that finds the first bit set. Blood, Rust and Go do it in one instruction of the processor.

## Milestone 1: three methods of every integer type (a change to the language)

| Method | Gives | Of zero |
| --- | --- | --- |
| `x.trailing_zeros()` | How many zero bits come before the lowest bit set | The width of the type |
| `x.leading_zeros()` | How many zero bits come above the highest bit set | The width of the type |
| `x.count_ones()` | How many bits are set | 0 |

- They never fail and have no check, like `rotl` and `rotr`: every value has an answer, zero included (ADR-0060).
- The result is a `u32`.
- It starts in the book: Chapter 4, after the bits by name, with its translations.
- In the compiler they join the six bit methods that exist: one entry each in the table of methods (`BitOp` in `src/tast.rs`), the type rule (`src/check/given.rs`), the C that is generated (`src/emit/expressions.rs`), the functions of the runtime over the builtins of Clang and GCC (`src/rt/grz_rt.h`) and the completion of the editor (`src/complete.rs`).
- Acceptance: `tests/etapa-1/pass/p18_counting_bits.grz` with every width, zero and the top bit, and three cases in `fail/` (the method on a value that is not an integer, an argument given, the result put in a smaller type).

## Milestone 2: the map with control bytes, taken up again

1. The search finds the byte with `trailing_zeros` and is generated in the caller.
2. Measured in parts on a hosted runner against Blood and Rust before anything else. It goes on only if it is at or under today's map in every part.
3. The acceptance case `p32_a_map_with_no_memory_to_grow` pins the sizes of the old blocks ("full at 8"). The new sizes change that number; the case is the owner's to decide, and no other case changes.

## Risks

- Even with one instruction for the byte, the search may stay over today's 45 instructions. Milestone 2 stops there if so, and the three methods stay, since they are what the people who write systems code expect of an integer.
- The methods are a new surface of the language to keep for good: three names, no rule beside them.

## Not in this plan

The heap that keeps its memory (IMP-092, ADR-0059) has its own pull request.
