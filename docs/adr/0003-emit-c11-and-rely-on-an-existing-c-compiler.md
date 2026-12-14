---
id: 3
title: Emit C11 and rely on an existing C compiler
status: accepted
date: '2026-12-10'
version: null
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: []
amended_by: [7, 18, 21]
---

# ADR-0003: Emit C11 and rely on an existing C compiler

## Context

Grizzly promises to run wherever a C compiler exists, from the smallest microcontroller to a server, to call and be called by existing C, and to produce code that certified C compilers accept.

## Decision

The compiler emits readable C11 and calls an existing C compiler to produce the executable. The emitted C follows the emission profile of FR-053 (no reachable undefined behaviour, fixed-width integers, checked operations through the runtime), uses `#line` directives so debuggers and warnings point to the Grizzly source, and keeps readable names (`module_function`). Every type error is found before emission: a complaint from the C compiler is a defect of the Grizzly compiler.

## Alternatives Considered

- **LLVM back end**: better optimisation control, but a heavy dependency, and it does not reach every chip that has a C compiler.
- **Cranelift or a native code generator**: fast compilation, but few targets and no path to small microcontrollers.
- **C99 or C89**: reaches older compilers, but loses `_Static_assert`, anonymous structs and other features the emitter relies on.

## Consequences

Portability and C interoperability come for free; code quality depends on the C compiler. The emitter must avoid every construct with undefined behaviour, and the suite runs the generated C with sanitizers. Chips without a complete C11 compiler are out of reach.
