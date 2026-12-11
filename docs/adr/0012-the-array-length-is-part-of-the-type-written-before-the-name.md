---
id: 12
title: The array length is part of the type, written before the name
status: accepted
date: '2026-12-11'
version: v0.2.0
subsystems: [compiler, book]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0012: The array length is part of the type, written before the name

## Context

Grizzly keeps the look of C, and in C the length of an array goes after the name: `uint32_t primes[5]`. The book writes `u32[5] primes` from Chapter 4 on. People who come from C write the C form first, and before stage 2 the compiler answered with a syntax error about a missing `;`.

## Decision

The type of an array is written whole, before the name: `u32[5] primes`. The same written type appears unchanged in a variable, a parameter (`const ref u32[1000] samples`), a field (`u8[8] data;`), a function result, a constant table (`const Preset[3] PRESETS`) and, without the length, in a slice (`u32[]`, `ref u8[] space`). The C form `u32 primes[5]` is refused with `E0002`, whose label shows the Grizzly form (`write `u32[5] primes``); the compiler still reads it as an array so that no other error follows from it.

## Alternatives Considered

- **The C form, `u32 primes[5]`**: familiar to C programmers, but the type is split around the name, a function result or a slice type has no natural spelling, and it brings the C declarator rules (`int *a[5]` against `int (*a)[5]`) that grow harder with pointers and generics.
- **Accepting both forms**: no error for C programmers, but two spellings of one thing in the book, the tools and every program, and the C form would still not cover results and slices.

## Consequences

A type reads from left to right everywhere ("an array of 5 `u32`"), and the book, the grammar and the editors have one form. C programmers meet one error at first, with the fix in the message.
