---
title: Compiler
summary: Translates Grizzly source into C11 in four phases and calls the C compiler.
code: [src]
---

# Compiler

Translates Grizzly source into C11 in four phases and calls the C compiler.

## Responsibilities

Reads Grizzly source, reports every error with code, file, line and column, and emits C11 that compiles without warnings and has no reachable undefined behaviour. It does not optimise machine code: that is the C compiler's job. The code is written in stage 1 (`specs/001-nucleo`); until then this page states the structure the code must follow.

## Structure

One Rust crate with two binaries, `grizzly` and its alias `grz`.

```mermaid
flowchart LR
    F[.grz files] --> R[Reading: lexer, parser]
    R --> S[Signatures: sigs]
    S --> B[Bodies: check]
    B --> E[Emission: emit]
    E --> C[C compiler]
    C --> X[Executable]
```

| Module | Role |
| --- | --- |
| `driver` | Command line, runs the phases in order, finds and calls the C compiler |
| `span`, `diag` | Source positions and diagnostics |
| `lexer`, `parser`, `ast` | Phase 1: text to untyped tree, one file at a time |
| `modules` | Finds and loads imported modules |
| `types`, `sigs` | Phase 2: interned types and the immutable signature table |
| `check`, `tast` | Phase 3: names and types per function, to a typed tree |
| `emit` | Phase 4: one C file per module and the internal header |

## Behavior

- Commands: `build`, `run`, `emit-c`, `check`. Exit code 0 on success, 1 on a compile error.
- Errors do not stop a phase: the parser recovers at the next `;` or `}`, and checking marks a failed expression with an error type, so independent errors are reported in one run.
- Emission only reads the typed tree; no type decision happens there.
- The C compiler is the one in `CC`, otherwise the first of `cc`, `clang` and `gcc` on the `PATH`.

## Interfaces

- Called by: people and tools through the command line.
- Calls: the C compiler, as a child process. Embeds the [C runtime](runtime.md) in every generated program.

## Decisions

- [ADR-0001](../adr/0001-pipeline-architecture-for-the-compiler.md): four phases in the pipeline style.
- [ADR-0002](../adr/0002-compiler-written-in-rust-with-no-dependencies.md): Rust, no dependencies, hand-written parser.
- [ADR-0003](../adr/0003-emit-c11-and-rely-on-an-existing-c-compiler.md): emit C11 and call an existing C compiler.
- [ADR-0005](../adr/0005-linux-macos-and-windows-from-the-first-release.md): Linux, macOS and Windows.
