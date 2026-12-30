---
plan_id: grizzly_a_channel_operation_that_does_not_wait_takes_a_short_path
project: grizzly
title: A channel operation that does not wait takes a short path
kind: feature
version: v0.8.0
status: planned
author: LeviGuilherme
created_at: '2026-12-30T02:43:09'
updated_at: '2026-12-30T02:43:11'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-109
milestones:
- name: A
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
status_log:
- at: '2026-12-30T02:43:09'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-30T02:43:11'
  by: LeviGuilherme
  note: Milestone 'A' completed
---

# A channel operation that does not wait takes a short path

Stage 8 (v0.8.0). Backlog: IMP-109. No change to the language or the book, and no check is removed.

## What was measured

After IMP-108, on hosted runners of 2026-12-29, Blood is still ahead in two programs of tasks:

| Program | Processor | Grizzly | Blood | Go |
| --- | --- | --- | --- | --- |
| counter_server | AMD EPYC 9V74 | 0.169 s | 0.152 s | 0.220 s |
| counter_server | Intel Xeon 8573C | 0.245 s | 0.227 s | 0.323 s |
| task_workers | Intel Xeon 8573C | 0.395 s | 0.375 s | 0.436 s |

Samples of counter_server here (Intel Xeon): 24% in `grz_select`, 6% reading the clock, 11% in the lock of the output, and the rest in the program's own work (reading, the map, the store). Two things in the path of a channel:

1. **A `send` or a `receive` alone goes through `grz_select`** as a `select` of one case: about 220 instructions for an operation that, most times, finds room or a value at once. `grz_select` draws the first case, chooses the text of the wait, and goes through its cases in loops made for several.
2. **A `select` with a case of time reads the clock at each pass**, half of the times before it looks at the channel, even when the channel has a value. In counter_server and sensor_pipeline the time is a second or an hour away, and the clock is read a million times.

## What changes (src/rt/grz_sched.c)

1. `grz_chan_wait` tries the operation under the lock of the channel first (`grz_chan_move`, `grz_chan_tell`), as `grz_chan_try` does, and answers at once when it is done or when the other side is gone. Only an operation that has to wait goes on to `grz_select`, which does what it does today. Not in the build of `grizzly test --schedules`, where each step is one choice of the order.
2. Each thread keeps the last time it read. A case of time whose moment is after it is not ready by that reading; the thread reads the clock again once in 16 such looks. A case is never taken before its time. It may be taken late only while a channel of the same `select` has something at every pass, and then by the few passes until the next reading: a `select` that finds nothing ready reads the clock before it waits, and its time goes to the heap of times, which wakes it at the moment as today.

Prototype of the two, here, the best of 10:

| Program | Today | Short path | Short path and clock |
| --- | --- | --- | --- |
| counter_server | 0.300 to 0.308 s | 0.285 s | 0.268 to 0.284 s |
| task_workers | 0.501 to 0.552 s | 0.440 s | 0.450 to 0.465 s |
| sensor_pipeline | 0.621 to 0.634 s | 0.610 s | 0.513 to 0.543 s |
| task_ping | 0.372 to 0.419 s | 0.357 s | 0.363 to 0.372 s |

## Tests

- Every case of tests/etapa-7 passes as it is, with the sanitizers and in the repeated runs of CI.
- A new case, `tests/etapa-7/pass/p47_a_channel_that_is_never_empty_and_a_time.grz`: a `select` with a channel that always has a value still takes a `Ticker` and never a `Timer` of an hour; a `send` to a channel whose receiver is gone and a `receive` from one whose senders are gone answer at once; after a wait for a time, an earlier time has come.

## Stop rule

counter_server and task_workers at least 5% faster than `dev` on the same hosted processor, and no other program of tasks slower by more than 3%, over two pairs of runs. Whether that puts counter_server ahead of Blood on every processor is reported as measured.

## Not in this plan

- The lock of the output at each line (11% of counter_server): the C library locks its file at each write, and the functions that do not lock have another name on each system. Kept for a study of its own.
