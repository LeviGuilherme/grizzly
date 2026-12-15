---
id: 24
title: The backing type of an enum follows its name, as in C23
status: accepted
date: '2026-12-15'
version: v0.3.0
subsystems: [compiler, book]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0024: The backing type of an enum follows its name, as in C23

## Context

Chapter 10 of the book lets an enum whose variants stand for numbers of the outside world (a register value, a protocol code) declare the integer type that holds them and the value of each variant: `enum Baud : u32 { Slow = 9600, Fast = 115200, }`. The compiler, the grammar of Appendix E (`enum_decl` in `docs/grammar/grizzly.lark`) and Chapter 30 (`pub enum Irq : u8`) follow that form, but no record said why the type goes after the name and not after the keyword (`enum: u32 Baud`). Grizzly is written like C for people who know C (`docs/product/VISION.md`), and C23 gives an enum a fixed underlying type with `enum Baud : uint32_t { ... }`; C++11 writes `enum class Baud : uint32_t`, and C# and Swift use the same order.

## Decision

- The backing type of an enum is written after its name and before the braces, separated by a colon: `enum Name : type { ... }`. With generic parameters it comes after them, as `enum_decl` in Appendix E says.
- Every type declaration starts with its keyword and its name (`struct Wave`, `enum Mode`, `interface Shape`), so a search for `enum Baud` finds the declaration and the editor grammar, the formatter and the parser read every declaration the same way.
- `: type` is read as "is held in a `type`", a property of the enum being declared, as in C23, C++ and C#.
- The book is the source of this rule (ADR-0004); this record only gives its reasons.

## Alternatives Considered

- **`enum: u32 Baud { ... }`, the type after the keyword**: no language a C programmer knows writes it, the name no longer follows the keyword, and the type reads as a qualifier of the keyword rather than of the type being declared.
- **An attribute, as Rust's `#[repr(u32)]`**: hides a property that changes what the enum is (a number of a known width, with a checked conversion back) in an annotation away from the type, and is not how C writes it.

## Consequences

Code written with C23 enums of a fixed type ports to Grizzly with the same shape, and a declaration is found by its keyword and name. Nothing changes in the compiler, the grammar or the book. A later declaration that needs a base or a bound (an interface an enum implements, for example) has to find its place without colliding with `: type`; a stage that brings one decides it with a record that amends this one.
