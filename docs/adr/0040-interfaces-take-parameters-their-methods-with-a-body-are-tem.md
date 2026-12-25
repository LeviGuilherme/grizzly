---
id: 40
title: Interfaces take parameters, their methods with a body are templates, and iterators are written in Grizzly
status: accepted
date: '2026-12-24'
version: v0.6.0
subsystems: [compiler, runtime, acceptance]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0040: Interfaces take parameters, their methods with a body are templates, and iterators are written in Grizzly

## Context

`Iterator<T>` of Chapter 22 is an interface with a parameter, with methods that come ready, as `filter` and `count`, some of them with parameters of their own (FEAT-032). Until 0.5 an interface had no parameters and a method was never a template. The chain of an iterator must cost what the loop written by hand costs, with no allocation.

## Decision

- **An interface with arguments is an interface of its own** (`src/sigs/given.rs`): `Iterator<u64>` has its number, made when it is first named. A type declares each interface once, so the item of an iterator is always known (`E0705`). A bound, `I: Iterator<T>`, also finds `T`.
- **A method with a body, and a method with parameters of its own, are templates** (`owned_templates` in `modules`), with the parameters of the type or `Self` first. Each is checked once as a template and made for each use, as any other (ADR-0026). A type that writes a method with the same signature replaces the one that comes ready. Through a `dyn` only the methods that take a reference and have no parameters of their own are called.
- **Iterators are written in Grizzly**, in `src/std/iter.grz`: the interface, the structs `Filter`, `Map`, `Limit`, `Skip` and `Items`, and `iter()`, which copies each element of an array, a slice, a text or a list. The file is loaded only when a program uses it.
- **`for` over an iterator** becomes, in `check`, the loop of Chapter 22 over a hidden variable that owns the iterator. Loops over ranges, arrays and slices keep the C they had. `rev` over an iterator is `E0201`.
- **An item that is a reference** is borrowed from the iterator until the next `next`, unless the signature says `from(it.field)`.
- **Library functions that cannot stop do not note their place** (`library_fns` in `emit`): the place of the call is written only before a function that may trap, which keeps two stores out of each turn of a loop over an iterator.
- **`List.add_all`** takes any iterator and keeps what fits.

## Alternatives Considered

- **An associated type for the item**, as in Rust: declined by the owner on 2026-12-20. A parameter needs no new notation.
- **Letting a type be an iterator of two things**: `for` could not know which one is meant.
- **Building the methods into the compiler**: a program could not write its own, and the library would not test the language.
- **Function pointers inside the structs of a chain**: smaller code, and an indirect call per element.

## Consequences

A program can write interfaces with parameters, methods that come ready and iterators of its own with what the library uses. Measured on the program `iter_chain` of the performance suite: the chain has no call left, and takes the time of a loop written by hand with the same tests; a loop that leaves with `break` as soon as it has enough is still about 10% faster, which the performance plan of the stage takes. Each chain adds structs and functions to the C, so a program with many of them compiles more code. Checked by `tests/etapa-6/` (`p17` to `p21` and the cases of `E0701` to `E0707`).
