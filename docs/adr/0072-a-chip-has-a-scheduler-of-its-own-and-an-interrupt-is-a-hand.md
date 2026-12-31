---
id: 72
title: A chip has a scheduler of its own, and an interrupt is a handler given to a group
status: accepted
date: '2026-12-30'
version: v0.8.0
subsystems: [runtime, targets, compiler]
supersedes: []
superseded_by: []
amends: [66]
amended_by: [78]
---

# ADR-0072: A chip has a scheduler of its own, and an interrupt is a handler given to a group

## Context

The book promises the tasks, channels and times of Chapter 26 on a chip, and interrupts whose handler the compiler proves never waits (Chapter 30). The scheduler of the computer ([ADR-0052](0052-a-task-has-its-own-stack-over-a-few-threads-and-only-the-pro.md)) is over 2,500 lines of C for many threads, stacks that grow and stealing of work. A chip here has one processor in use, 2 KB of working memory in the smallest case, and no system under it.

## Decision

- **A second scheduler**, `src/rt/grz_sched_board.c`, gives the same functions to the emitter and to the library. Its only lock is to turn the interrupts off. What differs between the chips, the clock, the alarm, the change of stack and the vectors, is in `src/rt/boards/<chip>_tasks.h`.
- **Only what is used goes in.** The compiler says with a macro each whether the program has tasks, starts one, counts time, and whether its vectors call the handlers directly. A program without any has the C of before.
- **No tick.** The timer rings at the next instant that somebody waits for, and at the end of a turn of 10 ms only when another task of the same priority, or of a higher one, is ready. With nobody ready the processor sleeps. With nobody ready, no instant and no handler, it is the trap `deadlock`.
- **An interrupt is a handler given to a group** (`group.interrupt(irq, handler)`), as a task is. It ends with the group, and what it holds follows the rules of what `start` receives. It runs with the interrupts off, on the stack of who it stopped, so every stack has room for the largest handler.
- **`E0803`**: the handlers, the closures given to a `Critical` and `on_trap` are roots, and a call from them that reaches a wait is refused, with the way to it (`src/waits.rs`). It is the analysis of the pools (`src/changes.rs`) over the calls, with every function that a `fn` or a `dyn` may be.
- **`Critical<T>`** is the lock between a task and a handler, and exists only on a chip, as `task.interrupt` does. `task.group` and `task.supervised` exist only on a computer (`E0305`).
- **On the Uno a handler that nothing else needs is the vector itself**: when `main` alone gives its handlers and starts no task, the C function of the vector has the handler inside, and the C compiler keeps only the registers it uses. The echo by interrupt takes 278 bytes, and 244 written by hand in C.

## Alternatives Considered

- **The scheduler of the computer, with parts left out**: a file with two shapes, of which each program would use a tenth.
- **An attribute on a function** (`@interrupt(irq)`): the function has no place to keep what it uses but global variables, which is what the handler with a value removes.
- **A stack only for handlers**: it saves memory with many tasks, and costs instructions in each interrupt.
- **The second processor of the ESP32-S3**: a lock between processors in every channel, a start of its own and a way to wake it. The rules of the language serve for it already. It is left in the backlog.

## Consequences

The programs of Chapters 30 and 31 run on both boards. A group that is stuck while other tasks run is not found on a chip, since the search takes memory and time that a chip does not have. The library takes one timer of each chip. The emulator of the Uno does not ring an alarm set for the last tick of the counter nor for the first, so the library sets it for the next one.
