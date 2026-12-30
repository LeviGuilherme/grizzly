---
id: 68
title: A function of the library says what holds when it returns
status: accepted
date: '2026-12-30'
version: v0.8.0
subsystems: [compiler, library]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0068: A function of the library says what holds when it returns

## Context

The compiler removes a bounds check when it can prove the position, with what it knows inside one function. A call ends that knowledge: nothing says what the function called leaves. In `List.push`, after `grow` made room, the store to `data[count]` is checked against the length of `data` for every value, where the C version of the same loop has one comparison. In list_ops this is the whole difference to C: 1.25 to 1.35 times the C version on hosted runners, and 0.94 to 1.08 times with that one check taken away by hand in a scratch compiler, each against the C version on the same machine.

Three ways of writing `push` in the library without the check being repeated were measured before (IMP-110); each depends on how the C compiler arranges the loop.

## Decision

- The standard library may write `@after(condition)` on a function that returns nothing (`void` or `void!E`). The condition is typed with the parameters of the function, like a `where`.
- The function tests the condition at each place it returns without an error, once, with the trap `bounds` on the line of the program that called it. A guarantee is never taken on trust: it is tested where it is given.
- A caller uses a guarantee of one shape, `need <= x.field.len()` for two parameters of the function: after `try x.grow(i + c)` it knows that `i + c` positions fit in `x.field`. A position `i` of that slice then needs no check when `c` is 1 or more. The same fact comes from a guard, `if (i < x.field.len())`, in any module.
- The fact holds while the position and the slice are not changed and their owner is given to no call. The call that gave it keeps what is known of the fields the function does not assign, when all the function does with its parameter is read and assign fields; a function that lends its parameter, passes it on or assigns it whole gives the fact only for a position it cannot reach.
- The attribute is the library's alone, like `@sequence`, `@text`, `@walk`, `@release` and `@inline`: in a program it is not an attribute (`E0217`), on a function and on a method. It is not part of the language and the book does not describe it. `List.grow` and `Text.grow` have it.

## Alternatives Considered

- **A guarantee the compiler must prove inside the function, or refuse**: the length of the block `grow` stores comes from the allocator, through an interface, so the proof would need the same guarantee on every allocator, the ones a program writes included. Testing at the return costs one comparison each time the block is renewed, about ten times for a list of a thousand values.
- **The attribute for any program**: a change to the language, which starts in the book. It can be opened later with what the library learns from using it, and nothing here prevents it.
- **Rewriting `push`** so that the C compiler sees the room: measured three ways, each better in one part and worse in another, by the layout the C compiler chooses.
- **Dropping the check in `push` by hand in the emission**: a check removed with no proof, which the project does not do.

## Consequences

`push` on a list with an allocator stores with one comparison for each value, the one that asks whether the block is full. No check is dropped: the one that left `push` is made in `grow`, where a wrong guarantee stops the program. A slice cut with a range (`data[a..b]`) has no proof of its ends yet, so `insert` and the `append` of a text keep their checks; the guarantee of `Text.grow` is tested and waits for that. A new kind of fact in `bounds` is one more thing its rule of what a statement changes has to keep right, which the tests of the driver and the cases of the suite cover.
