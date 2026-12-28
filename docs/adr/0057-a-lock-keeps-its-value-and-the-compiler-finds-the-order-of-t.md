---
id: 57
title: A lock keeps its value, and the compiler finds the order of the locks of the whole program
status: accepted
date: '2026-12-27'
version: v0.7.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: [64]
---

# ADR-0057: A lock keeps its value, and the compiler finds the order of the locks of the whole program

## Context

Some data belongs to several tasks: a counter, a table of settings. C leaves to the programmer which lock protects what, when to free it and in what order to take two of them. The last one is a program that stops one day in a thousand, and neither Go nor Rust refuses it.

## Decision

- **`Mutex<T>` has its value inside**, and only the closure of `lock` reaches it. The lock is free on every way out of the closure, and no reference to the value leaves it (`E0504`, `E0508`).
- **The order is found, not written.** `src/locks.rs` notes, for each function and the ones it calls, which locks it takes while it holds another. The pairs of the whole program are a graph, and a turn in it is `E0511`, which shows the two places. A lock has the name of its variable, or of its type and field; the lock a function receives has the name its caller gives. A lock that only running the program tells, such as the one a function gives back, is taken only when no other is held.
- **Two locks of the same name** are taken together by `sync.lock_both`, in the order of their addresses.
- **A call the compiler cannot follow** (`fn`, `dyn`) is refused while a lock is held, unless the function is `@pure`, which from now on also promises to take no lock and to wait for nothing.
- **A lock is one word, and the scheduler is called only when it is held.** The task that waits leaves its thread, and who has waited longest is the next one, always: the lock is given to it and never free in between.
- **`Atomic<T>` has one order for everything**, the strongest one, and `add` and `sub` trap when the sum does not fit, like every sum of the language.
- **A variable of a module is an `Atomic`, a `Mutex` or a `Channel`** and nothing else (`E0201`): these are the ones two tasks may use at once. Its first value is known when compiling, so no code runs before `main`.

## Alternatives Considered

- **A guard value that frees at the end of its block**, as in Rust: what is held, and until where, is harder to read and to check than a closure.
- **Numbered levels written by the programmer**: work for every program, and a number says nothing to who reads it.
- **Only a trap when the tasks stop**: it needs the unlucky run, and `deadlock` remains for what is not a lock.
- **A lock that whoever arrives first takes**: faster when many tasks want it, and a task may wait without end.
- **The weaker orders of C11**: a gain on arm64 that few programs need, and mistakes that no test shows.

## Consequences

Two elements of one list are one lock, so right code may be refused, and so may a function that calls itself and holds a lock of its own. `lock_both`, or letting the first lock go, is the way out, and the message says so. With four tasks at one lock, the fixed turn costs 1.4 times what Go takes; alone, a lock takes 0.9. Checked by `tests/etapa-7/` and `tests/tasks/`.
