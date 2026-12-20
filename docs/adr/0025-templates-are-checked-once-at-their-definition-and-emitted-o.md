---
id: 25
title: Templates are checked once at their definition and emitted once per instance
status: accepted
date: '2026-12-16'
version: v0.4.0
subsystems: [compiler, book]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0025: Templates are checked once at their definition and emitted once per instance

## Context

Chapters 17 and 18 of the book bring templates: generic structs and functions with type parameters (`T`) and value parameters (`usize N`), bounded by interfaces and by `where`. The book asks for two things that pull apart. An error inside a template must be reported in the template's own file, even when nothing uses it yet (`E0701` on `contains` in Chapter 17), which is what Grizzly promises against C++ templates. And a template must cost nothing at run time: `Queue<u8, 4>` and `Queue<Reading, 8>` are two structs and two sets of functions in the generated C, the code one would write by hand for each type. The compiler checks bodies with `sigs` immutable while they are checked (ADR-0001) and emits C11 (ADR-0003).

## Decision

- A type parameter is a type of its own, `Ty::Param(template, index)`, and a value parameter a constant of its declared type. `sigs` records each generic struct or function as a template and makes two kinds of instance, keyed by the template and its arguments.
- The abstract instance, one per template, has the parameters as its arguments. `check` and `borrow` run on it with their errors reported, so a template is checked once, in its own file, whether or not it is used. It is never emitted. Inside it a `T` may only be stored, moved, returned, handed on, taken with `take` and given to the functions of the interfaces that bound it; anything else is `E0701`.
- A concrete instance is made for each set of arguments the program uses. Its body is checked again with the arguments known, which gives the typed tree `emit` writes, and the value parameters become constants for `bounds`. An error only the instance shows is reported in the template's file with a note naming the instance. `borrow` does not run again.
- The driver finds the instances in rounds: each round builds the signatures with the instances known so far and checks every body, and a use of an instance not yet made is made in the next round. The rounds end when one finds nothing new; after 64 rounds, which only a template that keeps asking for versions of itself reaches, the first new use of the last round is `E0707`. One instance used by several modules is emitted once.

## Alternatives Considered

- **Checking only the instances, as C++ does**: an error inside a template would be reported at the user's call, the place the book says Grizzly avoids.
- **A separate phase that substitutes the arguments in a copy of the abstract typed tree**: a second walk over every kind of node for the same result; checking the body again with the arguments known reuses `check` as it is.
- **One C function over `void *` with sizes passed at run time**: a generic pointer and a cost the book says there is not.
- **C11 `_Generic` and macros**: no type for the value parameters, and debuggers lose the `#line` that points at the Grizzly source.

## Consequences

A template's errors are found where it is written, and its instances run as fast as hand-written code (`generic_queue` in the performance suite). The cost is size: twenty uses are twenty copies, which Chapter 18 answers with `dyn` when space matters more. Compile time grows with the number of instances, since each concrete body is checked again. The suite's `tests/etapa-4/` cases (`E0701` to `E0703`, `E0707`) and the book's cases of Chapters 17 and 18 verify the decision.
