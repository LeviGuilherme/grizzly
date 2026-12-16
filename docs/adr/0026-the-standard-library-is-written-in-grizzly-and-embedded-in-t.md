---
id: 26
title: The standard library is written in Grizzly and embedded in the compiler
status: accepted
date: '2026-12-16'
version: v0.4.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0026: The standard library is written in Grizzly and embedded in the compiler

## Context

Stage 4 brings the collections of Chapters 15 and 16 (`List`, `Text`, `Map`, each in a fixed form and a form with an allocator), the allocators `mem.Arena` and `mem.heap`, and the interfaces of Chapter 18 that they use. The roadmap says the standard library is written in Grizzly from stage 3 on, Chapter 17 says `List<T, N>` is declared the way the reader's queue is, and the translation of the compiler into Grizzly at stage 10 needs a library in Grizzly anyway. Some of what the collections do cannot yet be said in the language: indexing and `for` over a user type arrive in Chapter 22, `Drop` in Chapter 24 and raw memory with `unsafe` in Chapter 30. The compiler is one crate with no dependencies (ADR-0002) and must work with no files installed beside it.

## Decision

- `std.list`, `std.text`, `std.map` and `std.mem` are `.grz` files in `src/std/`, embedded in the compiler with `include_str!` and loaded like modules of the program when imported. A program sees ordinary generic structs and functions; the C they give is emitted with the program's own.
- The compiler adds only what the language cannot say yet, behind attributes and functions that only `src/std/` may use: `@sequence(data, len)` (indexing, slicing, `for` and the conversion to a slice), `@text` (the conversion to `str`, comparison with a `str`, `format`), `@cell` (a field its module changes through a `const ref`, the mark of an arena), `@release(f)` (a cleanup run when the owner ends) and the raw memory functions of `mem` (`pad`, `renew`, `discard`, `drop_each`, `clear_each`, `slide_down`, `slide_up`, `system_alloc`, `system_grow`, `system_free`), written in C by `emit`. A program that uses them gets `E0217` or `E0101`.
- A template name may have two declarations that differ in their number of parameters, in `src/std/` only, so `List<T, N>` and `List<T>` share a name as Chapter 16 writes them.

## Alternatives Considered

- **Collections built into the compiler and emitted as C**: faster to start, but every rule of the language would have two implementations, one in the checker and one in the C of the library, and the library would be rewritten for stage 10.
- **A library installed as files beside the compiler**: an installation that loses a file would break every program, and the compiler would depend on where it runs from.

## Consequences

The library is checked by the same rules as any program, so a rule the book states for collections is a rule of the language, and every attribute is one the language will later say in its own words, when it can be removed. The library's speed is the compiler's speed: where it is slow, the fix is in the compiler, or a new internal function, as `slide_down` for `List.remove`. A change to the library is a change to the compiler and goes through the acceptance suite; the `pass/` cases of `tests/etapa-4/` and the performance programs `list_ops`, `text_build`, `map_lookup` and `registry` exercise it.
