---
id: 20
title: A pure checked choice is emitted without a jump for Clang
status: accepted
date: '2026-12-14'
version: v0.3.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: [21]
---

# ADR-0020: A pure checked choice is emitted without a jump for Clang

## Context

hailstone was the weakest program of the performance suite: 1.53 times the time of C with Clang 18. The C version computes `3 * n + 1` and `n / 2` and picks one with a conditional move. The Grizzly version cannot: the overflow check of `3 * n + 1` is a jump on the odd side, so the C compiler keeps a jump on `n % 2`, which the processor cannot predict. Rust with overflow checks has the same jump (2.0 times C).

IMP-012 proposed keeping a failed check in a flag and testing it before the next visible effect. Measured by hand on the generated C of hailstone with Clang 18 (times of Grizzly over C):

| Form of `next` | Clang | GCC 13 |
| --- | --- | --- |
| Today: a checked operation that jumps to the trap | 1.53 | 1.22 |
| Flags tested before `return` | 2.05 | |
| Flags tested at the caller's loop, after the call | 1.65 to 2.05 | |
| Both sides computed, `__builtin_*_overflow` flags, choice by `?:` | 2.0 | |
| Both sides computed, flags by comparison with the limit, choice by `?:`, flags of the side taken tested before `return` | 1.05 | 1.32 |

With a flag alone, Clang turns the flag back into the same jump, and the overflow builtins keep a `mul` with its overflow flag where C uses `lea`. Only the last form removes the cost, and it does not move the trap: it still happens at the line of the operation that failed and before anything else the program does.

## Decision

In a function body, an `if` whose two sides each assign the same local, or each return, a value of an integer or `bool` type, with a condition and values that are pure (locals, parameters, constants, comparisons, logical operators, integer `+`, `-`, `*`, unary `-`, `/` and `%` by a constant other than 0 and -1, shifts by a constant smaller than the width), is emitted twice by `src/emit.rs`:

- Under `#if defined(__clang__) && defined(__OPTIMIZE__)`: the condition, then both sides with every checked `+`, `-`, `*` and unary `-` written as `grz_f<op>_<T>(a, b, &flag)` (or `grz_f<op>k_<T>` when an operand is a constant, which compares with the limit), each with its own flag; then `if (__builtin_expect(c ? (flags of the first side) : (flags of the second), 0))` around one `if (flag) grz_trap("overflow", <file>, <line>);` per flag of the side taken, in order; then `x = c ? a : b;` or `return c ? a : b;`.
- Under `#else`: the code of today.

A `return` form is used only when no block of the function has anything to clean up. The development build compiles at `-O0`, so it takes the `#else` form and the debugger stops on every line as before. GCC also takes the `#else` form. The functions are in `src/rt/grz_rt.h`, in `GRZ_INT_OPS`.

## Alternatives Considered

- **Deferring a failed check to the next visible effect (IMP-012 as first written)**: measured slower (table above); it also needed a rule in the book on what counts as a visible effect. Dropped.
- **A general if-conversion phase over the typed tree**: much larger, and the C compiler already does it when no check is in the way; this decision only removes the check from the way.
- **Deciding in the driver from the compiler's name**: the generated C would depend on the machine that emitted it; the preprocessor test keeps one C text for every compiler.
- **The same form for GCC**: it made hailstone slower with GCC 13 (1.22 to 1.32), so GCC keeps today's form.

## Consequences

- hailstone runs at 1.05 times the time of C with Clang; the language, the book, the messages and the traps do not change.
- Each qualifying `if` appears twice in the generated C, which makes `emit-c` output longer.
- Only the innermost choice with one statement per side qualifies; nested choices and longer sides are left to the range analysis of stage 12 (FEAT-069) or a later item.
- Verified by `tests/etapa-3/trap/t03_choice_traps_at_its_line.grz`, `t04_choice_names_the_side_taken.grz` and `pass/p12_choice_side_not_taken.grz` in the release build, by the unit tests in `src/driver.rs`, and by the performance suite.
