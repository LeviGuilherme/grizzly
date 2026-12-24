---
id: 47
title: A pool is written as a struct of the library and the compiler notes what each function changes
status: accepted
date: '2026-12-24'
version: v0.6.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0047: A pool is written as a struct of the library and the compiler notes what each function changes

## Context

Values that point to one another (a list, a tree, a graph) cannot be written with references, which have one owner and no cycles. Chapters 23 and 24 answer with a `pool`: a place with a name, whose handles are values. The compiler has to refuse a change of a pool while a reference into it is in use, also when the change is three calls away (FEAT-033, IMP-006).

## Decision

- `pools` writes each declaration as text, from `src/std/pool.grz`, before anything is checked: a struct, its handle, its error and its iterator. The rest of the compiler sees ordinary types, and two pools never share a handle.
- A handle has the place (16 bits, or 32 in a pool that grows) and the number of uses (48 or 64 bits), which is odd while the place has a value. The uses are in an array of their own. A pool of zeros is empty, and the handle of zeros is good for no place, so it is the `none` of an optional handle, which takes no more memory.
- The pool of a struct, and one that grows, has a number of its own in each handle, drawn when the first value is added, so that a handle of one value is not good for another.
- The check of a handle is left out where it is proven: in a program that never removes from the pool, for the handle an `ids()` gives, and after a `has`.
- `changes` finds, over the graph of calls and the values that end in each function, which pools it reads, edits (changes values) and changes (adds or removes). `borrow` treats a call as those accesses. A call through a stored `fn` or a `dyn` counts as a change of every pool, unless the field or the interface promises `@pure` or `@changes(...)`, which is checked in every function stored there.

## Alternatives Considered

- **Pools as values, by a template over the type**: two pools of one type would take each other's handles.
- **The place and its number of uses side by side**: 162 to 166 ms against 149 to 155 for a walk in a row, and `ids()` would read the values too.
- **One set of pools per function, and not edits and changes apart**: refuses to change a value inside a loop over `ids()`, which most programs with pools do.
- **`changes` written by the programmer**: the compiler already knows it, and a list that is wrong or long helps nobody. `grizzly doc` and the editor show it.

## Consequences

A module that starts to change a pool may stop another from compiling, and the message names the function and the pool. A struct with type parameters cannot have a pool (`E0201`). On a GitHub runner the graph of `bench/` takes 0.86 to 0.95 of the time of the same handles written by hand in Rust. Checked by `tests/etapa-6/pass/p52` to `p66`, by the traps `t17` to `t21` and by the `fail/` cases of `E0501`.
