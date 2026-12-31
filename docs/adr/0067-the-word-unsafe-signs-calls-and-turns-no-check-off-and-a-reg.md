---
id: 67
title: The word unsafe signs calls and turns no check off, and a register is a type the program cannot make
status: accepted
date: '2026-12-30'
version: v0.8.0
subsystems: [compiler]
supersedes: []
superseded_by: []
amends: []
amended_by: [73]
---

# ADR-0067: The word unsafe signs calls and turns no check off, and a register is a type the program cannot make

## Context

Chapters 29 and 30 give a program two things the compiler cannot check: a reference to an address that the person read in the manual of a chip, and, later, C functions and raw pointers. Rust marks a block, inside which more is allowed, and the block grows. C marks nothing.

## Decision

- **`unsafe` goes before an expression**, as `try` does, and signs the calls of `unsafe` functions in it. A call not signed and a word with nothing to sign are both `E0801`, so the marks of a program are exactly its places. The word does not reach into a closure, which runs later.
- **It turns no check off.** `src/signed.rs` runs beside the other checks and gives them nothing: the tree they read does not have the word.
- **A package says `unsafe = true`** in its project file, and `grizzly check --unsafe` lists every mark of the program and of its dependencies.
- **A register is a type of the library**, `Reg<T>` or `ReadReg<T>`, with no zero value and no copy, so a program cannot make one: it only gets a reference to a struct of them, by `hardware.at`, the one signed call. Its reads and writes are volatile accesses of the size of `T`.
- **`@at(offset)` places a field of any struct**, checked against overlap and alignment (`E0802`), and the C is written in the order of the offsets with the gaps filled.
- **Two calls of `hardware.at` with the same constant address are `E0501`**: they would be two references that change one value.

## Alternatives Considered

- **A block `unsafe { }`**: what is signed is no longer visible in the line, and code that needs no mark ends up inside.
- **Registers as volatile fields**: reading and writing would look like memory, and `port.data += 1` would be two accesses that nobody wrote.
- **`@packed` structs**: every read of a field out of its alignment would need another form in C; an offset that the alignment refuses is an error of the description.
- **An address as part of the type**: the ESP32-S3 has three equal serial ports, which would be three types.

## Consequences

The driver of Chapter 29 signs three lines, and the rest of it is checked as any program. The compiler trusts the address: a wrong one is a wrong program. C functions and raw pointers join the same rule with the stage's plan of C both ways. Checked by `tests/etapa-8/` and `tests/boards.rs`.
