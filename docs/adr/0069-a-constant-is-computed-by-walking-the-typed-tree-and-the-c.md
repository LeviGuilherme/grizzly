---
id: 69
title: A constant is computed by walking the typed tree, and the C compiler holds the sizes
status: accepted
date: '2026-12-30'
version: v0.8.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0069: A constant is computed by walking the typed tree, and the C compiler holds the sizes

## Context

Chapter 32 runs functions of the program while it is compiled: in the value of a constant, a length, an argument of a template, a contract and an `assert` outside functions. The result has to be the one the program would give on its target, which may be a chip that is not there, and the package compiled may come from someone else. `T.size` and `T.align` are read there too, before any C exists.

An evaluator of 100 lines over the typed tree took 14 ns for each step, in a compiler built for release (R2 of `specs/038-at-compile-time`).

## Decision

- **The compiler walks the typed tree** (`src/evaluate.rs`), where the types and the kinds of arithmetic are decided, with the numbers of the target. A place is a variable and the way to it, so no address exists and no result depends on one. What reaches outside the program is refused when the walk gets to it (`E0901`); a contract is the exception, and every path of the functions it calls counts, because it may run in any call.
- **It meets the meaning of the C by test**: `tests/both_times.rs` runs the operations of `src/evaluate/numbers.rs` both ways, and `tests/fuzz/both_times.py` writes functions and compares what each gives in the compiler and in the program.
- **The values come in rounds.** A constant that calls a function is a question in the first round of the compilation, is computed when the bodies are checked, and is known in the next one. A program that asks nothing has no extra round. The asserts are computed in the last.
- **A limit for each constant**: 10 million steps, and 1,000 calls inside one another (`E0902`), with `const_steps` in `grizzly.toml` for the steps.
- **A program that needs deep calls is compiled again from the start in a thread with a stack of its own.** The first thread of a process has the stack the system gives, which holds a hundred expressions inside one another; few programs need more, and only they pay for the thread.
- **A constant that is a `Map` finds the places of its keys again when a program of the computer starts.** The secret of the hash is drawn at each start, against keys chosen to fall in one place, and the compiler cannot know it.
- **The C compiler holds the sizes.** The compiler computes the size and the alignment of a type as the C has it (`src/sigs/layout.rs`), and each one the program reads goes to the C as a `_Static_assert`: a difference stops the build, and never gives a wrong number. A compiler built with its own checks does so for every type of every program, which is how the suite tests the computation.

## Alternatives Considered

- **Generate the C, build it and run it**: one meaning for each operation, but a C compiler for each constant, no answer for a chip, no limit of work, and the code of a dependency running on the machine of who compiles.
- **Walk the tree of the parser**: it could run before the types are known, but would decide types, templates and methods a second time.
- **Always compile in a thread with a large stack**: simpler, and every compilation would pay for the thread.
- **A fixed secret for a constant map**: no work at the start, and an attacker who reads the program knows how to fill one place of the map.
- **Ask the C compiler for the sizes**: right by definition, but one run of it before the C of the program can be written, and `T.size` could not be the length of an array of a type that goes into that C.

## Consequences

A second meaning of each operation exists in the compiler, and a new operation of the language, or a new function that the compiler gives the library (`src/evaluate/places.rs`), needs its line there and in the test that compares the two. Functions of floating point beyond the four operations, comparisons, conversions and the square root are refused while compiling, because the C library of each system gives another last digit. A constant map of the computer costs its keys at every start.
