---
id: 29
title: Proven facts are given to Clang only where they make no program slower
status: accepted
date: '2026-12-17'
version: v0.4.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0029: Proven facts are given to Clang only where they make no program slower

## Context

`bounds` proves facts that remove checks: a position inside its array, a field inside its range (ADR-0028). The C compiler does not see these facts, and they could help it optimize the code around the removed checks. Clang has `__builtin_assume`, which takes a condition the program promises is true; GCC has `__attribute__((assume(...)))` since version 13, but Clang is the reference compiler (ADR-0021). An assumption changes the C compiler's choices in ways that are hard to predict, so it can make code slower as well as faster (R5 of `specs/016-proofs-and-references`).

## Decision

- `grz_rt.h` defines `GRZ_ASSUME(cond)`: `__builtin_assume(cond)` under Clang, and nothing under any other compiler. It is only given a proven fact with no side effect.
- `emit` has two kinds of assumption: the proven range of each field of a struct parameter, at the start of each function of the struct's module (`ASSUME_FIELDS`), and a position whose check was removed and which reads variables only (`ASSUME_INDEXES`).
- A kind is turned on only when `bench/run.py` shows no program of the suite slower with it. Measured for v0.4.0, each kind made `ring_buffer` about 18% faster and `generic_queue` 25% to 45% slower, so both are off: the generated C has no assumption.

## Alternatives Considered

- **Turn both kinds on for the gain in `ring_buffer`**: it trades one program of the suite for another; the rule of ADR-0022 is to prove more without losing speed anywhere.
- **Remove the mechanism**: a later stage that understands the slowdown of the queue would have to write it again.
- **Mark functions with no effect `pure`**: the small functions of the suite are inlined, where the attribute changes nothing, so it was not measured.

## Consequences

The generated C is the same as without this decision, apart from the macro in the runtime. A stage that changes the code `emit` writes, or the C compiler used, can measure the two kinds again by turning on one constant each; the measurement and the reason for each choice go in the performance notes of that stage.
