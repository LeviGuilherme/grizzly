---
id: 76
title: A header of C is read by Clang, and a file beside it says the rest
status: accepted
date: '2026-12-31'
version: v0.8.0
subsystems: [compiler, tools]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0076: A header of C is read by Clang, and a file beside it says the rest

## Context

Chapter 30 promises `import c "file.h"`: the declarations of a library in C with nothing written again by hand, and a `.bind.toml` that makes safe functions of the ones whose rules a header cannot say. The headers of three systems, of the chips and of large libraries use every extension of their compilers, and a macro of a header may rename any name of the C that Grizzly generates.

## Decision

- **Clang reads the header**, for the target of the compilation, and gives its tree as JSON. A second reading asks it for the sizes, the places of the fields and the values of the macros. The answer is kept by the content of every file that was read, so `check` calls it once. A program without `import c` never calls it.
- **A header becomes a module written in Grizzly**, checked as any other. Every function is `unsafe`, a pointer is a `Ptr<T>?`, and what has no form in Grizzly (a bit field, a `long double`, a macro with parameters) is an error only where it is used (`E0805`).
- **The program never includes the header.** It declares what it calls, and a C file apart includes the header and declares the same: the C compiler refuses a different signature, a size or a place. The macros of the header stay in that file.
- **`file.bind.toml` describes, and does not replace**: a length, a pointer that is not null, a text, a resource and what ends it, a result that is an error. A function whose pointers are all described loses its `unsafe`, and what can be checked at the call is.
- **The C of a package is compiled with the options of that package.** `c_flags` has a list of what is accepted, since an option such as `-fplugin=` makes the C compiler run a file of a dependency (`E0306`).

## Alternatives Considered

- **A parser of C of our own**: every extension of every system header again, and the sizes of each target, where a compiler that has them already comes with `grizzly`.
- **Including the header in the generated C**: a macro named `min` or `small` changes the program, and two headers of two packages meet in one file.
- **Descriptions in comments of the header, or in Grizzly**: the header is of someone else, and a list of the functions in Grizzly is the translation by hand that the chapter refuses.
- **A pointer that is not null when the header says nothing**: a null of C would be a value that no check sees.

## Consequences

`import c` needs Clang, also where GCC compiles the program. Every function of `ggml.h`, `cl.h` and `hip_runtime_api.h` agrees with its header on the three systems (`tests/c/others.py`), and a call costs what it costs in C (`bench/programs/c_calls`). A header with a hundred thousand lines costs a few tenths of a second once.
