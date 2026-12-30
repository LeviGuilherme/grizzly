---
plan_id: grizzly_the_record_of_a_task_that_ended_serves_the_next_one
project: grizzly
title: The record of a task that ended serves the next one
kind: feature
version: v0.8.0
status: planned
author: LeviGuilherme
created_at: '2026-12-30T22:22:58'
updated_at: '2026-12-30T22:33:10'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-121
milestones:
- name: A
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
status_log:
- at: '2026-12-30T22:22:58'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-30T22:33:10'
  by: LeviGuilherme
  note: Milestone 'A' completed
---

# Plan: the record of a task that ended serves the next one

Stage 8 (v0.8.0). Backlog: IMP-121. Only the scheduler of the runtime changes (`src/rt/grz_sched.c`): no change to the language, the book, the compiler or the library, and no check is removed.

## What was measured

The whole performance suite of `dev` ran on hosted runners on 2026-12-30 with Blood, 10 runs, on an AMD EPYC 7763 and an Intel Xeon 6975P-C. Grizzly has the smallest executable of every program and the smallest peak of memory of all but one. The one loss that repeats on both machines is the memory of task_start (a thousand tasks that do almost nothing, started and joined, a thousand times):

| task_start | Time | Executable | Peak of memory |
| --- | --- | --- | --- |
| Grizzly, `dev` (AMD EPYC 7763) | 0.164 s | 50 KiB | 4256 KiB |
| Grizzly, `dev` (Intel Xeon 6975P-C) | 0.373 s | 50 KiB | 4766 KiB |
| Blood (AMD EPYC 7763) | 0.295 s | 409 KiB | 2372 KiB |
| Go (AMD EPYC 7763) | 0.243 s | 2339 KiB | 10308 KiB |

## The cause

The record of a task (536 bytes here) comes from `calloc` when the task starts and goes back with `free` when its group is joined. Both are done by the task that owns the group, and that task runs on whichever thread takes it. The C library keeps one reserve of memory for each thread, so over the rounds the reserve of every thread grows until a whole batch of a thousand records fits in it: the map of the running program shows six reserves of about 540 KiB each, where one is in use. The stacks are not the cause: the program maps four to seven in all, since a stack already goes from a task that ended to the next.

## What changes (src/rt/grz_sched.c)

1. **A pile of records that ended.** When a group frees the records of its tasks, each goes to a pile shared by the program, under a lock, instead of to `free`. A task that starts takes a record of its size from the pile before it asks `calloc`, and zeroes it, as `calloc` does.
2. **A limit.** The pile keeps no more than 1 MiB for each of four sizes; what does not fit goes to `free` as today. A program that never starts a task keeps nothing. (The draft said 1 MiB in all. With two sizes of record a thousand tasks of each do not fit in it, and the few records of each round that went back to the C library were enough to make the memory of every thread grow again: 5080 KiB against 2724 KiB with the limit for each size.)
3. **Not under the detectors.** With AddressSanitizer the pile is off, so a record used after its task ended is still seen by the detector in the acceptance suite.
4. Tasks whose stack is inside a block of an allocator (`task.group_in`) already reuse their blocks inside the group and do not change.

Prototype of points 1 and 2 with one size (branch `test/prototype-stack-at-first-run`, to measure only), hosted runners, 10 runs, with Blood:

| task_start | Processor | Time | Executable | Peak of memory |
| --- | --- | --- | --- | --- |
| Grizzly, prototype | AMD EPYC 7763 | 0.174 s | 54 KiB | 2210 KiB |
| Grizzly, prototype | AMD EPYC 9V74 | 0.133 s | 54 KiB | 2212 KiB |
| Grizzly, `dev` | AMD EPYC 7763 (earlier run) | 0.164 s | 50 KiB | 4256 KiB |
| Grizzly, `dev` | Intel Xeon 8573C | 0.353 s | 50 KiB | 4640 KiB |
| Blood | AMD EPYC 7763 | 0.298 s | 409 KiB | 2370 KiB |
| Go | AMD EPYC 7763 | 0.241 s | 2339 KiB | 10258 KiB |

The peak goes below Blood's. task_ping, task_workers and task_idle keep their time and their memory (1572, 1704 and 92708 KiB). The executable of a program with tasks grows 4 KiB.

## Risks

- **Time**: the pile has one lock for the program. The prototype is at 0.174 s where an earlier run of `dev` on the same processor took 0.164 s, inside what two runs differ by (0.0097 s); the pull request measures both on the same processor, with Blood, and if the time is worse the pile goes inside the group first (a record of the group's own ended tasks, no shared lock).
- **Memory kept**: up to 4 MiB, 1 MiB for each size, stays with the program after a burst of tasks. task_idle (20,000 tasks asleep at once) is the case to look at: its peak must not grow.
- **A record used after its task ended** would read a living task instead of freed memory. Point 3 keeps the detector's view, and the schedules of `grizzly test --schedules` run the same code.
- **Executable size**: 4 KiB more in programs with tasks, none in the others. The pull request reports it.

## Cases and documents

- A test of the scheduler: a program that starts and joins a thousand tasks many times, of two sizes of record, gives the right sum, and its peak of memory stays under a bound that `dev` does not meet.
- The cases there are of tasks pass as they are, with the detectors, on Linux, macOS and Windows (the change touches the runtime, so all three run in CI).
- `docs/architecture/runtime.md`: one paragraph on the pile, beside the one on the stacks that are kept.

## Milestone A

All of the above in one pull request into `dev`, with the task programs measured on hosted runners before and after, with Blood and Go: time, executable and peak of memory side by side.
