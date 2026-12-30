---
plan_id: grizzly_replace_searches_the_text_once
project: grizzly
title: replace searches the text once
kind: feature
version: v0.8.0
status: planned
author: LeviGuilherme
created_at: '2026-12-30T07:38:31'
updated_at: '2026-12-30T07:38:38'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-112
milestones:
- name: A
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
status_log:
- at: '2026-12-30T07:38:31'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-30T07:38:38'
  by: LeviGuilherme
  note: Milestone 'A' completed
---

# replace searches the text once

Stage 8 (v0.8.0). Backlog: IMP-112 (IMP-104 stays open with the rest of text_parts). Only the standard library changes (`src/std/text.grz`): no change to the language, the book, the compiler or what `replace` promises, and no check is removed.

## What was measured

text_parts is over its target against C (1.43 and 1.54 times on hosted runners in the v0.7.0 evaluation). By parts, on an Intel Xeon, the best of 15, one program for each operation in Grizzly and in C, over the walk of the lines:

| Part | Grizzly | C |
| --- | --- | --- |
| The walk, three trims and the search for `=` | 0.054 s | 0.035 s |
| `contains` | 0.014 s | 0.009 s |
| The count of words | 0.109 s | 0.117 s |
| `split` with a trim of each part | 0.052 s | 0.026 s |
| `set` and `replace` | 0.101 s | 0.057 s |

`replace` on a `Text<N>` searches the text twice and copies it three times: `growth` finds every `from` to know the size, the text moves to the end of that space, and `change` finds every `from` again while it writes the pieces back. The C version searches once and copies once.

## What changes (src/std/text.grz)

1. **No search only to know the size.** When `to` is longer than `from`, `room` of `Text<N>` takes the most the text can grow, `count / from.len()` times the difference (no more than `most` times), and when that fits in the capacity it is the space `change` works in. `growth` counts, as today, only when that bound does not fit, so a text that fits by counting is still changed and one that does not still gives `Full` with nothing changed.
2. **Nothing moves when there is nothing to change.** `change` looks for the first `from` before it moves the text; when there is none, it returns at once. Today a text without the word is searched twice.
3. **The first one found is not looked for again.** `change` starts its loop with the position it already has.

`Text` with an allocator keeps `growth`, since the bound would make it ask the allocator for memory it may not use; it gains points 2 and 3.

Prototype of the three, here, the best of 15:

| Program | `dev` | Prototype | C |
| --- | --- | --- | --- |
| `set` and `replace` over the walk | 0.101 s | 0.068 s | 0.058 s |
| text_parts | 0.342 s | 0.315 s | 0.234 s |

Hosted runners of 2026-12-30, 10 runs, each against the C version on the same machine. The four runs fell on four processors, so no pair is on the same one; the pull request measures again until one is:

| Build | Processor | Grizzly | C | Times C | Rust |
| --- | --- | --- | --- | --- | --- |
| dev | AMD EPYC 7763 | 0.344 s | 0.224 s | 1.53 | 0.434 s |
| dev | AMD EPYC 9V45 | 0.166 s | 0.134 s | 1.24 | 0.194 s |
| prototype | AMD EPYC 9V74 | 0.283 s | 0.233 s | 1.21 | 0.393 s |
| prototype | Intel Xeon 6973P-C | 0.203 s | 0.179 s | 1.14 | 0.291 s |

## Risks

- **The bytes after the content must stay zero**: `change` already zeroes from what it wrote to the end of the space when the text moved; with a space larger than the result it zeroes more bytes, the same path as today. A case checks it.
- **A text where the word appears and the bound is much larger than the result** moves farther and zeroes more: a `Text<N>` is small by its nature, and the measurement covers the common case.
- **`Text<N>` at compile time** (the branch of stage 8 runs these functions in the compiler): the change uses only `mem.find`, `mem.copy` and `mem.as_text`, which exist there.

## Cases and documents

- `tests/etapa-6/pass/p81_replace_at_every_edge.grz`: `replace` and `replace_first` on a `Text<N>` and on a `Text` with an allocator, with the word absent, once, many times, at both ends, with `to` shorter, equal and longer, at the exact capacity, one byte over it (`Full`, nothing changed), a bound that does not fit with a count that does, and a text that grows again over the bytes a shorter result left. Its output is the same with the library as it was.
- The cases there are of `replace` pass as they are.

## Milestone A

All of the above in one pull request into `dev`, with text_parts measured on hosted runners before and after.
