---
plan_id: grizzly_a_map_that_grows_rebuilds_its_table_half_as_often
project: grizzly
title: A map that grows rebuilds its table half as often
kind: feature
version: v0.8.0
status: planned
author: LeviGuilherme
created_at: '2026-12-29T00:18:51'
updated_at: '2026-12-29T00:18:55'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-105
milestones:
- name: A
  done: true
  done_at: '2026-12-29'
  by: LeviGuilherme
status_log:
- at: '2026-12-29T00:18:51'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-29T00:18:55'
  by: LeviGuilherme
  note: Milestone 'A' completed
---

# a map that grows rebuilds its table half as often

Stage 8 (v0.8.0): the candidate of v0.7.0 was measured without it. Backlog: IMP-105; what was found on the way is IMP-106.

## What was found

map_lookup fills a map of 5000 pairs from empty, looks up 6000 keys and removes 10, a thousand times. On the hosted runners Grizzly is behind Blood on every processor, a little on AMD and a lot on Intel:

| Processor | Grizzly | Blood | Rust |
| --- | --- | --- | --- |
| Xeon 6973P-C | 0.077 s | 0.030 s | 0.132 s |
| EPYC 9V45 | 0.029 s | 0.023 s | 0.112 s |
| EPYC 9V74 | 0.042 s | 0.037 s | 0.160 s |
| EPYC 7763 | 0.075 s | 0.057 s | 0.197 s |

The machine of this study is an Intel Xeon and repeats the hosted Xeon: 0.076 s. With `reserve(5000)` before the puts the same program takes 0.028 s, Blood's time. So the lookups are not the loss: growing is. Stopwatches in the generated C, in millions of cycles for the thousand rounds (best of 25):

| Part | Growing | Room reserved |
| --- | --- | --- |
| Whole program | 154 | 53 |
| The 5000 puts, without the rebuilds | 73 | 27 |
| Rebuilding the table (12 times a map) | 55 | 0 |
| The 6000 lookups and 10 removes | 26 | 24 |

Two causes, both in how full the table is:

1. **The table is rebuilt at every doubling.** A map of 5000 pairs places 8188 pairs again on the way.
2. **A put into a table that is 25% to 50% full costs 15 cycles, against 6 in a table under 30%.** Each collision is one more turn of the search loop, and the processor cannot predict it: about 20 cycles for each. The count of probes is what theory says (1.4 for each search), so the hash is not the problem. Blood, Rust and Go do not pay this because they compare a group of 16 control bytes in one step, without a jump for each slot.

What did not work, measured: keeping bits of the hash in each slot beside the place (the search does more work in every case and the overhead of growing stays the same: 0.105 s); placing the pairs of a rebuilt table without comparing keys (no gain).

## Change

In `src/std/map.grz`, form with an allocator, `resize`: when the table must grow it is made four times larger and not two, and when the pairs' block doubles and the table still has two slots for each pair, the table is kept as it is. So the table is rebuilt at every other doubling (2728 pairs placed again and not 8188 for a map of 5000), and half of the puts go into a table between 12% and 25% full.

Measured here with the change as a prototype (best of 25, a thousand rounds):

| Pairs in each map | Today | With the change |
| --- | --- | --- |
| 600 | 0.006 s | 0.005 s |
| 1250 | 0.011 s | 0.008 s |
| 2500 | 0.030 s | 0.018 s |
| 3500 | 0.048 s | 0.024 s |
| 5000 (map_lookup) | 0.076 s | 0.040 s |

A map with the room reserved is unchanged (0.028 s), and the 13 cases of maps in the acceptance suite pass with the prototype.

**The cost is memory.** The table has from 2 to 8 slots of 4 bytes for each pair, where today it has from 2 to 4: right after a rebuild a map of `u32` to `u32` uses up to 48 bytes a pair and not 32, and about a quarter more on average. Lookups, the order of the walk (ADR-0044), `remove` and the form with a capacity in the type do not change.

Acceptance: a `pass/` case that grows a map through several rebuilds with removes between them and checks every pair and the order of the walk; the existing cases stay as they are. `docs/architecture/runtime.md` or the page of the library that describes the map gets the new rule, and Chapter 16 only if it states the size of the table.

## Stop rule

On the hosted runners, same processor for both: map_lookup at least 25% faster than `dev` on Intel and not slower on AMD, and no other program slower by more than 2% that is not code placement. If not, the change is not merged and the measure is recorded.

## What this does not close

This halves the distance to Blood on Intel (0.040 s against 0.030 s expected) and may pass it on AMD, which only the hosted table can say. Passing Blood everywhere needs the search without a jump for each slot, which is a table of another kind: a group of slots compared at once, with a helper in the C runtime for each processor family. That is a design of its own (the earlier try with control bytes read memory three times for each search and was dropped), and stays on the radar as the next step if this one measures well.

## Found on the way, for a separate item

The runtime asks the C library to keep up to 1 MiB of the heap (ADR-0059). That call also turns off the library's own rule that stops handing large blocks back to the system, so a block of 128 KB or more is mapped and unmapped at every use: a list of 40000 `u64` built a thousand times takes 0.076 s, and 0.021 s when the library keeps such blocks. No program of the suite is hit today. Proposal: set the limit for mapped blocks beside the other, in the same call, and measure the memory a program keeps.
