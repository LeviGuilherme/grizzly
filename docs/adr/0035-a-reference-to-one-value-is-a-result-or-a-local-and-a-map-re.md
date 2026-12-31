---
id: 35
title: A reference to one value is a result or a local, and a map removes without rehashing
status: accepted
date: '2026-12-20'
version: v0.5.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: [71]
---

# ADR-0035: A reference to one value is a result or a local, and a map removes without rehashing

## Context

Before stage 5 a reference to one value existed only as a parameter (`ref T`, `const ref T`). A function could return a slice but not the place of one element, so a lookup that should change a value in place either copied it out and back (`Map.get` then `Map.put`) or returned a position for the caller to index again. FEAT-089 asks for a reference to one value as a result and as a local, without a new operator and without new rules of ownership. IMP-052 measured `map_lookup` at 1.79 times the C version: `remove` hashed every key of the map to build the slot table again, `put` with an allocator hashed each key twice, and an integer key went through FNV-1a over its eight bytes.

## Decision

- **Where the form is written** (Chapter 6, rules 1 to 9): `const ref T` and `ref T` are the result of a function and the type of a local; `const ref? T` and `ref? T` allow `none`, with the `?` right after `ref`. Anywhere else, a field, an element, a generic argument, a constant or a parameter of the `?` form, is `E0201` (a field keeps the `E0103` of a reference field that is not `dyn`).
- **The type**: `types::Ty::Ref(T, write)` is the result of a function; `ref? T` is `Ty::Opt(Ty::Ref)`, so `is some`, `else` and `switch` work as for every optional. A call that returns a reference is wrapped in `TExprKind::Deref`, a place that reads and writes the value. A local reference is a `Local` with `by_ref`, as a `ref` parameter is: it names one place for its life, and `r = v` writes through it.
- **Binding** (`check::ref_value`): `&place` for a `ref`, `place` for a `const ref`, or a call that returns one. A `ref` without `&` is `E0502`, a `ref` from a `const ref` is `E0505`, and a reference to a temporary is `E0504`.
- **Origins** (`borrow`): a reference local holds the loan of the place it was bound to, or the loans of the call that gave it, and is used wherever it is read or written through, so the rules of Chapter 6 (`E0501`, `E0504`, `E0506`) hold with no new analysis. A returned reference goes through the check of returned slices.
- **The C** is a pointer: `T *r = &place;`, `const T *` for `const ref`, `NULL` for `none`. The debuggers show the value through C's own pointer display.
- **The map** (`std/map.grz`): `find(k)` gives `const ref? V` and `edit(k)` gives `ref? V`, on both forms, with `from(map)`; `get` keeps copying. `remove` takes its slot out by backward-shift deletion and lowers by one the slots of the pairs after it, with no hash; `put` with an allocator hashes once, and again only after the table grows. An integer, a `bool` and an enum without data hash with one multiply by the golden ratio of SplitMix64 and the high half folded into the low one (`grz_hash_int`); text keeps FNV-1a.

## Alternatives Considered

- **A pointer type with `*`**: a new operator and a second way to write a parameter.
- **`ref?` as its own type**: every optional operation would need a second path; `Ty::Opt(Ty::Ref)` reuses them, and the parser keeps `T?` of a reference from being written.
- **Rebinding a local reference**: two meanings for `r = v`, and an origin that changes along the function.
- **Tombstones in the map**: the table fills with them, and `for` must skip them.
- **Storing each key's hash**: eight bytes per pair to save the hashes of one cluster.

## Consequences

A function can hand out the place of one value, and the map changes a value where it is. The rules a reader already knows from slices and `ref` parameters cover the new forms, and 35 cases of `tests/etapa-5/` hold them, the adversarial ones under the sanitizers. `map_lookup` went from 1.79 to 1.11 times the C version. Pools get `find` and `edit` in stage 6 (Chapter 24). A reference field, a reference in a collection and a `ref?` parameter stay refused; each needs a decision of its own.
