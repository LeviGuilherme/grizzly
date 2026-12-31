---
id: 77
title: A package becomes a library for C that one thread uses at a time
status: accepted
date: '2026-12-31'
version: v0.8.0
subsystems: [compiler, runtime, distribution]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0077: A package becomes a library for C that one thread uses at a time

## Context

A project in C moves to Grizzly one module at a time only if C can call Grizzly. `@export` gives a function a name in C, and `build --lib` makes a library of a package. What a program keeps outside its functions, such as the text being formatted or the pools, is of one thread or of the scheduler, whose first task is `main`. A library has no `main`.

## Decision

- **`build --lib` writes a header, a static library and a shared one.** Only the exported names are visible. A project in C links the first, and Python and most other languages open the second. On a chip there is only the static one, and the C starts the chip.
- **What crosses is what C has**: numbers, `bool`, `Ptr<T>`, `Ptr<T>?` and structs of them (`E0805` for the rest). A null for a `Ptr<T>` is the trap `contract`.
- **One thread at a time.** Each entry marks who is inside, and a second thread there is the trap `contract`. A thread that the program does not know, calling back a function of a program, is the same trap.
- **No tasks and no waits in a library** (`E0305`), and no wait in a function that C calls (`E0803`): the C is in the middle of its own call.
- **A trap ends the process**, after its message and `on_trap`.
- **The compiler writes the archive itself**, since its toolchain has no archiver.

## Alternatives Considered

- **Any thread at any time**: every value that is kept outside a function would be of each thread, and a scheduler would have to exist with no `main`. It is an item of the backlog.
- **An error value in place of the trap**: a program would go on after a failed check, with its memory in a state nobody described. A failure the caller can treat is a value that the function returns.
- **Slices in an exported function**: each becomes two parameters whose order and names the header would invent.

## Consequences

Each entry from C costs a check of the thread, about a nanosecond (`bench/programs/c_callbacks`). A program in C with several threads keeps its own lock around the library. The project of `tests/c/project` has one of its modules replaced, with its tests unchanged.
