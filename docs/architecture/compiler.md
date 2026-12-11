---
title: Compiler
summary: Translates Grizzly source into C11 in four phases and calls the C compiler.
code: [src]
---

# Compiler

Translates Grizzly source into C11 in four phases and calls the C compiler.

## Responsibilities

Reads Grizzly source, reports every error with code, file, line and column, and emits C11 that compiles without warnings and has no reachable undefined behaviour. It does not optimise machine code: that is the C compiler's job. Stage 1 (`specs/001-nucleo`) built it.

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
| `types`, `sigs` | Phase 2: types as small values and the immutable signature table, with the constant evaluator |
| `check`, `tast` | Phase 3: names and types per function, to a typed tree |
| `emit` | Phase 4: one C file per module and the internal header |
| `rt/grz_rt.h` | The [C runtime](runtime.md), embedded in the binary |

## Behavior

- Commands: `build`, `run`, `emit-c`, `check`. Exit code 0 on success, 1 on a compile error.
- Errors do not stop a phase: the parser recovers at the next `;` or `}`, and checking marks a failed expression with an error type, so independent errors are reported in one run.
- Emission only reads the typed tree; no type decision happens there.
- The C compiler is the one in `CC`, otherwise the Clang installed with Grizzly (`<folder of grizzly>/../toolchain/bin/clang`, put there by the Windows installer), otherwise the first of `clang`, `cc` and `gcc` on the `PATH`; Clang is the reference and GCC stays supported. It is called with `-std=c11 -g -O0`, so a debugger stops on every Grizzly line; `GRIZZLY_CFLAGS` adds flags at the end. A failure of the C compiler is reported as a defect of the Grizzly compiler.
- Every function starts with the `#line` of its signature, and the `#line` in force is repeated before every C line, so the debugger and the traps always point to the Grizzly line.
- Operands and arguments are evaluated from left to right: every subexpression that has a side effect or can trap goes to its own temporary variable, in order.
- Grizzly names keep their name in C; a name that clashes with C (a keyword, a macro of the included headers, `_` at the start) is renamed as `specs/001-nucleo/spec.md` D34 says.

## Interfaces

- Called by: people and tools through the command line.
- Calls: the C compiler, as a child process. Embeds the [C runtime](runtime.md) in every generated program.

## Decisions

- [ADR-0001](../adr/0001-pipeline-architecture-for-the-compiler.md): four phases in the pipeline style.
- [ADR-0002](../adr/0002-compiler-written-in-rust-with-no-dependencies.md): Rust, no dependencies, hand-written parser.
- [ADR-0003](../adr/0003-emit-c11-and-rely-on-an-existing-c-compiler.md): emit C11 and call an existing C compiler.
- [ADR-0007](../adr/0007-clang-as-the-reference-c-compiler-gcc-still-supported.md): Clang as the reference C compiler, GCC still supported.
- [ADR-0009](../adr/0009-installers-bring-clang-download-on-windows-system-compiler-elsewhere.md): the installers bring Clang; the driver looks in the installed toolchain.
- [ADR-0005](../adr/0005-linux-macos-and-windows-from-the-first-release.md): Linux, macOS and Windows.
