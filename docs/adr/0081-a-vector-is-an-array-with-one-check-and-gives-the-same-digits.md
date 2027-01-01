---
id: 81
title: A vector is an array with one check, and gives the same digits in every processor
status: accepted
date: '2027-01-01'
version: v0.8.0
subsystems: [compiler, runtime, language]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0081: A vector is an array with one check, and gives the same digits in every processor

## Context

Signal processing and neural networks need the vector instructions of each processor, and the language promises two things that vectors usually break: an overflow is never silent, and a program gives the same result everywhere. C joins `a * b + c` in one instruction with one rounding where the processor has it, so the digits change with the machine.

## Decision

- **`Vector<T, N>` is a struct of the library with an array `T[N]`.** Each operator is a loop of the runtime (`grz_lanes.h`) that Clang turns into the instructions of the processor, with no type or extension of one compiler. GCC compiles the same C.
- **The lanes have one check together.** What does not fit is joined in one number while the lanes are computed, and the trap comes after them, in the line of the operator. `wrap`, `sat` and `checked` are valid for a vector as for a number.
- **One order for a sum**: halves, lane by lane. It is written in the book, since a sum of `f32` depends on it. `vector.dot` of `f32` says its own.
- **One rounding for each operation.** The C is compiled with `-ffp-contract=off`, and who wants the single rounding asks for it with `mul_add`, which gives the same digits also where the processor does not have the instruction.
- **Compact numbers only keep.** `F16`, `Bf16` and `Packed` have conversions and no arithmetic. The conversions are written with integers and give the same bits everywhere.
- **`vector.dot` of `i8` is the one function with the instructions of a processor written by hand**, since Clang does not find them in the loop: the ones of x86_64 and of arm64 that multiply and add pairs, which every processor of each family has, and on the ESP32-S3 the unit of vectors, with the interrupts off for one block, since the scheduler does not keep the registers of that unit.
- **`--cpu` is a choice of who builds, and never of the code.** The default stays the baseline of each system. A program built for a processor checks it before `main` and says which instruction is missing, since the other end is a signal with no message.

## Alternatives Considered

- **The vector types of Clang and GCC**: the overflow of a lane is not reported by either, and each has limits of its own for the sizes.
- **A check for each lane**: a jump for each number, which keeps the loop from being vectors.
- **Functions in several versions, chosen while the program runs**: larger programs, and the cost of the choice at each call. It can come later with no change to the language.
- **Arithmetic with `F16`**: most processors do it with `f32` and round at each step, which is slower and less exact than converting a slice once.

## Consequences

A checked sum of vectors of `i32` takes about three times the one of C with no check, since SSE2 needs five instructions for the check of an addition, and is ahead of the checked ones of Rust and Blood. One check at the end of a loop would take most of it out (IMP-127). Masks, division and vectors whose length is of the processor are in FEAT-122. A lane is never a place where the rules of a number change.
