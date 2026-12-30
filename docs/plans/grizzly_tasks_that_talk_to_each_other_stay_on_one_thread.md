---
plan_id: grizzly_tasks_that_talk_to_each_other_stay_on_one_thread
project: grizzly
title: Tasks that talk to each other stay on one thread
kind: feature
version: v0.8.0
status: planned
author: LeviGuilherme
created_at: '2026-12-30T01:24:03'
updated_at: '2026-12-30T01:24:08'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-108
milestones:
- name: A
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
status_log:
- at: '2026-12-30T01:24:03'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-30T01:24:08'
  by: LeviGuilherme
  note: Milestone 'A' completed
---

# Tasks that talk to each other stay on one thread

Stage 8 (v0.8.0). Backlog: IMP-108. No change to the language or the book, and no check is removed.

## What was measured

sensor_pipeline (two tasks send 4 000 000 readings through a channel of four places to `main`, which waits with a `select` and a limit of time) on hosted runners of 2026-12-29:

| Processor | Grizzly | Blood | Go |
| --- | --- | --- | --- |
| Intel Xeon 8370C | 1.015 s | 0.682 s | 0.865 s |
| Intel Xeon 6975P-C | 0.972 s | 0.812 s | 0.578 s |
| AMD EPYC 7763 | 0.672 s | 0.774 s | 0.763 s |

Grizzly is ahead on the AMD processor and behind on the two Intel ones.

Here (Intel Xeon, four processors, the best of 10):

| Run | Seconds | Processor time |
| --- | --- | --- |
| Four threads, as today | 1.31 | 3.7 |
| One thread | 0.58 | 0.58 |
| Go, four threads | 1.08 | 1.4 |
| Go, one thread | 0.85 | 0.85 |

On one thread Grizzly is ahead of Go. With four it takes more than twice as long, and three threads are busy for work that fills one. What each part costs, found by taking it out in a scratch copy of the scheduler:

| Scratch run with four threads | Seconds |
| --- | --- |
| As today | 1.31 |
| No thread takes a task from another | 1.07 |
| That, and no other thread is called | 0.61 to 0.77 |

Two causes:

1. **A thread is called for work that is not there.** When `main` receives, it wakes the two senders; the second goes to the slot of the thread and the first to its queue, and a task in the queue calls a thread that rests (`grz_wake`). That thread looks for 20 µs, finds one task in a queue, which it leaves alone, and rests again: 20 000 times in a run. Each call is a system call on the thread that works, and the thread that looks reads, again and again, the words the working thread writes at each message.
2. **A thread that has looked for 15 µs takes the only task of another** (`GRZ_KEEP_NS`). That is right when the other thread is busy with one long task; here the other thread goes through three short tasks in a fraction of that time and would reach the task itself. The task that was taken then sends and receives from another processor: 125 000 tasks taken, 275 000 changes of thread and 720 000 waits for the lock of the channel in a run.

Blood does not have this problem because it has another design: a thread of the system for each task and a channel that sleeps in the system. That design does not keep ten thousand tasks, which Grizzly does (tests/etapa-7 p04), so the answer is in our scheduler, not in theirs.

## What changes (src/rt/grz_sched.c)

1. **Calls that find nothing become rarer.** A thread that looked and rested without a task counts one fruitless call; while the count is not zero only one call in 2, 4, ... up to 256 is made, and a call that finds a task puts the count back to zero. The watcher's call every 10 ms is always made, so work that is really there waits at most that long in the worst case.
2. **The only task of a thread is taken when that thread stays on one task.** The thread that looks remembers the turn of the other thread; it takes its only queued task when the turn has not changed for 5 µs (the other thread is in a long task), and leaves it when the turn changes (the other thread is going through short tasks and will reach it).

Prototype of the two, here, the best of 10:

| Program | Today | Prototype |
| --- | --- | --- |
| sensor_pipeline | 1.31 s | 0.56 s |
| task_start | 0.37 to 0.40 s | 0.38 s |
| task_workers | 0.45 to 0.49 s | 0.50 s |
| task_ping, task_idle, counter_server | no change | no change |

The numbers of task_start and task_workers move by 10% between runs of the same program on this machine, so they are decided on the hosted runners.

## Tests

- Every case of tests/etapa-7 passes as it is, with the sanitizers, and `grizzly test --schedules` is not touched (it runs on one thread).
- A new case, `tests/etapa-7/pass/p46_tasks_that_talk_and_tasks_that_calculate.grz`: three tasks that talk through a channel beside six long calculations, then alone; every value arrives in the order of its sender and every calculation ends with its result.
- The integration round's service under load, since this is the scheduler.

## Stop rule

sensor_pipeline at least 25% faster than `dev` on the same hosted processor and ahead of Blood; task_start, task_workers, task_ping, task_idle and counter_server not slower by more than 3% on the same processor, over two pairs of runs.

## Not in this plan, kept for the next

- counter_server (Blood 24% to 30% ahead): one in four samples is in `grz_select`, which a `send` and a `receive` alone also go through (about 220 instructions each), 6% is reading the clock for the `select` case of time at each pass, and 11% is the lock of the output at each line. A short path for a channel operation that does not wait, and a clock that is read less often, are the next study.
