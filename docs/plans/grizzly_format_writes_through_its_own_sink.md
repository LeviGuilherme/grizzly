---
plan_id: grizzly_format_writes_through_its_own_sink
project: grizzly
title: format writes through its own sink
kind: feature
version: v0.7.0
status: planned
author: LeviGuilherme
created_at: '2026-12-28T06:18:50'
updated_at: '2026-12-28T06:18:54'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-097
milestones:
- name: The sink of the statement
  done: true
  done_at: '2026-12-28'
  by: LeviGuilherme
status_log:
- at: '2026-12-28T06:18:50'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-28T06:18:54'
  by: LeviGuilherme
  note: Milestone 'The sink of the statement' completed
---

# Plan: format writes through its own sink

Stage 7 (v0.7.0). No change to the language or the book. Follows IMP-094; approved by the owner on 2026-12-28. Backlog: IMP-097.

## What was measured

text_build on `dev` after IMP-094 (callgrind, 400 000 items): 152 instructions for each item.

| Where | Instructions per item |
| --- | --- |
| Writing the number and the comma into the small text (`grz_print_u`, `grz_out`) | 64 |
| The `format` statement itself (buffer, copy into the text, result) | 20 |
| The two appends, their checks and copies | about 55 |
| The loop | about 13 |

Every write of `format` goes through `grz_sink`, a pointer the whole program shares. The C compiler cannot keep the sink's length, room and count in registers, because each byte written may, for all it knows, change the pointer; so every piece reads and writes them in memory and tests again whether the sink is there.

## Prototype

In the generated C of text_build, by hand: the pieces of `format` are written with functions that receive the sink of that statement (`grz_put_u(&sink, v)`, `grz_put(&sink, ",", 1)`) and the shared pointer is not touched.

| Measure | dev | prototype |
| --- | --- | --- |
| Instructions per item | 152 | 100 |
| text_build here (best of 15, interleaved) | 0.138 s | 0.122 s |

On the hosted runner text_build is at 0.156 s against 0.105 s of Blood and 0.190 s of Rust. A gain of 12% leaves about 0.137 s: further ahead of Rust, still behind Blood.

## Change

1. Runtime: `grz_put` and `grz_put_u`, `grz_put_s`, and the others of the printing family, receive the sink. `grz_out` and the `grz_print_*` of today stay for `print`, `println` and for values printed by a function of the program.
2. Emitter: in `format` into a text, each piece whose printing is the runtime's (literal text, integers, bool, rune, str, floats) is emitted with the sink of the statement. When a piece is printed by a function of the program, the statement is emitted as today, with the shared pointer.
3. Acceptance: a case in `pass/` that formats every kind of piece into a short text, a long text and a text with an allocator, with the text that does not fit, and compares with the same values printed.

## Stop rule

If the hosted table does not show text_build at least 8% faster, or any program slower by more than 2% that is not code placement (checked as in IMP-094), or an executable more than 5% larger, the change is not merged and the measure is recorded in the backlog.

## After this

What is left against Blood is spread thin: the checked sums and slices of the two appends (about 25 instructions) and the digits. The next measure is IMP-095, the formatted append straight into the growing text, which starts in the book.
