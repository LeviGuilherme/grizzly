# Feature Specification: Restrictions and vectors

**Feature Branch**: `feat/041-restrictions-and-vectors`

**Created**: 2026-12-31

**Status**: Approved

**Input**: The fifth of the six plans of stage 8 (`specs/037-boards/spec.md`), release v0.8.0:

- **FEAT-044**: `forbid`, the part that plan 2 left.
- **FEAT-090**: `@no_traps` on a function.
- **FEAT-085**: `std.vector`.
- **FEAT-086**: short floating point and small integers for quantized data.
- **IMP-051**: a neural network on the ESP32-S3.
- **IMP-104**: what is left of `text_parts` against its target.
- **BUG-088**: a plain value is refused as an argument for an optional parameter, which the owner decided that the compiler accepts.

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first. Chapter 30 already describes `forbid` and `std.vector`.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| `forbid` with five restrictions, and `E0905` | Ch. 30, 34 | Refused as "later" |
| `Vector<T, N>` with `load`, `sum`, `+`, `*`, `+=`, `wrap` and `sat` | Ch. 30 | Nothing. `Type<arguments>.function()` and `+=` on a type that declares `Add` are refused by the compiler too |
| `@no_traps`, 16-bit floats, packed small integers | Not there | Nothing |

## Clarifications

### Questions for the owner

Confirmed by the owner with the approval, on 2026-12-31.

- Q: Does `trap`, in `forbid` and in `@no_traps`, look inside the functions that are called? → A: yes. A call to a function that may trap is a place that may trap, also when it is of a dependency or of the library. Without that, moving a line to another function would hide it, and the promise of the book, that the program does not stop, would be false.
- Q: Are the 16-bit floats new basic types of the language? → A: no. `F16` and `Bf16` are types of the library that keep a number in two bytes; the arithmetic is done in `f32`, as the programs of inference do. No keyword is added, and there is no doubt about how each operation rounds.
- Q: How are 4-bit integers written? → A: with the types with a range that exist. `Packed<T, N>` keeps each value in the bits that the range needs: 4 for `i8 in -8..8`.
- Q: Does a program choose a newer processor? → A: yes, with `--cpu`, on the command line only. Without it nothing changes, and the program runs on any computer of 64 bits. It is not in the backlog items; the measures of R2 are the reason to propose it.
- Q: Does the same program give the same `f32` on every processor? → A: yes. Today Clang joins `a * b + c` in one operation, with one rounding less, where the processor has it, and the last digit changes from one computer to another. The compiler starts to refuse this, and `mul_add` asks for it by name.

## The rules

### Restrictions of a package

1. `forbid` in `[package]` is a list with `recursion`, `allocator`, `float`, `panic` and `trap`. Another name, or a name twice, is `E0306`.
2. What a package forbids and its code does is `E0905`, at the place, and the message has the restriction. It is valid for the code of the package, in every target and instance, and not for its tests nor for its dependencies.
3. `recursion`: a function of the package that may call itself, directly, through others, or through a function held as a value.
4. `allocator`: a value of `mem.Allocator`, or of a type that is one, in a variable, a parameter, a field or an expression.
5. `float`: `f32`, `f64`, `F16`, `Bf16` and a number with a decimal point.
6. `panic`: a call of `panic`.
7. `trap`: a place where a trap is possible after the proofs. That includes `panic`, and a call of a function of a dependency or of the library that has such a place. The end of the stack is not in it: `recursion` is what makes the stack calculated.
8. `grizzly doc` shows what a package forbids to itself.

### `@no_traps`

9. A function with `@no_traps` has no place where a trap is possible, as in rule 7, and neither do the functions that it calls. One that has is `E0905`, at the first place, with a note for the way to it. A call through a `fn` or a `dyn` is one of those places.
10. It is valid for each instance of a template. It is allowed also in an `interface`: then every implementation is held to it, and the call through `dyn` is accepted.
11. The contract of the function counts as known inside it. The caller that is not proved to meet it is a place of the caller.
12. The build with and without `@no_traps` gives the same program.

### Vectors

13. `Vector<T, N>` of `std.vector`: `T` is an integer or a float, and `N` is 2, 4, 8, 16, 32 or 64. Another is an error where it is written.
14. `Vector<T, N>.load(slice)` takes a slice of `N` elements, `Vector<T, N>.of(x)` repeats a number, `v.store(&slice)` writes it, and `v[i]` is a lane. The size is `N` times the one of `T`, with its alignment.
15. `+`, `-`, `*` and their `+=`, `-=`, `*=` are lane by lane. One lane that does not fit is the trap `overflow`; inside `wrap` it goes around, and inside `sat` it stops at the limit. `checked` gives `none` when one lane does not fit.
16. `min`, `max` and `mul_add` are lane by lane. `==` compares all of them. `sum` adds the lanes by halves, the first half with the second, until one is left, for every type and processor; `a.dot(b)` is the sum of the products.
17. `vector.dot(a, b)` of two slices of the same length is the sum of the products. For `i8` and `i16` the result is an `i64`; for `f32` it is added in 8 lanes, by the rule of `sum`, and the rest in order. On the ESP32-S3 the one of `i8` uses the vector instructions of the chip.
18. The result is the same on every processor. An `f32` is never kept with more digits, and `a * b + c` is never joined; `f32.mul_add` and the one of a vector do it, with one rounding.
19. A template with arguments may be named to call a function of the type: `Vector<f32, 8>.load(a)`. It is valid for every type.
20. `+=`, `-=` and `*=` are valid for every type that declares `Add`, `Sub` or `Mul`.

### Quantized data

21. `F16` and `Bf16` of `std.quant` have two bytes. `F16.of(x)` rounds an `f32` to the nearest, ties to even; `f.f32()` is exact. Infinite, not a number and the smallest numbers are the ones of IEEE 754. There is no arithmetic between them (`E0201`, whose help is to convert).
22. `quant.widen(from, &to)` and `quant.narrow(from, &to)` convert whole slices.
23. `Packed<T, N>` keeps `N` values of an integer type with a range in the fewest bits of 1, 2, 4 or 8 that hold it, the first value in the lowest bits. It has `get`, `set`, `len` and `unpack(from, &to)`. Its bytes may be given and taken, and one outside the range is the trap `convert` when it is read.
24. `quant.scale(sum, multiplier, shift)` is the return to 8 bits of a sum, rounded to the nearest and with a limit, with integers only.

### Processors

25. `--cpu <name>` of `build`, `run` and `test` compiles for a processor by the name of the C compiler, as `x86-64-v3`, and `--cpu native` for the one of the computer. A name that it does not have is an error of the command. With the target of a chip it is refused.
26. A program built so checks the processor when it starts. On one that does not serve, it writes what is missing and ends with 1, in place of an illegal instruction.

### Arguments

27. A plain value is accepted as the argument of an optional parameter, as it is in an assignment.

## User Scenarios & Testing

### User Story 1 - The controller of a brake (Priority: P1)

1. **Given** the package of Chapter 30 with `forbid = ["recursion", "allocator", "trap"]`, **When** an edit adds a sum that may not fit, **Then** `check` gives `E0905` at the line.
2. **Given** a function with `@no_traps` in a program with no `forbid`, **When** a function that it calls gains a position that is not proved, **Then** the error shows the way to it.

### User Story 2 - The same arithmetic everywhere (Priority: P1)

1. **Given** `dot` of Chapter 30, **Then** it gives the same bits on Linux, macOS, Windows, the ESP32-S3 and the Uno.
2. **Given** a vector of `i32` and one lane that does not fit, **Then** the trap has the line of the sum.

### User Story 3 - A network on the board (Priority: P2)

1. **Given** the network with weights of 8 bits, trained to read digits of 8 by 8, **When** it runs in the emulator of the ESP32-S3, **Then** each answer is the one of the same network in C.

### Edge Cases

- `forbid` in a dependency; `trap` in a package that is a library, whose templates have no instance; an `@test` that traps; a trap in the end of a value, in `==` derived from the fields and in a closure.
- An empty slice given to `dot`; a slice whose address has no alignment for the instructions of the chip; `i8` of -128 in the four corners.
- `dot` inside a handler of an interrupt that stopped another `dot`.
- `N` that is not a power of two; a vector in a constant, in a field, in `==`, given by value and in a `for`; a vector on the Uno.
- The conversion of every one of the 65,536 values of `F16` and `Bf16`, and the halves between two of them.
- `Packed` with an odd count of 4 bits; a range that does not begin at zero.
- `none` and a plain value for an optional of an optional, of a reference and of a type with a range.

## Success Criteria

- **SC-001**: `dot` of Chapter 30 with `Vector<f32, 8>` takes at most 1.05 times the C written with the vector types of Clang.
- **SC-002**: The checked sum of vectors of `i32` is ahead of the checked ones of Rust and of Blood, and its time against the one of C with no check is in the report. (The plan asked for at most 2.5 times the one of C. A processor with no instruction for it needs five instructions for an addition with its check and one without it, so the number is about 3; IMP-127 has the way to go further.)
- **SC-003**: `vector.dot` of `i8` takes at most 1.1 times the plain loop of C, and at least 10 times fewer instructions than it on the ESP32-S3.
- **SC-004**: The network answers as the one in C for each of the 397 digits left out of the training, in the emulator. The report has the size and the instructions of both, and says that the time of a real board was not measured.
- **SC-005**: `text_parts` runs at most at 1.5 times C on two hosted runners, with no check dropped.
- **SC-006**: `dot` of Chapter 30 compiles with `@no_traps`.
- **SC-007**: A program that uses nothing of the plan keeps its C, but for the checks that the new proofs take out, the option of rule 18, whose cost is measured on x86_64 and arm64, and the names for the linker in a program with C (BUG-094).
- **SC-008**: Every rule has a case in `tests/etapa-8/` and a paragraph in `docs/spec/`.

## Assumptions

- No real board is used, and no processor with instructions that the hosted runners lack.
- Not in this plan, and recorded for later: comparisons that give a mask, division of vectors, and vectors of the length that the processor has (SVE, RISC-V V).
- The digits are the ones of the Optical Recognition of Handwritten Digits set of UCI (CC BY 4.0), with the credit in `NOTICE`.
