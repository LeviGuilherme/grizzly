# Implementation Plan: Compiler core

**Branch**: `001-nucleo` | **Date**: 2026-12-08 | **Spec**: `specs/001-nucleo/spec.md`

## Summary

The `grizzly` compiler, written in Rust, translates the stage 1 subset of Grizzly to C11 and calls the C compiler. Four separate phases (reading, signatures, bodies, emission), prepared to run in parallel in later stages.

## Technical Context

**Language/Version**: stable Rust (2021 edition), no `unsafe`
**Primary Dependencies**: none. Hand-written lexer and parser
**Storage**: N/A
**Testing**: `cargo test`. Unit tests per module and the acceptance suite in `tests/suite.rs`
**Target Platform**: Linux, macOS and Windows, with a C compiler chosen by `CC` or found on the `PATH` (`cc`, `clang`, `gcc`)
**Project Type**: command-line tool, a single crate
**Performance Goals**: not a goal in this feature
**Constraints**: generated C with no warnings under `-Wall -Wextra`; no reachable undefined behaviour
**Scale/Scope**: test programs of tens of lines and a few modules

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | One module per concern (`lexer`, `parser`, `sigs`, `check`, `emit`); errors are values collected in `diag`, never panics; each phase is tested on its own |
| II. Simplicity First | Zero dependencies; nothing from later stages |
| III. Architecture Style: pipeline | Each phase takes one explicit input type and returns one output type; the driver runs them in order; `check` receives the immutable signature table |
| IV. Development Cycle | `tests/etapa-1/` already exists; task T003 builds the runner before any feature; new decisions go to the Clarifications of `spec.md` |
| Product requirements | Emission profile of FR-053, `-Wall -Wextra -Werror` and sanitizer runs, located traps, diagnostics in the book's format, CI on Linux, macOS and Windows |
| Architecture decisions | Follows ADR-0001 to ADR-0006 |

## Project Structure

```text
Cargo.toml
src/
├── main.rs        # entry point
├── driver.rs      # command line, runs the phases, finds and calls the C compiler
├── span.rs        # source positions
├── diag.rs        # diagnostics: code, position, message
├── lexer.rs       # text to tokens
├── ast.rs         # untyped syntax tree
├── parser.rs      # recursive descent; Pratt for expressions
├── modules.rs     # finds and loads modules
├── types.rs       # interned types; widening and conversion
├── sigs.rs        # phase 2: signature table
├── check.rs       # phase 3: names, types, return on every path
├── tast.rs        # typed tree
├── emit.rs        # phase 4: C generation
└── rt/grz_rt.h    # runtime in C, embedded in the binary
tests/
├── suite.rs       # acceptance suite runner
├── README.md      # format of the cases
└── etapa-1/
    ├── pass/
    ├── trap/
    └── fail/
docs/
├── book.toml      # mdBook configuration
├── src/           # the book, which defines the language
└── archive/       # the first design notes, kept as history
```

## Compiler phases

```text
.grz files
   │  (1) reading: lexer + parser, one file at a time
   ▼
AST per module
   │  (2) signatures: structs, constants, prototypes
   ▼
Signature table (immutable)
   │  (3) bodies: names and types, one function at a time
   ▼
Typed AST
   │  (4) emission: one .c per module + internal header + runtime
   ▼
C compiler  →  executable
```

Phases 1, 3 and 4 work on independent units (file, function, module). They run in sequence in this feature.

## Design decisions

- **Errors do not stop the run.** The parser recovers at the next `;` or `}`. Checking marks the expression with an error type and goes on, with no cascading errors.
- **Interned types.** Each distinct type has a numeric identifier.
- **Literals.** Bidirectional checking: the expected type flows down to the literal. With no expected type, an integer literal is `i32`.
- **Separate typed tree.** `emit` only reads `tast`. No type decision happens during emission.
- **Emission order.** The internal header declares every struct in topological order and every prototype, so Grizzly's free declaration order never becomes a problem in C.
- **Arrays.** They become structs in C (`struct { int32_t data[5]; }`), so that assignment and pass by value copy the contents.
- **`for` loops.** `for (i in rev a..b)` is emitted as a countdown that does not depend on a negative value, so it works with unsigned types.
- **C compiler.** The driver uses `CC` when it is set, otherwise the first of `cc`, `clang` and `gcc` on the `PATH`, and passes the same flags on every platform. On Windows the executable gets `.exe`.

## Emission profile

`emit` only produces the C constructs listed in FR-053. Each item of the profile maps to a helper function in `emit.rs` or in `grz_rt.h`, and no other path emits arithmetic, division, shift or conversion. The suite runs twice: once with `-Wall -Wextra -Werror` and once with `-fsanitize=address,undefined` (Linux and macOS).

## C runtime

`grz_rt.h`, included in every generated file:

- `grz_trap(kind, file, line)`: prints the message and calls `exit(101)`.
- `static inline` functions for checked index, division, conversion and shift.
- `static inline` addition, subtraction, multiplication and negation functions in three variants per type: the one that checks and calls trap `overflow`, the `wrap` one and the `sat` one.
- The output functions used by `std.io`: integer in decimal, `bool` and text.

## Names in the generated C

- Function `f` of module `a.b`: `a_b_f`. The `main` of the entry point becomes `grz_main`, called by a generated `main`.
- Struct `S` of module `a.b`: `a_b_S`.
- Local variables keep their name. If it matches a C reserved word, it gets the suffix `_`.

## Risks

- **Overflow.** Signed overflow is undefined in C, and unsigned overflow wraps silently. Every integer addition, subtraction, multiplication and negation is emitted through a runtime function that checks the result and calls trap `overflow`. Inside `wrap(...)` and `sat(...)` emission swaps that function for the variant that wraps or clamps. Signed arithmetic is still done in unsigned types, with a conversion back.
- **C compiler warnings.** Variables unused in Grizzly need `(void)x;` in C.
- **Windows toolchains.** `clang` and MinGW `gcc` differ in flags and in sanitizer support; the suite runs on Windows without sanitizers.
