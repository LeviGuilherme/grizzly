---
id: 27
title: A collection with an allocator is a reference to it
status: accepted
date: '2026-12-16'
version: v0.4.0
subsystems: [compiler, book]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0027: A collection with an allocator is a reference to it

## Context

Chapter 16 gives the collections a second form, with no capacity, that asks an allocator for memory: `List<str> words = List.with(&arena);`. The book states that asking for memory counts as reading the allocator, that a collection may not outlive its arena, that `reset` while a collection is in use is an error, and that nothing allocates in hiding. Chapter 18 writes a function for any allocator, `squares<A: mem.Allocator>`, and `dyn` for one copy of the code. The rules of Chapter 6 on references (`E0501`, `E0504`) already describe how a value that points into another may be used.

## Decision

- `mem.Allocator` is an interface over blocks of bytes: `allocate(size, align)`, `grow(ref u8[] block, size, align)` and `free(ref u8[] block)`, all taking the allocator as `const ref`. `mem.Arena` (an array, its size and a mark) and `mem.Heap` (no fields; `mem.heap` is its one value) implement it; `reset` takes `ref Self`.
- A collection without a capacity is a `pub ref struct` of the library that holds a `const ref dyn mem.Allocator`. It is therefore a reference to its allocator for every rule of Chapter 6, with no rule of its own: it may not outlive the arena (`E0504`), and `reset` while it is in use is `E0501`.
- A collection on `mem.heap` gives its block back with `@release` when its owner ends; on an arena `free` does nothing. Growing doubles the block from four elements, and `reserve(n)` grows once.
- A field may be a `ref dyn I` or `const ref dyn I` in any program, which is how a collection holds its allocator and how a program writes its own.
- The library trusts the blocks of its own allocators; with an allocator the program writes, a collection asks only for new blocks, checks their length and alignment (a trap otherwise) and copies its elements itself.

## Alternatives Considered

- **The allocator as a type parameter of the collection (`List<T, A>`)**: the book does not write it, and every function that takes a list would become a template.
- **A hidden global heap**: the book forbids allocation the reader cannot see.
- **A new borrowing rule for collections and their allocators**: the rules of Chapter 6 already say it once the collection is a reference.

## Consequences

The book's rules about arenas come from rules the reader already knows, and the checker has nothing new to keep consistent. A call through the table of a `dyn` costs an indirect call per growth, never per element. A program's own allocator is checked at run time where the library cannot trust it. The cases `p38` to `p45` and `f49`, `f50` of `tests/etapa-4/` and the rounds of an arena from Chapter 16 verify it.
