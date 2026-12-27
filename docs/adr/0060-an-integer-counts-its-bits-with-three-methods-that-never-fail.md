---
id: 60
title: An integer counts its bits with three methods that never fail
status: accepted
date: '2026-12-27'
version: v0.7.0
subsystems: [language, compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0060: An integer counts its bits with three methods that never fail

## Context

Systems code asks three questions of an integer all the time: where its lowest bit set is, where its highest is, and how many are set. A bit map of free blocks, a set of pending interrupts, the size in bits of a number and the search of a hash table that compares a group of bytes at once all rest on them, and every processor Grizzly targets answers each in one instruction. Grizzly had no way to ask: the prototype of the map with control bytes (IMP-093) spent 17 of the 66 instructions of a search finding, with tests and shifts, which byte of a group had agreed. C leaves it to compiler builtins whose result for zero is undefined; Rust, Go and Blood give it as functions of the integer types that are defined for every value.

## Decision

- Every integer type has `x.trailing_zeros()`, `x.leading_zeros()` and `x.count_ones()`, beside `bit`, `with_bit`, `field`, `with_field`, `rotl` and `rotr` (Chapter 4 of the book).
- They never fail and have no check. Of zero, `trailing_zeros` and `leading_zeros` give the width of the type and `count_ones` gives 0. A signed value is counted by the bits it is stored with.
- The result is a `u32`, whatever the type of the integer.
- The generated C calls a function of the runtime for each type, written over the builtins of Clang and GCC; the runtime answers zero itself, before the builtin.

## Alternatives Considered

- **An optional result for zero**: every use would have to open it, and the loop over the bits of a mask already tests for zero; the width of the type is the answer that makes `x >> x.trailing_zeros()` and the size in bits of a number come out right with no case apart.
- **A trap on zero**: a check on an operation whose every value has a sensible answer, against the principle of proving more and checking less.
- **Functions of a module (`bits.trailing_zeros(x)`)**: the other bit operations are methods of the integer, and a module would need a generic over the integer types or one function for each.
- **The names of the C builtins (`ctz`, `clz`, `popcount`)**: shorter, but they say nothing to who does not know them; the long names are the ones Rust uses and read as what they count.
- **More methods at once (`trailing_ones`, `leading_ones`, `count_zeros`, byte swap)**: each is one line over these three and a negation; they are added when a program asks.

## Consequences

Three more names every integer has, kept for good. A search over a group of control bytes finds the byte that agreed in one instruction, which is what lets the map with control bytes be measured again (IMP-093). A C compiler that is neither Clang nor GCC, which Grizzly does not support, would need its own form of the three functions in the runtime.
