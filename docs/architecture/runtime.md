---
title: C Runtime
summary: 'The C header embedded in every generated program: traps, checked operations and output.'
code: [src/rt]
---

# C Runtime

The C header embedded in every generated program: traps, checked operations and output.

## Responsibilities

The C header `grz_rt.h`, embedded in the compiler binary and included by every generated file. It holds every operation that can fail at run time, so the emitter never writes raw C arithmetic, division, shift or conversion. It has no allocator, no threads and no global state. It is licensed under MIT-0 because it ends up in every compiled program. It is written in stage 1.

## Structure

- `grz_trap(kind, file, line)`: writes `trap: <kind> at file:line` to standard error and exits with code 101.
- `static inline` functions for checked index, division, conversion and shift.
- Addition, subtraction, multiplication and negation in three variants per integer type: checked (trap `overflow`), `wrap` and `sat`.
- Output functions used by `std.io`: integers in decimal, `bool` and text.

## Behavior

Signed arithmetic is done in unsigned types and converted back. Divisors and shift counts are checked before the operation. Trap kinds in stage 1: `bounds`, `convert`, `div`, `shift`, `overflow`.

## Interfaces

Included by the C that the [compiler](compiler.md) emits. Calls only the C standard library.

## Decisions

- [ADR-0003](../adr/0003-emit-c11-and-rely-on-an-existing-c-compiler.md): emit C11, with all checked operations in the runtime.
