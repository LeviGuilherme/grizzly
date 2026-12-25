---
id: 11
title: Ownership and references checked over the typed tree
status: accepted
date: '2026-12-11'
version: v0.2.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: [42]
---

# ADR-0011: Ownership and references checked over the typed tree

## Context

Stage 2 (Chapters 5 to 8) brings slices, `str`, `ref` and `const ref` parameters, resources that are moved, and the two rules of references of Chapter 6: a reference does not outlive its origin, and while a reference will still be used its origin does not change from outside. The book promises that these rules cost nothing when the program runs, that the block ends at the last use of a reference and not at the end of its scope, and messages with two notes ("`last` has been a reference to `buffer` since line 46", "`last` is used again on line 44"). A resource is cleaned up exactly once, when its owner ends.

## Decision

- **A separate phase, `borrow`, after `check` and before `emit`.** It reads the typed tree of each function and only accepts or refuses it; it runs only when the types are right, so its errors never cascade from a type error.
- **Loans tied to the liveness of the variable that holds them.** Each function becomes a graph of simple steps. A backward pass finds, after each step, the variables whose current value will still be read, and on which lines. A forward pass, repeated until nothing changes, follows the loans each variable holds (a place: a variable and a path of fields, and whether the loan can write) and the variables that may have been moved. A change to a place, or a write loan of it, is refused (`E0501`) when another variable that holds a loan on it is still live; the note names the line where that variable took the loan and its next use. A returned value with a loan on a variable of the function is `E0504`; a field that takes a loan on its own struct is `E0509`; the arguments of one call cannot lend the same place when one of them writes; a use after a move is `E0503`.
- **The origin of a returned reference comes from the signature alone.** It is every reference argument of the call (FR-016), so no function body is read to check its callers.
- **Moved resources are zeroed, not flagged.** Moving a resource out of a variable copies it and fills the variable with zeros; every owner cleans up its resources at the end of each block, before `return`, `break` and `continue`, and cleaning up a zero value does nothing (a closed `fs.File` is a null handle). The same code works whether or not a branch moved the value.
- **Bounds proofs in their own small phase, `bounds`.** It marks as proven the positions the book promises: a mask with a power-of-two array length, a position guarded by `if (i < a.len())` and the variable of `for (i in 0..a.len())`, while neither the position nor the slice changes.

## Alternatives Considered

- **Loans that last until the end of the scope**: simpler, but refuses programs Chapter 6 accepts (`str line = io.read_line(&buffer); io.println("{}", line.len()); buffer[0] = 'x';`).
- **Checking inside `check`**: one pass less, but the rules need the whole function (loops, later uses), and type errors would mix with ownership errors.
- **Drop flags (a boolean per resource)**: the usual way, and no write on a move, but each resource needs a second variable kept in step on every path; zeroing gives the same result with less generated code, and resources are rare in embedded loops.
- **Lifetime annotations on functions**: what Rust does; the book chose to deduce the origin from the signature and leaves naming a single origin to Chapter 18.

## Consequences

The rules add nothing to the program that runs except the zeroing of a moved resource. The checker is conservative where the book is silent: a loan carried through an element of an array of structs counts for the whole array. Later stages extend the same phase: a named origin for returned references (Chapter 18), tasks (stage 7) and user-defined resources (Chapter 24).
