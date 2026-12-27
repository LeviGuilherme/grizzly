---
id: 53
title: A channel lives where it was made, and what crosses to a task follows the rules of the references
status: accepted
date: '2026-12-27'
version: v0.7.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0053: A channel lives where it was made, and what crosses to a task follows the rules of the references

## Context

Two tasks that use one variable, one of them changing it, are a race. Chapter 26 says that no rule beyond the ones of Chapter 6 is needed. Three things did not fit in them: a pool is used by its name and no argument shows it, an arena is changed through a `const ref`, and a value sent through a channel is read by a task that no variable refers to.

## Decision

- **A group is a value that holds references**: what a closure or a job refers to is lent to the group until `join` takes it (`E0501`, `E0504`). A group of the caller counts as used until the function returns, because its tasks still run.
- **The pools a task uses are lent to the group too**, with what `changes` knows about its function: changed or only read.
- **Who may ask an arena for memory writes in it.** A value reaches an allocator through its type: a `const ref` to one, or a collection that can grow. The loan is then for writing. A collection that is only read asks for nothing, and `mem.heap` may be asked by many. What a function received may have the same arena in two parameters, so it gives only one of them to a task.
- **`Channel<T, N>` has its values inside**, in the variable that declares it: no memory is asked for, and it is neither copied nor moved while an end exists. Its ends are values with `Drop`, counted by the runtime, and the channel is over when the last one of a side is gone.
- **What is sent is kept by the channel and by all its ends**, so a text sent does not change or end while the channel lasts. A function that has only the end cannot send a reference to a variable of its own (`E0504`).
- **`select` is lowered by `check`** to one wait of the runtime and a choice between its cases, so the later phases see nothing new. Which case runs, when several can, is chosen at random.
- **`deadlock` is a trap**: every task waits, none is inside the system and no time is counting. It is found when the last thread has nothing to do and costs nothing before that.

## Alternatives Considered

- **Marks on the types that may cross**, as `Send` and `Sync` of Rust: two ideas more to learn, for what the loans already say.
- **A channel with a block of memory of its own**: an allocator, or an error, in every program that makes one.
- **Every reference refused in a value sent**: simpler, and it would refuse a constant text and a table made before the tasks.
- **A list of a parameter trusted to have its own memory**: two lists of one arena would race with no error.

## Consequences

A function that gives two lists it received to two tasks is refused, also when both use `mem.heap`; it can receive one, or make them. A deadlock between some tasks while others still run is not found yet; the plan of supervised groups finds it for a group. Checked by `tests/etapa-7/`.
