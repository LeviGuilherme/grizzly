---
id: 52
title: A task has its own stack over a few threads, and only the programs that use tasks carry the scheduler
status: accepted
date: '2026-12-27'
version: v0.7.0
subsystems: [runtime, compiler]
supersedes: []
superseded_by: []
amends: []
amended_by: [58, 62]
---

# ADR-0052: A task has its own stack over a few threads, and only the programs that use tasks carry the scheduler

## Context

Chapters 25 and 26 promise thousands of tasks that are written as ordinary functions, in groups that always reach `join`, on Linux, macOS and Windows. A task may wait anywhere, also inside a function that does not know it is in one, and a program that uses no task must not pay for them (ADR-0017).

## Decision

- **Every task has a stack of its own**: 1 MiB of addresses, of which the system gives memory only to what is touched, and an area that cannot be touched below it. A touch there is the trap `stack`, in `main` too. The stack of a task that ended is used by the next.
- **One thread of the system per processor runs the tasks.** A task leaves its thread only where it waits, yields or ends. The change from one to another is a few lines of assembly on x86_64 and arm64, and the fibers of the system on Windows; the sanitizers are told of each one.
- **A watcher looks every 10 ms.** A thread that is still in the same task while others are ready, in a long loop or in a wait inside the system, gets a companion that runs them. There are at most 512 threads.
- A queue per thread, with a place for the task that was just woken, and three levels, one per priority. Idle threads take from the queues of the others.
- **The scheduler is a file of its own**, `src/rt/grz_sched.c`, compiled and linked only in a program that starts a task or opens a channel (`GRZ_TASKS`). What the runtime keeps for the whole program (the place of a call into the library, the sink of `Text.format`, the error path) is then kept for each task. The C of the other programs does not change.
- The library is written in Grizzly (`std/task.grz`, ADR-0026) over functions of `std.mem` that no program can call. A group that a path forgets is refused by `Linear` (ADR-0048).

## Alternatives Considered

- **Functions that wait marked as such** (`async`): two kinds of function, and a library written twice.
- **One thread of the system per task**: ten thousand of them cost too much on the three systems.
- **A signal that interrupts a long task**, as Go does: the task may be inside `malloc` or `printf`, holding their locks.
- **A test in every turn of a loop**: every program would pay for it.
- **`ucontext`**: a call to the system at each change, and deprecated on macOS.

## Consequences

A program with hundreds of endless calculations has hundreds of threads, and the 513th waits. Linux gives a process about 32,000 stacks at once. The size of the stack is fixed until the plan of the stage that calculates it. Checked by `tests/tasks/` (the runtime alone, on five machines and under the address and thread sanitizers) and `tests/etapa-7/`.
