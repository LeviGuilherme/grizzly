---
id: 16
title: An error union is a C struct with a flag and a union, and its path is kept only in the development build
status: accepted
date: '2026-12-14'
version: v0.3.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0016: An error union is a C struct with a flag and a union, and its path is kept only in the development build

## Context

Chapter 12 says that in the generated C a `T!E` is "a small struct, with a tag and the value or the error, returned like any struct", that a `try` is "an `if` followed by `return`", and that an error that reaches `main` is written with its path, "recorded in the development build and costing nothing in the optimized one". C11 has no statement expressions, so a `try` in the middle of an expression has to become statements before it. The compiler already writes every operand that has a side effect or can trap into its own temporary, in order (`docs/architecture/compiler.md`).

## Decision

- A `T!E` is `struct { bool is_err; union { T ok; E err; } as; }`, and `void!E` has only the `err` member. `E` is always an enum; a `T!E` cannot be optional or nested in another error union.
- `try e` is emitted where the other temporaries are: each error union inside `e` goes to a temporary followed by `if (t.is_err) { <cleanup of the open blocks>; return <the error>; }`, from left to right. `try e else ...` puts the same code in a `do { } while (0)` whose error branch is a `break` to the `else`. No separate lowering phase is added: the emitter already turns expressions into ordered statements, and adding one would duplicate that work.
- When the function's error type is another enum, the error is wrapped in the only variant that carries it; zero or several such variants are `E0605`.
- The runtime keeps the path in a ring of the last 32 places (file, line, function), defined once next to the C `main`. Returning an error value starts a new path at that line; each `try` that passes an error on adds its line. The development build defines `GRZ_ERROR_PATH`; the release build leaves it undefined and the calls compile to nothing.
- When `void!E main` returns an error, the C `main` writes `error: <value>` with the enum's writer to standard error, then the path from where the error started to `main`, one `  at <file>:<line> in <function>` line each (`  ... N more` when the ring overflowed), and exits with code 1.

## Alternatives Considered

- **GNU statement expressions (`({ ... })`)**: accepted by Clang and GCC, but not C11, and they break `-pedantic`.
- **A separate lowering phase (`lower.rs`) before emission**: planned in `specs/009-cases-and-errors/plan.md`; it would rebuild in the typed tree what the emitter already does with temporaries.
- **A hidden path field in every error value**: changes the C layout the book describes and costs memory on the success path.
- **A path list on the heap**: the runtime does not allocate, and stage 8 targets microcontrollers.

## Consequences

The success path costs one flag test per `try`. An error value is as large as the larger of `T` and `E` plus a flag. The error path of a release build is a single line, as the book says. A program with more than 32 `try` steps between the error and `main` shows the last 32.
