---
id: 43
title: The sums of a loop check their room once for a block of turns
status: accepted
date: '2026-12-24'
version: v0.6.0
subsystems: [compiler]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0043: The sums of a loop check their room once for a block of turns

## Context

In the performance suite, the programs that add in a loop or walk a chain of iterators were 1.4 times slower than Rust in its release mode, which has no overflow checks. The cost was not the check itself: with a way out at each turn, the C compiler cannot use vector instructions. A chain cost more than a loop too, because each value passed through an optional at each step.

## Decision

- **Sums** (`bounds::sums`): a variable that a `for` only adds to, by values of a narrower type, can change in one turn by an amount known when the program is compiled. The loop runs in blocks of 4,096 turns. Before each one, a single test asks whether the variable has room for the whole block. With room, no turn can overflow and none is checked. Without it, the block runs with a check at each turn, and the trap comes at the turn, the line and the moment it always did.
- The body is written twice in C, so a loop inside it, or more than 12 statements, keeps the checks. The development build always keeps them.
- **Chains** (`chain`): a `for` over `filter`, `map`, `limit` and `skip` is written as the loop over the source, with each step as a statement of its body: the same calls, in the same order, and as many. `iter()` and `runes()` are walked as slices and texts are; any other iterator is asked with `next`. A chain that carries a resource or a reference is asked for each value, as before.

## Alternatives Considered

- **One check at the end of the loop**, for unsigned sums: as fast, and allowed only when nothing else in the loop can trap, print or be read, so that nobody sees that the trap came late. The test before the block has no such limits and serves signed numbers too.
- **A flag kept at each turn**: it still stops the vector instructions.
- **Aligning loops by default** (IMP-063): measured in `bench/flags.py` with 32 and 64 bytes. On x86_64 it gains 36% in one program and loses 27% in another, which change from one machine to the next, and the mean stays at 1.01; on arm64 and on Windows it changes nothing. Left out.

## Consequences

`list_ops`, `letters` and `iter_chain` went from 1.4 times the time of Rust to about the same or less, with every check in place. The executables grew by 1%. Checked by `tests/etapa-6/`: `p34`, `p35`, `p37`, `p38` and `t13`.
