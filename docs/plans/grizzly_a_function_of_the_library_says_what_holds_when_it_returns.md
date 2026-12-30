---
plan_id: grizzly_a_function_of_the_library_says_what_holds_when_it_returns
project: grizzly
title: A function of the library says what holds when it returns
kind: feature
version: v0.8.0
status: planned
author: LeviGuilherme
created_at: '2026-12-30T04:35:05'
updated_at: '2026-12-30T04:41:08'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-110
milestones:
- name: A
  done: true
  done_at: '2026-12-30'
  by: LeviGuilherme
status_log:
- at: '2026-12-30T04:35:05'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2026-12-30T04:41:08'
  by: LeviGuilherme
  note: Milestone 'A' completed
---

# A function of the library says what holds when it returns

Stage 8 (v0.8.0). Backlog: IMP-110. An attribute only the standard library may write, like `@sequence` and `@inline`; nothing a program can write changes, so the book does not change. No check is dropped: each one is proved, or made once where the function returns.

## What was measured

list_ops takes 1.21 to 1.35 times the C version on every hosted processor, and all of it is the loop that fills the list. In `List.push`, after `grow` made room, the store to `data[count]` checks that `count` is inside `data`, since nothing tells the compiler what `grow` leaves: two comparisons for each value where C has one.

A scratch compiler that takes that one check away by hand (branch `test/prototype-push-guarantee`, to measure only, never to merge), hosted runners of 2026-12-30, 10 runs, each against the C version on the same machine:

| Build | Processor | Grizzly | C | Times C |
| --- | --- | --- | --- | --- |
| dev | AMD EPYC 9V74 | 0.174 s | 0.128 s | 1.35 |
| dev | Intel Xeon 8573C | 0.165 s | 0.132 s | 1.25 |
| check proved | AMD EPYC 9V45 | 0.094 s | 0.100 s | 0.94 |
| check proved | AMD EPYC 7763 | 0.157 s | 0.145 s | 1.08 |

The loop that fills the list then has the machine code of the C version: one comparison and one store for each value.

## What changes

1. **The attribute.** `@after(condition)` on a function of the standard library that returns nothing (`E0217` in a program, as the other attributes of the library). The condition is typed with the parameters.
2. **In the function.** At each place the function returns without an error it tests the condition, once, with the trap `bounds` on the line of the program that called it. In `grow` that is one comparison each time the block is renewed, about ten times for a list of a thousand values, instead of one for each `push`. The compiler does not try to prove the condition inside the function: the length `grow` stores comes from the allocator.
3. **In the caller.** For a condition of the shape `need <= x.field.len()`, a call that returned without an error gives the caller a new fact of `bounds`: the slice has room for the value of the argument. A position `i` is inside the slice when the argument was `i + c` with `c` of 1 or more. The same fact comes from a guard, `if (i < x.field.len())`, in any module, and the room both ways of an `if` leave is there after it. The fact holds while neither the slice nor the position changes and their owner is given to no call.
4. **What the function may touch.** A call that receives a variable takes away every fact about its fields. For a function with `@after` whose only uses of its parameter are fields read and assigned, the new fact is given when the position is a field the function does not assign; a function that lends the parameter, passes it on or assigns it whole gives it only for a position it cannot reach.
5. **The library.** `List.grow` and `Text.grow` get the attribute. The store of `List.push` after `grow` loses its check.

Not in this plan: the attribute in a program (a change to the language that starts in the book, a separate item when the owner asks for it), conditions of other shapes, and the ends of a slice cut with a range (`data[a..b]`), which have no proof in `bounds` today: `List.insert` and the `append` and `push` of the text keep their checks until they do.

## Risks

- **A wrong guarantee.** It cannot remove a check without a proof: what is not proved in the function is checked there, and a function that breaks its own guarantee traps at its return, on the line of the program that called it.
- **A fact kept too long.** The new fact dies with any change to the slice or to what the argument read, as every fact of `bounds` does today; the cases below write the changes that must bring the check back.
- **The test at the return is always there**: one comparison in a path that already calls the allocator.
- **The gain depends on the C compiler less than the three rewrites of `push` tried before**, since the generated loop has one check fewer, but it is measured on hosted runners again before the pull request.

## Cases and documents

- Stage 6: `pass/p80` (a position with room in a slice of a field: the check that leaves and the three changes that bring it back, a list of 5,000 values by `push` and by `insert`, a text of 300 appends), `trap/t26` (the position moved after its guard traps), `fail/f224` (`@after` in a program, on a method and on a function, is `E0217`).
- Tests of the driver: `push` has no check and `grow` has its one test; `insert` keeps its check; a guard on a slice in a field removes the check, and a change to the position, a call with the owner and a new slice each keep it.
- ADR-0068, `docs/architecture/compiler.md`.

## Milestone A

All of the above in one pull request into `dev`, with the hosted measurement of list_ops before and after on the same processor.
