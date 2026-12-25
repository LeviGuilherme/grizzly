---
id: 44
title: A map keeps the place of a key that left, and its hash has a secret
status: accepted
date: '2026-12-24'
version: v0.6.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0044: A map keeps the place of a key that left, and its hash has a secret

## Context

A `Map` keeps the order of insertion, as Chapter 16 says. Taking a key out moved every pair after it and built the table again, so emptying a map took time that grew with the square of its size (BUG-057). The hash was also the same in every program, and whoever chose the keys could put them all in one slot: 50,000 of them took 2 seconds.

## Decision

- In the form with an allocator, **the place of a key that leaves stays empty**, marked in a set of bits before the table, which `for` goes over (`@walk(data, count, table, homes)`). When the pairs fill the block and at least half are empty places, the map packs them instead of growing. The number of slots is a power of two.
- `Map<K, V, N>` still moves the pairs after the one that leaves, with one block copy: `N` limits the work.
- **The hash has a secret of 128 bits**, drawn by the runtime when the program starts (`rand_s` on Windows, `getentropy` elsewhere). Integers go through one multiplication of 128 bits, folded; texts and other bytes, through SipHash-1-3. Nobody turns it on.
- Where the system gives no random numbers, as on a board, the secret is a fixed number, and the book says so. The search of `grizzly test --fuzz` uses it too, so that a failure repeats.

## Alternatives Considered

- **The last pair in the empty place**: it breaks the order that Chapter 16 promises.
- **SipHash for integers too**: 1.2 times the time of Rust in `map_lookup`.
- **A secret for each map**: more work for each one, and nothing gained while the order of the slots does not show.

## Consequences

Emptying a map takes time proportional to its size. `hash()` changes from one run to another, which Chapter 18 now says; the order of a `for` does not. Checked by `tests/etapa-6/` (`p31`, `p32`).
