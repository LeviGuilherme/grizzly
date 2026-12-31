# Feature Specification: C both ways, and chips described by others

**Feature Branch**: `feat/040-c-both-ways`

**Created**: 2026-12-31

**Status**: Approved

**Input**: The fourth of the six plans of stage 8 (`specs/037-boards/spec.md`), release v0.8.0:

- **FEAT-042**: `import c`, `.bind.toml` and `@export`.
- **IMP-049**: ggml, a GPU runtime and Python as acceptance cases.
- **ADJ-020**: the README says that a C project migrates one module at a time.
- Target packages written by others, moved here from plan 3 by the owner on 2026-12-30.

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first. Chapters 30 and 34 and Appendix F already describe most of the feature.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| `Ptr<T>` of `std.pointer` | Ch. 30 | Nothing |
| `import c "crc.h" as crc: crc32_update;` | Ch. 30 | Nothing |
| `c_sources` in `[build]` | Ch. 30, App. F | An unknown field |
| `crc.bind.toml` with `slice`, `not_null`, `text`, `owned` | Ch. 30 | Nothing |
| `@export` and `grizzly build --lib` | Ch. 30, 34 | Refused as "later" |
| `[target]`, a package that describes a chip | Ch. 30 | Only the two that come with `grizzly` |

Not in this plan: `forbid` and `std.vector` (plan 5).

## Clarifications

### Questions for the owner

Confirmed by the owner with the approval, on 2026-12-31.

- Q: What does `--lib` build? → A: the header, a static library and a shared one. C projects link the first; Python and most other languages load the second. On a chip, only the static one.
- Q: May a library use tasks? → A: not in v0.8.0 (`E0305`). The scheduler belongs to the thread of `main`, and a library has no `main`. It becomes a backlog item.
- Q: What does a trap do inside a library? → A: it ends the whole process, after its message, as in a program. Going on after a failed check would break the guarantee of the language. `on_trap` in `src/lib.grz` runs first, and a failure that the caller should handle is a returned value.
- Q: Which GPU runtime stands for the CUDA headers of IMP-049? → A: OpenCL and HIP, whose headers have open licences. The ones of CUDA cannot be redistributed. Hosted runners have no GPU, so what is checked is that the headers are read and that the program links.
- Q: Which chip shows that others can describe one? → A: an ARM Cortex-M3, the one of QEMU's `lm3s6965evb`, as a package in `tests/`, written with the book only. It does not come with `grizzly`.

## The rules

### Pointers

1. `Ptr<T>` of `std.pointer` has `to`, `at`, `address`, `offset`, `read` and `write` as in the table of Chapter 30, and `cast<U>()`, which gives the same address as a `Ptr<U>` and needs no `unsafe`. `read` and `write` without `unsafe` are `E0801`.
2. `Ptr.at(0)` is the trap `contract`. `offset` goes ahead, by a `usize`, and one that passes the last address is the trap `overflow`. `Ptr<T>?` has the size of an address, and its `none` is the null of C.
3. `Ptr.to(&place)` gives a `Ptr<T>`, and `Ptr.to(place)` a `Ptr<const T>`, which has no `write`. A `Ptr<T>` serves where a `Ptr<const T>` is asked. Neither is a loan: from there on, what the pointer reaches is the responsibility of who writes `unsafe`. A place whose pointer was taken is read again after a call to C and after `write`.

### Reading a header

4. `import c "file.h" as name;` and `import c "file.h" as name: a, b;` read a header. It is looked for beside the module, then in the folders of `c_include`, then where the C compiler looks. One that is not found is `E0301`.
5. The Clang that comes with `grizzly` reads the header, for the target of the compilation, also when `CC` names another compiler. One that has an error in C is `E0805`, with the message of Clang.
6. The names are the ones of C: functions, structs, `typedef`, constants of `enum`, and the macros whose value is a number or a text. One that the header does not have is `E0101`.
7. The types are the ones of the table of Chapter 30. Besides them: `const T *` is `Ptr<const T>?`, `void *` is `Ptr<void>?`, `char` is `u8`, a struct without its body is a type that exists only behind `Ptr`, and an array in a struct is an array.
8. What Grizzly has no form for is `E0805` where it is used, and never where the header is imported: bit fields, `long double`, `_Complex`, vectors, `va_list`, a macro with parameters. A `union` is a type with its size and alignment, read through `cast`.
9. A function with `...` takes after its parameters numbers, `bool`, `Ptr<T>` and `Ptr<T>?`.
10. A variable of C is a `Ptr` to it.
11. A call without `unsafe` is `E0801`, and the package needs `unsafe = true`, as in Chapter 30.
12. The struct of C in Grizzly has its fields, size and alignment, held by the C compiler in each build. The names `c.int`, `c.uint`, `c.long` and `c.ulong` of `std.c` are other names of the types with those sizes in the target. A name of C that is a word of Grizzly gains a `_` at its end.

### Building with C

13. `[build]` gains `c_sources`, `c_include`, `c_flags` and `libraries`. Files and folders are inside the package. `c_flags` accepts only options that define, warn, optimize or choose the processor: any other, and above all one that loads a program into the compiler, is `E0306`.
14. The C files of a dependency are compiled with the options of that dependency. One that changes, or a header that it includes, compiles again only what uses it.
15. A name of C that no file defines is an error that gives the name, the import and the two fields that may lack it.

### What the header does not say

16. `file.bind.toml` is looked for beside the header, then beside the module that imports it. A function, a parameter or a description that does not exist is `E0306`, at its line.
17. `slice(len)` on a parameter takes `const T[]` where C has `const`, and `T[]` where it does not. A length that does not fit in the type of `len` is the trap `convert`.
18. `not_null` on a result gives `Ptr<T>`; on a parameter it takes `ref T`, or `const ref T` where C has `const`, since a pointer that anyone can make would not be safe. For a type without its body, that is a reference to its resource (rule 20), and without one the parameter counts as not described; a null that comes anyway is the trap `contract`.
19. `text` on a result gives a `str` that lives while the program does, and one that is not valid UTF-8 is the trap `contract`. On a parameter it takes a `str` and gives C a copy with its zero, that lives during the call; a zero inside it is the trap `contract`. On a chip the `str` has to be known at compile time (`E0805`).
20. `owned(f)` gives a resource with `Drop` that calls `f`, where `f` is a function of the header with one parameter, that pointer. With `not_null` it is the resource; without it, an optional one. Its type is the one of C with `_owned` at the end, and two different `f` for one type are `E0306`.
21. A function whose every pointer is described is called without `unsafe`. One with a pointer that is not described stays `unsafe`. `check --unsafe` lists each line of the file.

### Being called by C

22. `@export("name")` on a `pub` function of any module of the package gives it that name in C. A name that is not of C, or that two functions have, is `E0805`. An exported function that is not `pub`, or that is `unsafe`, is `E0217`.
23. The parameters and the result are numbers, `bool`, `Ptr<T>`, `Ptr<T>?` and structs made of them. Any other is `E0805`, and so is a generic function.
24. A null that C gives to a `Ptr<T>` is the trap `contract`.
25. The name of an exported function is accepted where C asks for a pointer to a function with the same signature. Another signature is `E0201`, and a function that is not exported, or a closure, is `E0805`. An exported function never waits (`E0803`), and a trap in one ends the program, also in a supervised group.
26. `grizzly build --lib` of a package with `src/lib.grz` writes in `build/` the header, with the documentation of each function, the static library and the shared one. Without an `@export` in the package it is an error. No other name of the library is visible from outside.
27. A library is used by one thread at a time. A second one that enters while the first is inside is the trap `contract`. One function exported may call C that calls another.
28. A trap in a library ends the process. `on_trap` in `src/lib.grz` runs first.
29. A program that has `@export` functions keeps them with their names, for the C files of the package.

### Chips described by others

30. `target` in `[build]`, and `--target`, may name a dependency whose project file has `[target]`, with the fields of Chapter 30. A field that is missing or has a bad value is `E0306`.
31. The processor is one that a compiler of Grizzly has. The names are the ones of `target.Arch`; one that no compiler has is `E0306`, with the list.
32. The library asks the package for a struct `Chip` with the interfaces of `std.hardware`: `Chip`, with `write` and `end`, for every program; `Scheduler`, with `now`, `alarm`, `rest`, `stack` and `turn`, for one with time or tasks; `Interrupts`, with `listen` and `mute`, for one with handlers. A program that uses what the package does not have is `E0305`, with the name of the interface.
33. The vectors of the package call `grz_interrupt` with the number of the interrupt and the stack that was running, and go on with the stack that it gives back.
34. `grizzly run` calls the program of `run` with the path of the executable. A trap ends it with the code 101, as in the emulators.
35. `std.target`, the cost of `usize`, the calculated stacks and every check are the ones of the target described.

### Tests

36. `grizzly test --checked` builds the tests, and the C of the package, with the detectors of the C compiler for a wrong use of memory. A wrong `read` or `write` of a `Ptr`, and one inside the C, end the test with the place where it happened. On a system or a chip with no detectors, it is an error that says so. It was in the list of this plan (`specs/037-boards/spec.md`) and in the book, and the first text of this specification left it out.

## User Scenarios & Testing

### User Story 1 - A library of C that exists (Priority: P1)

1. **Given** `crc.h` and `crc.c` of Chapter 30, **When** the program calls `crc32_update` with `unsafe`, **Then** it gives the number of the C.
2. **Given** `crc.bind.toml`, **Then** the same call takes a slice and needs no `unsafe`.
3. **Given** the header of SQLite and the library of the system, **When** a program opens a database in memory, creates a table and reads it, **Then** each resource is freed once.

### User Story 2 - One module of a C project (Priority: P1)

1. **Given** a C project with a Makefile, **When** one of its files is replaced by a Grizzly module with `@export`, **Then** the project compiles with the library and the header, and its tests pass without a change in the other files.
2. **Given** the shared library, **When** Python calls it with `ctypes`, **Then** it gives the number, and a position past the end ends with the message of the trap.

### User Story 3 - A mistake at the border (Priority: P1)

1. **Given** each program marked "Não compila" in the section, **Then** the code and the line are the book's.
2. **Given** a `.bind.toml` that names a parameter that the header lost, **Then** `E0306` at the line of the file.

### User Story 4 - A chip that Grizzly does not know (Priority: P2)

1. **Given** the package of the Cortex-M3, **When** `heartbeat` and the cases of tasks run with it, **Then** they give the output of the computer.

### Edge Cases

- A header that includes others with the same names; a macro that repeats the name of a function; a name of C that is a word of Grizzly, as `ref` or `match`; `static inline`; a function that the header renames, as `scanf` of glibc.
- Two headers that declare the same struct; the same header in two modules, and in two packages with other options.
- `long` with 32 bits on Windows and on a chip of 32 bits, and 64 on the others; `char` with and without a sign; `size_t` of 16 bits.
- A struct given by value with a `float` and an integer; one of 24 bytes; an empty slice given to C.
- A callback that traps; a callback inside a callback; `@export` with the name of a function of the C library.
- A path with a space or an accent; a file of C++, which is refused.
- A chip without 64-bit division, whose package brings the function.

## Success Criteria

- **SC-001**: The headers of ggml, SQLite, zlib, OpenCL and HIP are read on the three systems, and every function in a form that rules 7 and 8 accept can be called.
- **SC-002**: A program of Grizzly calculates with ggml and gives the number that the same program in C gives.
- **SC-003**: The first read of the header of ggml adds at most 0.3 s to `check`; with nothing changed, at most 10 ms.
- **SC-004**: A call to C, and a call from C, cost the same as in C, but for the check of rule 27. The number is in the performance table.
- **SC-005**: The C of a program that uses nothing of the plan does not change.
- **SC-006**: The package of the Cortex-M3 runs the cases of stage 7 that use nothing of a computer, and no file of the compiler has its name.
- **SC-007**: Every rule has a case in `tests/etapa-8/` and a paragraph in `docs/spec/`.
- **SC-008**: A small open project in C has one module replaced and its own tests passing, as the example of the README.

## Assumptions

- The Clang of the installation reads a header for every target, also for the ones that another compiler builds (R1).
- C++ headers are read only through their part in C.
- A real GPU and a real board do not run. The report says so.
