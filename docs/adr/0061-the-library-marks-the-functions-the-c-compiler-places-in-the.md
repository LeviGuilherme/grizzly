---
id: 61
title: The library marks the functions the C compiler places in the caller
status: accepted
date: '2026-12-27'
version: v0.7.0
subsystems: [compiler, runtime, library]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0061: The library marks the functions the C compiler places in the caller

## Context

The collections of the standard library are written in Grizzly and emitted as C functions. A lookup in a map is a few instructions, but the C compiler does not place it in its caller on its own: the function has a loop and a path to a trap, and it is called from several places. Each lookup then pays a call, the registers saved and restored around it and the key passed through memory. In map_lookup, after the heap that keeps its memory (ADR-0059), this is where Grizzly is still behind Blood, whose lookup is generated in the caller. Measured on the program with the room reserved, built as the driver builds a release: 36 ms as it is and 24 ms with `get` and the search it shares placed in the caller, with Clang; 51 ms and 46 ms with GCC. The executable does not grow.

## Decision

- The standard library may mark a function with `@inline`. The compiler checks nothing more for it; the function is emitted with `GRZ_INLINE` before its C type.
- In the build of a release, with Clang and GCC, `GRZ_INLINE` tells the C compiler to place the function in every caller. In the development build it is empty, so every function stays whole for the debugger, and with any other C compiler it is empty too.
- The attribute is the library's alone, like `@sequence`, `@text`, `@walk` and `@release`: in a program it is not an attribute (`E0217`), on a function and on a method. It is not part of the language and the book does not describe it.
- A function is marked only where the performance suite measures a gain on a hosted runner and no program of the suite grows by more than a few percent. The first are the lookups of the map with an allocator: `get`, `find`, `edit`, `has` and the search they share.

## Alternatives Considered

- **Leave it to the C compiler**: it is what loses today; the `inline` word of C alone changes nothing with Clang (35 ms against 36 ms).
- **A size rule inside the compiler, with no attribute**: the compiler would have to guess what the measurement says, and a rule that marks too much makes every program larger without anyone having decided it.
- **An attribute any program may write**: a new piece of the language to teach and to keep, for something the C compiler decides well in a program's own code; it can be opened later if programs show the need, and nothing here prevents it.
- **Writing the lookup by hand in the compiler's emission**: the map would stop being a library written in Grizzly, checked like any module.

## Consequences

A lookup in a map costs what its instructions cost. Every function marked is one more place where the size of the executables has to be watched, which the report of the suite shows. The mark does nothing in the development build, so a program is debugged as before and its speed there does not change.
