---
id: 48
title: A type says how its values end and a place left empty says so
status: accepted
date: '2026-12-24'
version: v0.6.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0048: A type says how its values end and a place left empty says so

## Context

Files, lists and texts of the library already ended by themselves, by any way out. A type of the program could not say how its values end, and a value that must be decided on (a transfer, a transaction) could be forgotten in silence (FEAT-034). `take` leaves a place of zeros, which is a value for a number and is not one for a type that cleans up after itself.

## Decision

- A type that declares `Drop` enters by the door the library's resources use: it is moved and never copied, and `drop` runs once, before the end of its fields, in the reverse order of the declarations and of the `defer`s.
- Each value of such a type has one byte that says whether it is alive. `take`, a move and a place no value was put in leave it off, and nothing runs there. Using such a place is the trap `empty`; the check exists only in a program that leaves one of that type.
- The end of a value is a use of everything it reaches: the graph of `borrow` has the `drop`s and the `defer`s on every way out of a block.
- What was made for an expression that a later `try` leaves ends there too, from the last to the first, also for the library's resources (BUG-064).
- A type that declares `Linear` is checked only at compilation: on every path the value is given, by value, to a function of its own type, or it is `E0510`. It is not kept where the compiler cannot follow it.
- `tests/fuzz/drops.py` writes programs of moves, `take` and early exits and runs the same statements in a model of these rules, and the integration round compares the two for 10,000 programs.

## Alternatives Considered

- **A byte only in the programs that use `take`**: the variables, optionals and collections whose value may have moved would need a second mark, two mechanisms for one answer.
- **`Linear` as a mark tested at run time**: finds the defect when the program is already in use.
- **Refusing `take` for a type with `Drop`**: a queue of resources could not be written.

## Consequences

An array of small values with `Drop` grows by the byte and its alignment. A type is never both (`E0704`), and a struct with a `Linear` field declares `Linear`. Checked by `tests/etapa-6/pass/p47` to `p51` and `p67`, by the traps `t14` to `t16`, by the `fail/` cases of `E0503` and `E0510`, and by `tests/fuzz/drops.py`.
