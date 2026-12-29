---
id: 62
title: A trap may end one task, a stuck group is found while others run, and a test chooses the order of its tasks
status: accepted
date: '2026-12-27'
version: v0.7.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: [52]
amended_by: []
---

# ADR-0062: A trap may end one task, a stuck group is found while others run, and a test chooses the order of its tasks

## Context

ADR-0052 stops the program at any trap, finds a `deadlock` only when every task waits, and gives no way to repeat an order of the tasks. Chapter 26 promises groups in which one task falls alone, a `deadlock` for each group, and `grizzly test --schedules`. A program that uses none of them must not pay.

## Decision

- **`task.supervised()` makes a group of its own type**, in which a trap ends one task. The type tells the compiler where the promise holds, and a job owns what it uses, so nothing of another task is left half changed. `spawn`, which lends, is the error `E0513`. `stack` and `deadlock` still stop the program.
- **What a task owns is in a list while it is alive** (`src/emit/alive.rs`), only in the C of a program that calls `task.supervised()`. After the trap, the task goes through its list from the last to the first, with its `defer`s, on its own stack, and never returns to where it was. A task with a packed stack does it on another one.
- **A lock held by a task that fell is `poisoned`**, and the next to take it traps.
- **The watcher looks for a group that is stuck** (`grz_look` in `src/rt/grz_sched.c`). It marks, from the tasks that may run, all that can still be woken; a group in which nobody is marked is a `deadlock`. The compiler tells each task which ends of channels it gets (`src/emit/ends.rs`), read from the type of its job. What a type does not show counts as reachable, so the search may miss a stuck group and never accuses one that could go on.
- **`--schedules` and `--seed` build the tests with the same scheduler on one thread** (`GRZ_CHOSEN`): a generator that starts at the seed takes the next task at each operation that others can see, and the clock moves only with the steps and when every task waits. Each order is a process of its own. Nothing depends on an address, so a seed is the same order on every system.

## Alternatives Considered

- **Tables for exceptions**, as C++ and Rust use to end a stack: no cost while nothing falls, but another mechanism on each system, inside the C compiler, and none in firmware. The list costs up to a tenth of the time in loops that only fill lists, and nothing that shows in most programs.
- **A record in each channel of who holds each end**: exact, with work at every end that opens, moves or closes.
- **Every possible order**, as `loom` does for Rust: complete for small tests, and impossible for the ones of a program.
- **A supervised group as an option of `task.group()`**: whether a closure may borrow would depend on a value.

## Consequences

A loop that never leaves the processor, in a chosen order, keeps the others out, since there is one thread. A group that waits for a lock, or for an end that a type hides, is found only when the whole program stops. An allocator written in the program that traps while a collection moves its block loses that block. Checked by `tests/etapa-7/`, by `tests/tasks/fail_everywhere.py`, which traps at each check of each program in turn, by `tests/tasks/repeat.py` and by `tests/schedules.rs`.
