# Feature Specification: At compile time

**Feature Branch**: `feat/038-at-compile-time`

**Created**: 2026-12-30

**Status**: Draft

**Input**: The second of the six plans of stage 8 of the roadmap (`specs/037-boards/spec.md`), release v0.8.0:

- **FEAT-043**: functions that run at compile time and type reflection, with the attributes of fields that reflection reads.
- The part of **FEAT-044** that is `[options]`. The rest, `forbid`, is of plan 5, which closes the item.
- Several targets for one package, and the choice between them (Chapter 31).

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first. Chapters 31 to 34 already describe the feature.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| `if` with a constant condition leaves one side out | Ch. 31 and 32 | Both sides are checked and emitted |
| `std.target`, `std.build`, `import options` | Ch. 31 and 32 | None exists |
| `targets = [...]`, `check --all-targets` | Ch. 31 and 34 | One target, plan 1 |
| `[options]`, `--option`, `--all-options` | Ch. 32 to 34 | Refused as not delivered yet |
| A constant computed by a function, `const_steps` | Ch. 32 and 34 | A constant is made of literals, constants and operators |
| `assert` outside functions | Ch. 32 | Not in the grammar of the compiler |
| `T.size`, `T.align` | Ch. 30 and 32 | Only `T.min` and `T.max` |
| `T is Interface`, `T.name`, `T.kind`, `T.fields`, `T.variants` | Ch. 32 | Nothing |
| A contract calls a function that could run at compile time | Ch. 12 | Refused, `E0201` |

Not in this plan: `heartbeat` on the ESP32-S3, which waits a second between beats and needs `std.time` on the chip (plan 3); it runs on the computer here. `std.json`, which is of v0.9.0 (FEAT-048). `@packed` and the other attributes of format (plan 3): the help of `E0903` that names `@packed` comes with them.

## Clarifications

### Session 2026-12-30 (to be confirmed by the owner with the approval of the plan)

- Q: What can a program do with `T.variants`, whose variants have only a `name` in the book? → A: each one gains `value`, in an enum whose variants carry no data, so a program writes the name of a value and finds the value of a name. Without it the list serves only to be counted.
- Q: Which attributes of a field does reflection read (FEAT-043)? → A: two, fixed by the language. `@named("temp_c")` gives `field.label`, which is `field.name` without it, and `@skip` gives `field.skip`. The library that writes the field decides what to do with them. A free text for each library, as the tags of Go, would let a wrong name pass in silence.
- Q: Does a `switch` with a constant value also keep only one case? → A: yes, as the `if`. The other cases are read, and the `switch` still has to cover every variant.
- Q: What if two packages ask the same dependency for different values of an option? → A: it is `E0306`, unless the program itself gives the value in its own `[dependencies]`, which then wins. One program has one copy of each package.
- Q: What does `--all-options` check? → A: the default values, and then each boolean option changed alone. Every combination of ten options would be a thousand checks.
- Q: Which operations with floating point run at compile time? → A: the ones whose result the standard fixes: the four operations, comparisons, conversions and the square root. Others may differ in the last digit from one system to another, and the same code must always give the same program.

### Decided before

- One language for both times, no macros and no preprocessor (Chapter 32, ADR-0049).
- Every check stays in every mode of compilation (Chapter 32).
- The compiler is one crate with no dependencies (ADR-0002).

## The rules

### Conditions known at compile time

1. A condition is known when it is made of literals, constants, `std.target`, `std.build`, options, the constants of a type and `T is Interface`, with operators and with calls that rule 13 allows. `a && b` is known when `a` is known and false, and `a || b` when `a` is known and true.
2. An `if` with a known condition keeps one side, and a `switch` over a known value keeps one case. The other sides give no code, are not checked for types, ownership or target, and do not count for the paths of the function. A `while` with a known condition is as before.
3. A side left out is still parsed, and its names are looked up: a name that exists nowhere is `E0101`. A module whose uses were all left out does not enter the program, nor its import counts as a use (`E0305`).
4. Inside a template, a side that depends on `T` is checked in each copy, with the type of the copy. What does not serve there is `E0702` at the use of the template.
5. `target.os`, `target.arch`, `target.endian`, `target.pointer_bits` and `target.name` have the values of the target. `build.debug`, `build.release` and `build.test` have the ones of the command; `check` has `build.debug`.

### Several targets

6. `targets` in `[build]` has the targets of a package, and the first is the one of `build`, `run` and `check` with no `--target`. `target` and `targets` together, an empty list, or a name twice is `E0306`. A `--target` outside the list is a usage error.
7. A dependency that lists its targets and does not have the one of the program is `E0307`. One that lists none says nothing.
8. `grizzly check --all-targets` checks once for each target of the list, says `ok` or the errors of each, and ends with 1 if any has errors. `--target` with it is a usage error.

### Options

9. `[options]` gives each option a name and a default value, a `bool`, an integer or a text, which is also its type. `import options` reads the ones of the package where it is written; `options` is not the name of a module of a package. An option that does not exist is `E0904`, with the nearest name. An integer option is as the literal in its place.
10. The program gives its values with `--option name=value`, and the ones of a dependency with `options = { ... }` in `[dependencies]`. A name that does not exist is `E0904` in the file and a usage error in the command; a value of another type is `E0306`. Two different values for one package are `E0306`, unless the program gives its own.
11. `grizzly check --all-options` checks with the defaults and then with each boolean option of the package changed alone. With `--all-targets`, each target has all of them.

### Functions at compile time

12. The value of a constant, the condition of an `assert` outside functions, a length and an argument of a template may call functions. The call runs in the compiler, with the types and the checks of the target.
13. A function can run there when everything it executes depends only on its arguments. Files, the screen, the heap, tasks, channels, time, variables of a module, pools and `unsafe` cannot: `E0901` at the call, with the place of the first of them that the execution reaches.
14. A trap there is `E0902`, with its kind, place and values. So is a constant that needs more than `const_steps` steps, 10 million by default, and the help names the field.
15. The result is the one of the same call while the program runs, for every value it may give.
16. A constant cannot depend on itself, through functions either (`E0201`). A constant used only in a side left out is not computed.
17. A contract may call a function that rule 13 allows (Chapter 12).
18. `assert(condition);` outside functions is checked at compile time and gives no code. False is `E0903`, with the values of the two sides of a comparison and, for the size of a struct, where its empty bytes are.

### Looking at a type

19. `T.size` and `T.align` are constants of every type, of the target. The generated C holds the compiler to each one it uses.
20. `T.name` is the name as the program writes it, and `T.kind` a `Kind` of `std.types`: `Bool`, `Int`, `Float`, `Rune`, `Text`, `Struct`, `Enum`, `Array`, `Slice`, `Optional`, `Result`, `Fn` or `Other`. `Kind.Other` is what the list does not name.
21. `T.fields` is the list of the fields of a struct, each with `name`, `label`, `skip` and `kind`. `T.variants` is the one of an enum, each with `name` and, with no data in the enum, `value`. Both have `len()`. For another type they are `E0201`, and in a template `E0702` at the use.
22. A `for` over one of them is written out at compile time, once for each, with `break` and `continue` as in any other. `value.get(field)` is the field, in place, and `value.set(field, x)` changes it; `field` serves nowhere else.
23. Outside the module of a type, `T.fields` has only its public fields. The place that counts is the one where `T.fields` is written.
24. The body of such a `for` is checked for each field. What does not serve is `E0702` at the use of the template, with the field, its type and the line of the template that asks for it.
25. `@named("text")` and `@skip` go before a field. Two fields with the same label, or either word in another place, are `E0217`.

## User Scenarios & Testing

### User Story 1 - One program, two targets (Priority: P1)

**Independent Test**: a package with `targets = ["host", "esp32s3"]` and a `main` that chooses with an `if`.

1. **Given** the package, **When** `grizzly run` and `grizzly run --target esp32s3` run, **Then** each one uses its own output, and the C of one has nothing of the other.
2. **Given** a mistake in the side of the chip, **Then** `grizzly build` passes and `grizzly check --all-targets` shows it.
3. **Given** `heartbeat` of Chapter 31, **Then** it runs on the computer as the book shows.

### User Story 2 - A table made by the compiler (Priority: P1)

1. **Given** the CRC table of Chapter 32, **Then** the program has the 256 numbers and not the function, on the three targets, and on the Uno they stay in program memory.
2. **Given** each program marked "Não compila" in Chapter 32, **Then** the code and the line are the book's.

### User Story 3 - A function that serves every struct (Priority: P1)

1. **Given** `dump` of Chapter 32, **Then** it writes the three fields of `Reading`, and the C is the same as the one of three calls written by hand.
2. **Given** a struct of another package with a private field, **Then** `dump` does not show it.

### User Story 4 - A library with options (Priority: P2)

1. **Given** a queue with `buffer_size` and `log`, **When** the program asks for 1024 in its `[dependencies]`, **Then** the queue has 1024 and nothing of `log` in its C.

### Edge Cases

- `if (false)` with a return in one side only; a known condition in a loop, in a closure, in a `defer`; sides left out with a variable declared or moved.
- A constant whose length comes from a function, used in the type of another; a function that calls itself; a cycle between two constants through a function.
- `List`, `Text` and `Map` with capacity filled at compile time and read as constants; an optional, an error and an enum with data as results; `defer` and `try` on the way.
- Overflow in `wrap` and `sat`, shifts, division of the smallest number, NaN and the two zeros, conversions between the sizes of `usize`.
- An empty struct, an enum with one variant, a struct inside itself by an optional reference, a field that is a function; `T.fields` of a type of another module.
- The same project built with other options, another target and `--release`, one after the other: none uses the files of another.

## Success Criteria

- **SC-001**: Every program of Chapters 31 and 32 gives what the book shows, except `heartbeat` on the chip.
- **SC-002**: Every function of the suite that rule 13 allows and has no parameters, and at least 10,000 functions made by the fuzzer, give the same result, or the same trap, in the compiler and in the program (rule 15).
- **SC-003**: A program that uses nothing of this plan has the same C as before, and compiles in at most 1% more time.
- **SC-004**: The CRC table takes at most 5 ms of the compilation, and a constant that reaches the limit of steps at most 1 second in a release build of the compiler.
- **SC-005**: `dump` over a struct has the same C, apart from names, as the calls written by hand.
- **SC-006**: Every rule has a case in `tests/etapa-8/` and a paragraph in `docs/spec/`.

## Assumptions

- The editor shows no types inside a side left out, only the names it can look up. It shows them for the target of the project.
- `T.fields` of a type written out grows the program with each type it serves, as every template does (Chapter 18).
