---
id: 39
title: A function as a value is two addresses and a closure is a struct of its captures
status: accepted
date: '2026-12-24'
version: v0.6.0
subsystems: [compiler, runtime, editors]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0039: A function as a value is two addresses and a closure is a struct of its captures

## Context

Chapter 22 gives Grizzly functions as values, closures that borrow what is around them, and `Closure<F, N>`, which carries copies (FEAT-031). It promises no allocated memory, the same rules as any reference, and the code of a loop written by hand when a template receives the closure. In C a pointer to a function has no place for what was captured, and calling a function through a pointer of another type is undefined.

## Decision

- **A closure is a struct and a function** (`src/check/closures.rs`, `ClosureOf` in `sigs`). The struct holds each captured variable by `const` address, by address when the body changes it, or by value for a name in `[ ]`. The function receives these fields first and then its own parameters. The phases after `check` see a struct, a function and references.
- **A `fn` value** is `{ call, env }` in C, one type per signature. A function given by its name goes through a small static function that ignores `env`, so a constant table is possible. There is no null `fn` and no zero value (`E0209`).
- **A parameter bound by a `fn` type**, `F: bool fn(u8)`, receives the type of the closure itself, so the call is direct and the C compiler puts the body in the loop. A template used inside itself with closures that never end is `E0707`, also when what it asks for doubles at each step.
- **The loans** (`borrow`): making a closure takes the references it captures, for writing where it changes the variable, and it is then a reference like any other. A call through a `fn` counts as a read. A closure that changes a variable cannot give a reference to it (`E0501`), and none keeps in a captured variable a reference it received (`E0508`). A result that is a reference may come from any reference given in the call, or from what was captured. An instance of a template that takes references from a function it does not know is checked again with the captures of the closure given.
- **`Closure<F, N>`** (`src/std/closure.grz`, `@closure`): the address of the code, the address of the function that releases what is carried, or none, and `N` bytes. It is moved and never copied, and what it carries is only read (`E0208`). More than `N` bytes is `E0215`. `auto` in place of `N` is counted by the compiler in a local variable and in a result, and is `E0216` in a `pub` item or a field.
- **A closure of the wrong shape** is `E0205` at the closure, also when only the result is wrong.
- **The debuggers** show a function by its name and a closure by the function it is written in.

## Alternatives Considered

- **A bare pointer for a function that captures nothing**: two kinds of `fn`, and a conversion between them.
- **Code written on the stack to carry the captures**: forbidden by many systems, and by every microcontroller with protected memory.
- **Two types, one that reads and one that writes**, as `Fn` and `FnMut` in Rust: one more thing to learn. The only closure that needs it is refused where it is written.
- **Counting every call as a change**: it would refuse two results in use at once, as in `longer(pick(a), pick(b))`.
- **Expanding the body at each use**: it breaks `return` and the lines of the debugger.

## Consequences

One notation serves a table of actions, an argument and a template, and the cost of each is visible in the type: an indirect jump for `fn`, a copy per use for `F: fn`. A behaviour with a state that changes is still a struct with a method. Checked by `tests/etapa-6/` (`p13` to `p16` and the cases of `E0205`, `E0208`, `E0215`, `E0216`, `E0501`, `E0503`, `E0508`), by `tests/debugger.rs` and by the fuzzer, which writes closures of the three kinds.
