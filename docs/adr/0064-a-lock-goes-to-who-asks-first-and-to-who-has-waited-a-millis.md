---
id: 64
title: A lock goes to who asks first, and to who has waited a millisecond
status: accepted
date: '2026-12-28'
version: v0.7.0
subsystems: [runtime, benchmarks, acceptance]
supersedes: []
superseded_by: []
amends: [57]
amended_by: []
---

# ADR-0064: A lock goes to who asks first, and to who has waited a millisecond

## Context

ADR-0057 gives a lock that is freed to who has waited longest, always. That task is asleep, so each time the threads change tasks, and four tasks at one lock took 131 ns for each addition where Go takes 62. The performance suite had no program with tasks, so the evaluation of the stage would say nothing of its largest feature. And the fuzzer changed programs that exist: it never found the defects BUG-050 to BUG-055, which came from lines nobody had thought of.

## Decision

- **A lock that is freed is free.** The task that runs may take it before the one that is called, as in Go. One that has waited for more than 1 ms receives it before anyone else, so no task waits without end. Under `--schedules` the choice is one more order to try.
- **A channel gives the value to the task that waits**, and does not call it to try again. The only task in the queue of a thread stays there for 15 microseconds before another thread takes it, so two tasks that talk to each other are not sent apart.
- **A line is read without writing out what is pending when it is already in the buffer.** What the program printed appears before it waits for input, which is when a person sees it.
- **A program of tasks has Go as its reference** in `bench/tasks/`, with a table and a result of its own, and is left out when Go is not installed. Being behind Go is a weak point of the evaluation, with no target until stage 14.
- **A line lends what it shows until the whole line is computed**: a text shown by a part of it and changed by a later one is `E0501` (BUG-068), also when the change is made through a reference or by a closure (BUG-070). The name a condition gives to a part of a value (`x is some s && ...`) lends it in the same way while it is used (BUG-072).
- **The parts of one value, and what a closure captures, are used in turns**: two of them do not reach the same place when one of them changes it, and the value is `E0501` where it is made (BUG-071).
- **`tests/fuzz/owners.py` writes programs that mix owners and references at random** and takes out what the compiler refuses. What is left has to pass the sanitizers, print the same in the release build, which has none, and give what its parts give when computed one by one. The integration round runs it.

## Alternatives Considered

- **The called task on the thread that freed the lock**: 16 ns, because one task keeps the lock for whole slices of time, up to 20 ms.
- **To look at the queue at every unlock**: 216 ns.
- **Programs of threads in C as the reference**: they compare something else.
- **A model of what the compiler should accept**, for the generator: a second borrow checker, with defects of its own.

## Consequences

Four tasks at one lock take about 30 ns for each addition, and the longest wait goes from 0.4 ms to about 5 ms, as in Go. A program with tasks prints in 1.7 times the time of one without: what is left is the lock of the C library. Several tasks at one small channel and thousands of tasks asleep are still behind Go (IMP-099, IMP-100). Taken out one by one, the fixes of BUG-050 to BUG-055 are each found again in less than a minute. Checked by `tests/etapa-7/`, `tests/tasks/`, `bench/test_run.py`, `bench/test_evaluate.py` and `tests/fuzz/test_fuzz.py`.
