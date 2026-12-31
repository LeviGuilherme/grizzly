---
id: 73
title: The form of a struct is written, and memory given to the hardware is a loan
status: accepted
date: '2026-12-30'
version: v0.8.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: [67]
amended_by: []
---

# ADR-0073: The form of a struct is written, and memory given to the hardware is a loan

## Context

A register of a manual is a number whose bits have names. A packet and a table of the hardware have a form that the compiler does not choose. A controller that writes to memory by itself (DMA) goes on after the function that started it returned, which no reference of the language describes.

## Decision

- **`@as(T)` keeps a struct in one integer, and `@bits(start, width)` puts a field in it.** The C is that integer, with shifts written by the compiler and no bit field of C, whose order each compiler chooses. A register of that type is read and written whole.
- **What the bits cannot hold is refused**: two fields over one bit (`E0802`), a type with more values than the bits, and, in a register, bits with more values than the type (`E0804`), because the hardware puts there whatever it wants.
- **`@packed` and `@align(n)`** are the attributes of C with the same names. A field with no address of its own, by bits or by place, has no reference (`E0802`), and is read and written by copies.
- **The order of bytes is in the integers** (`to_be`, `from_be`, `to_le`, `from_le`), and they run while compiling.
- **A buffer given to the hardware is a `hardware.Loan`**, a value that holds the reference that writes to it and that must reach `wait(limit)` or `cancel()`. Both stop the hardware before the buffer comes back, so a time that ran out never leaves a controller writing to a freed place. The borrow checks of every reference (`E0501`) and of every value that must be finished (`E0510`) are the whole proof.
- **`unsafe hardware.lend(buffer, transfer)`** makes one: only the manual says that `stop` stops the controller. `esp32s3.Dma` uses it for a copy, which is what tests it in the emulator.
- **A wait with a limit** (`hardware.wait_until`) lets the other tasks run between two looks.

## Alternatives Considered

- **Bit fields of C**: the order, the unit of access and what happens across a byte are of each compiler.
- **A loan that ends by itself when the variable goes away**: the end of a scope would wait for the hardware for an unknown time, without a word in the text.
- **A copy of the bytes to a buffer of the library**: it takes memory twice, and the DMA exists to avoid the copy.

## Consequences

The registers of Chapters 29 and 30 are written as the manual shows them. Two defects of the borrow checks came out with the loans, and were fixed: a function that returned a struct with a reference that writes did not lock what it was lent (BUG-081), and an element read through a slice parameter did not conflict with a live reference to it (BUG-082). A slice kept in a variable is followed to its parts in the same way (BUG-083, fixed after this decision).
