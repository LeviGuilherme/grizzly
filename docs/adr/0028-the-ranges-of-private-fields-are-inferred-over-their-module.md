---
id: 28
title: The ranges of private fields are inferred over their module
status: accepted
date: '2026-12-17'
version: v0.4.0
subsystems: [compiler]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0028: The ranges of private fields are inferred over their module

## Context

The queue of Chapter 17 and the ring buffer of Chapter 7 keep their invariant in private fields: `count` stays between 0 and `N`, `head` below `N`. Every function of the module reads them, so every read of `data[head]`, `count + 1` or `head + 1` kept its bounds or overflow check, and `generic_queue` ran at 1.87 times C (`bench/run.py` before this plan, in the performance notes of `specs/016-proofs-and-references`; IMP-013). A C compiler cannot remove these checks: the range of a field is a fact about every function of the module together, not about one of them. Chapter 14 makes the module the boundary of a type's invariant, since only its functions can name a private field. The owner's rule is that the book is not changed to make a proof possible, so no annotation can be asked of the programmer (R4 of `specs/016-proofs-and-references`).

## Decision

- A new pass, `fields` (`src/fields.rs`), runs after `check` and `borrow` and before `bounds`, and proves a range `0..=hi` for private integer fields of a type with no negative value that are not `@cell`.
- **Candidates**: a field compared with a constant in a condition, or given `e % n`, gets `hi` from the largest of those constants (`n - 1` for a remainder). A candidate whose end is below zero is dropped.
- **Induction**: every candidate is assumed wherever the field is read through a variable (`q.count`), and every write is checked against it with the facts of `bounds`: struct literals in functions and in module constants, assignments, compound assignments, and `&` of the field, which may store anything. The zero value is in every range. A field with a write that may leave its range is dropped, and the rest are checked again until nothing is dropped.
- **Use**: `bounds` reads the surviving ranges as facts, for positions and for overflow, and also removes the overflow check of `x op= v` whose result always fits.
- Only the field's module can write it, so only its functions matter. The pass reads every function of the program today; when stage 10 compiles modules on their own it reads those of the module.

## Alternatives Considered

- **A range type on the field, written by the programmer**: the book does not write one, and it is not changed to make a proof possible.
- **Struct invariants written as contracts**: a new construct of the language, which is the book's to decide.
- **A general abstract interpretation over loops**: stage 12 of the performance path; it needs the intermediate representation of stage 11.

## Consequences

`generic_queue` runs at 0.95 times C and `ring_buffer` at 0.91 (`bench/run.py --runs 10` after the change, in the same notes; the stage evaluation, `bench/results/v0.4.0-evaluation.md`, gives 0.93 and 1.03), both within the 5% of SC-002, and `Map<K, V, N>.count` of the library gets its range too. Compile time grows by one pass over the program per round of the fixed point, and a round drops at least one candidate. A write the audit cannot see would make the proof unsound, so every new way to make a value of a struct (a new literal form, a builtin that writes a struct) must be added to the audit; the cases `p53`, `p54` and `t18` to `t21` of `tests/etapa-4/` hold it, with a pass case for each proof and a trap case for each kind of write.
