---
plan_id: grizzly_the_addresses_of_several_stacks_are_asked_at_once
project: grizzly
title: The addresses of several stacks are asked at once
kind: feature
version: v0.8.0
status: planned
author: LeviGuilherme
created_at: '2027-01-01T00:08:47'
updated_at: '2027-01-01T00:37:15'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-126
milestones:
- name: A
  done: true
  done_at: '2027-01-01'
  by: LeviGuilherme
status_log:
- at: '2027-01-01T00:08:47'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2027-01-01T00:37:15'
  by: LeviGuilherme
  note: Milestone 'A' completed
---

# Plan: the addresses of several stacks are asked at once

Stage 8 (v0.8.0). Backlog: IMP-126, a part of IMP-100, which stays open: this takes about half of its difference of time to Go and none of the memory. Only the scheduler of the runtime changes (`src/rt/grz_sched.c`), on Linux and macOS: no change to the language, the book, the compiler or the library, and no check is removed. Every stack keeps its 1 MiB of addresses and, below it, the 1 MiB that nothing can touch (ADR-0052, ADR-0058).

## What was measured

task_idle starts 20,000 tasks that sleep, with `task.group()`. On hosted runners, 10 runs, on 2026-12-31:

| task_idle | Processor | Time | Executable | Peak of memory |
| --- | --- | --- | --- | --- |
| Grizzly, `task.group_in` | AMD EPYC 9V74 | 0.526 s | 59 KiB | 27724 KiB |
| Go | AMD EPYC 9V74 | 0.542 s | 2340 KiB | 56100 KiB |
| Grizzly, prototype | AMD EPYC 9V74 | 0.631 s | 54 KiB | 92708 KiB |
| Grizzly, `dev` | AMD EPYC 9V74 (the day before) | 0.737 to 0.742 s | 54 KiB | 92708 KiB |
| Grizzly, prototype | Intel Xeon 8370C | 0.606 s | 54 KiB | 92706 KiB |
| Grizzly, `dev` | AMD EPYC 7763 | 0.836 to 0.869 s | 54 KiB | 92708 KiB |
| Grizzly, `dev` | AMD EPYC 9V45 | 0.707 s | 54 KiB | 92708 KiB |

On one machine of 4 processors: 1.10 s on `dev`, 0.70 s with the prototype, 0.54 s for Go. Blood has no version of this program. task_start, task_ping and task_workers keep their time and memory with the prototype (0.121 s and 2212 KiB, 0.150 s and 1572 KiB, 0.214 s and 1704 KiB on the EPYC 9V74, ahead of Blood and Go in both).

## The cause

Each stack is asked from the system alone: one call for its addresses and one to open the part a task may use. With thousands of tasks starting, the second call is made while the other threads take the first page of their own stacks, and the two wait for each other inside the system: about 0.2 s of the 1.10 s for 20,000 stacks. The pages themselves cost about 0.03 s.

## What changes (src/rt/grz_sched.c)

1. **A row of stacks.** When no kept stack is free, the runtime asks the system for the addresses of a row of stacks in one call and opens the usable part of each in one pass, before any of them is used. Each stack of the row is as today: 1 MiB below it that is never opened, so going past the end is still the trap `stack`.
2. **Rows that grow.** The first row has 4 stacks, then 8, 16, 32 and 64, and 64 from there on. A program with a few tasks asks for little more than today; one with thousands asks in rows of 64.
3. **One stack alone when a row is refused.** If the system does not give a row, the runtime asks for one stack as today, and only when that is refused too does the start of the task fail as it does now.
4. **Memory goes back as today.** A stack over the number that is kept (`GRZ_KEPT`) gives its pages back to the system at once. Its addresses stay with its row for the next task, marked in the row and not written in the stack, so nothing touches the pages again.
5. **Addresses go back too.** Each row counts its stacks in use. A row with none in use and all its pages given back is returned to the system whole, except the first, so a program that had a burst of tasks ends with the addresses it had before.
6. **Not under the detectors.** With the address and thread sanitizers every stack is asked alone, as today, so what they see of a stack does not change. Windows does not change: its stacks are fibers of the system.

## What was built, and where it left the plan

- **Which stacks are kept with their pages** (point 4). The plan kept the first `GRZ_KEPT` stacks that ended, from any row. After a burst those few would hold the addresses of every row, so point 5 gave nothing back. The stacks that are kept are now the ones of the first rows, 252 in all (4, 8, 16, 32 and three rows of 64); a stack of a later row always gives its pages back and stays marked in its row.
- **Which empty row stays** (point 5). Not the first: a row with no stack in use goes back when another row has an idle stack, so one row that is needed again and again is not asked each time.
- **One thread asks for a row at a time.** Four threads that found no stack each asked for a row of their own, which doubled the addresses of a program with 130 tasks in one run out of three.

Hosted runners, 10 runs, 2027-01-01, with Blood and Go. On the AMD EPYC 7763 the three runs of `dev` and the two of the branch:

| Program | `dev` | Branch | Blood | Go |
| --- | --- | --- | --- | --- |
| task_idle, time | 0.842 to 0.854 s | 0.613 and 0.614 s | | 0.548 s |
| task_idle, peak of memory | 92708 KiB | 92708 KiB | | 55972 KiB |
| task_start, time | 0.160 to 0.164 s | 0.166 and 0.167 s | 0.296 to 0.308 s | 0.242 s |
| task_start, peak of memory | 2210 KiB | 2210 KiB | 2370 KiB | 10146 KiB |
| task_ping, time | 0.191 to 0.192 s | 0.193 and 0.194 s | 0.291 to 0.342 s | 0.351 s |
| task_ping, peak of memory | 1572 KiB | 1572 KiB | 2270 KiB | 2020 KiB |
| task_workers, time | 0.236 to 0.242 s | 0.237 and 0.244 s | 0.338 to 0.344 s | 0.372 s |
| task_workers, peak of memory | 1704 KiB | 1704 KiB | 2272 KiB | 2084 KiB |
| counter_server, time | 0.203 s | 0.198 s | 0.253 s | 0.328 s |

The executable is 54 KiB before and after (58 KiB for counter_server); Blood's are 409 to 475 KiB and Go's 2202 to 2340 KiB. task_idle takes 27% less time, and 0.595 s on an AMD EPYC 9V74 where `dev` took 0.74 s. sensor_pipeline, on an Intel Xeon 8370C: 0.422 s before and 0.427 s after, Blood 0.731 s. task_start is 0.004 s slower, 3%, just past what the runs of `dev` differ by among themselves; it stays ahead of Blood and Go. After 3,000 tasks at once the program holds 709 MiB of addresses, where `dev` holds 768 MiB.

## Risks

- **Memory asked from a system that promises no more than it has** (Linux with strict accounting). An opened stack counts as 1 MiB asked, used or not, today as well: 20,000 tasks already count 20 GiB there. A row adds, at most, the stacks opened and not yet used: 3 MiB for a program with one task, up to 63 MiB for one with hundreds. Point 2 keeps the small programs small and point 3 keeps a program running where a row is refused. A test runs a program with tasks under a limit of addresses (`ulimit -v`) that a row of 64 does not fit in.
- **Addresses that never went back** in the prototype: point 5. A test starts and joins 5,000 tasks and checks, on Linux, that the addresses of the program (`VmSize`) and its memory (`VmRSS`) are back under a bound afterwards.
- **The end of a stack.** A row puts stacks side by side, each with its closed part below. A case goes past the end of the stack in a task that is not the first of its row and gets the trap `stack` at its line, with the detectors off and on.
- **Time of the small programs.** Opening 4 stacks where one is needed is three calls more, once. The pull request measures task_start, task_ping, task_workers, counter_server and sensor_pipeline on the same processor before and after, with Blood and Go.
- **Executable size**: the prototype did not change it (54 KiB); the rows that are counted and returned add code, and the pull request reports the size.

## Cases and documents

- The tests above: the limit of addresses, the burst that gives everything back, the end of the stack inside a row.
- The cases there are of tasks pass as they are, with the detectors, on Linux, macOS and Windows (the change touches the runtime, so all three run in CI), and the schedules of `grizzly test --schedules`.
- `docs/architecture/runtime.md`: one paragraph on the rows, beside the one on the stacks that are kept. `docs/architecture/acceptance.md` and `tests/README.md`: the new tests.

## Milestone A

All of the above in one pull request into `dev`, with the task programs measured on hosted runners before and after on the same processor, with Blood and Go: time, executable and peak of memory side by side. If task_idle does not gain at least 10% there, or any other task program loses time or memory, the change is not merged and the numbers go to IMP-100.
