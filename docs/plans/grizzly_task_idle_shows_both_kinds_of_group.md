---
plan_id: grizzly_task_idle_shows_both_kinds_of_group
project: grizzly
title: task_idle shows both kinds of group
kind: feature
version: v0.8.0
status: planned
author: LeviGuilherme
created_at: '2026-12-30T23:29:04'
updated_at: '2026-12-30T23:29:05'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-122
milestones:
- name: A
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
status_log:
- at: '2026-12-30T23:29:04'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-30T23:29:05'
  by: LeviGuilherme
  note: Milestone 'A' completed
---

# Plan: task_idle shows both kinds of group

Stage 8 (v0.8.0). Backlog: IMP-100 stays open with what is left (the time of `task.group()`); IMP-122 is this plan. Only the performance suite changes (`bench/`): nothing of the language, the compiler, the runtime or the library, and `task.group()` stays as ADR-0058 decided.

## What was measured

task_idle starts 20,000 tasks that sleep half a second. On one machine (Intel Xeon, 4 processors), the three built and run side by side:

| task_idle | Time | Executable | Peak of memory |
| --- | --- | --- | --- |
| Grizzly, `task.group_in(mem.heap)` | 0.53 s | 55 KiB | 27.2 MiB |
| Go | 0.545 s | 2391 KiB | 56.2 to 57.6 MiB |
| Grizzly, `task.group()` | 1.09 s | 54 KiB | 92.7 MiB |

On hosted runners the row the suite has today, `task.group()`, takes 0.66 to 0.85 s and 92 MiB against 0.54 s and 56 MiB of Go.

A task of `task.group()` has a stack that grows, and the system gives it by the page: one page and a record of 552 bytes for each sleeping task, 4.6 KiB. A task of `task.group_in` has a stack of the exact size the compiler added up (ADR-0058), 1.4 KiB here with its record. The language already has the answer to many waiting tasks, and Chapter 26 teaches it; the suite measures only the other kind.

## What changes (bench/)

1. **A second Grizzly row in task_idle**, `grizzly-exact`: the same program with `task.group_in(mem.heap)`, in its own file beside `task_idle.grz`, as Rust has `rust` and `rust-checked`. `bench/run.py` learns the row, and the report names it in the tables of time, memory and size.
2. **The row of today stays**, with its name, so the history of the reports compares.
3. **`bench/README.md` and `docs/architecture/benchmarks.md`** say what each row is and why there are two: one line each. The public report says plainly that `grizzly-exact` is a choice the program makes, and that `task.group()` keeps a page for each task.
4. Only task_idle gets the second row: it is the program whose subject is the memory of each waiting task. The other task programs keep one row.

## What does not change, and stays open

- `task.group()` keeps its growing stacks and the page nothing can write past. Using the exact size there needs a change of ADR-0058 and is the owner's to decide another time.
- The time of `task.group()` (the system maps each stack one at a time) stays in IMP-100: mapping several at once is what to measure there.

## Risks

- **A row that looks like a trick**: the name, the README and the report say what it is, and both rows are always shown together.
- **Blood has no version of task_idle** (`blood.missing`): nothing changes there.

## Milestone A

One pull request into `dev` with the new file, the runner and the two documents, and one run of the Bench workflow with Go showing both rows: time, executable and peak of memory side by side.
