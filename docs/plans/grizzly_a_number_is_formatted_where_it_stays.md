---
plan_id: grizzly_a_number_is_formatted_where_it_stays
project: grizzly
title: A number is formatted where it stays
kind: feature
version: v0.8.0
status: planned
author: LeviGuilherme
created_at: '2026-12-29T18:54:39'
updated_at: '2026-12-29T18:54:44'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-107
milestones:
- name: A
  done: true
  done_at: '2026-12-29'
  by: LeviGuilherme
status_log:
- at: '2026-12-29T18:54:39'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-29T18:54:44'
  by: LeviGuilherme
  note: Milestone 'A' completed
---

# A number is formatted where it stays

Stage 8 (v0.8.0). Backlog: IMP-107. No change to the language or the book.

## What was found

text_build writes a number into a `Text<16>` with `format` and appends it, after a word, to a text that grows, ten million times. On a hosted EPYC 9V74 Grizzly takes 0.141 s, Blood 0.105 s and Rust 0.189 s.

**The checks are not the cost.** With every check of `append` taken out by hand from a scratch copy of the generated C, the program runs 18% fewer instructions and takes the same time (0.138 s). Nothing is gained by proving them, so no check is touched by this plan.

**The cost is three copies that wait.** Each part alone is fast, and together they take more than three times the sum of the two:

| Program (here, Intel Xeon, best of 25) | Time |
| --- | --- |
| Only the `format` | 0.021 s |
| Only the two appends, of a number formatted once | 0.021 s |
| `format` and the two appends (text_build) | 0.142 s |

The digits of the number are written two at a time into a small buffer, copied from there to the buffer of the `format`, copied whole from there to the text, and copied from the text to the line. Each copy reads, in one wide read, bytes that were just written by several narrow writes. A processor cannot hand those bytes to the read from the writes on their way, so the read waits until they reach memory, and each round of the loop waits for the one before it. That is three waits for each number.

## Change

1. **Runtime (`src/rt/grz_rt.h`).** A number written into the sink of a `format` has its digits counted first and written straight into the sink, with no buffer between. The digits are counted two at a time, as they are written, and not from the count of the number's bits: with Clang the instruction for that count took as its destination the register that holds the position of the digits, and waiting for that register tied each number to the one before (0.138 s against 0.087 s). One wait less, for every `format` of a number, also into a text that grows.
2. **Compiler (`src/emit/expressions.rs`).** `format` into a text with its capacity in the type writes straight into the text, with no buffer and no copy, when the compiler knows two things: no piece reads the text itself, and the longest result fits. It knows the second by adding the bytes of the literal parts to the most each value can take (10 for a `u32`, 20 for a `u64`, 5 for a `bool`, 4 for a letter). In text_build that is 11 bytes into a `Text<16>`. Every other `format` (a text or a float among the pieces, a piece that reads the target, a result that may not fit) keeps the buffer it has today, so a `format` that does not fit still leaves the text as it was and gives `text.Error.Full`.

The third wait, from the text to the line, stays: it is the copy the program asks for.

Measured here with both changes made by hand in the generated C (best of 25):

| Build | Time |
| --- | --- |
| Today | 0.142 s |
| Digits straight into the sink | 0.091 s |
| And `format` straight into the text | 0.073 s |

With the change in the compiler and the runtime, text_build takes 0.088 s against 0.159 s with Clang and 0.092 s against 0.196 s with GCC, on the same machine on another day.

Blood's 0.105 s on the hosted runner is to Grizzly's 0.141 s there as 0.106 s would be here, so the change should put text_build about 30% ahead of Blood. Only the hosted table can confirm it.

Acceptance: a `pass/` case that formats into texts of exact capacity the smallest and the largest value of every integer type, `true`, `false` and letters of 1 to 4 bytes, between literal parts, and compares each result; a `format` whose longest result does not fit and one whose piece reads the target, each with the result it has today. The existing cases of digits (`p30`), of a format that reads its own text (`p29`) and of every kind of piece (`p74`) stay as they are. `docs/architecture/runtime.md` and the compiler page get the rule.

## Stop rule

On the hosted runners, same processor for both: text_build at least 25% faster than `dev` and ahead of Blood, and no other program slower by more than 2% that is not code placement. If not, the change is not merged and the measure is recorded.

## Not in this plan

- Printing to the output (`io.println`) goes through the C library's buffer and is not changed.
- A formatted append straight into a text that grows (IMP-095), which would take away the small text and the last wait, starts in the book and is a language change of its own.
