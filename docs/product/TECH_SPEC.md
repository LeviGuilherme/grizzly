# Grizzly: Technical Specification

Grizzly is a compiled language and its toolchain: a command-line compiler (`grizzly`, alias `grz`) that translates Grizzly source into C11 and calls an existing C compiler, a small C runtime embedded in every program, a standard library written in Grizzly from stage 3 on, and the book that defines the language. The compiler follows the `pipeline` architecture style. How each part works is described in [TECDOC.md](../../TECDOC.md); this document holds the product-wide technical decisions and requirements.

## Platforms and Stack

- **Compiler host**: Linux, macOS and Windows from `v0.1.0` ([ADR-0005](../adr/0005-linux-macos-and-windows-from-the-first-release.md)).
- **Compiler language**: stable Rust, 2021 edition, a single crate, no `unsafe`, no third-party dependencies, hand-written lexer and parser ([ADR-0002](../adr/0002-compiler-written-in-rust-with-no-dependencies.md)). After v1.0.0 it is translated faithfully to Grizzly and the Rust compiler is removed one release later ([ADR-0019](../adr/0019-finish-in-rust-translate-faithfully-to-grizzly-then-build-th.md)); from then on the compiler is built from its own generated C.
- **Output**: C11 ([ADR-0003](../adr/0003-emit-c11-and-rely-on-an-existing-c-compiler.md)), compiled by the Clang installed with Grizzly, one pinned LLVM version on every system and the only supported C compiler ([ADR-0021](../adr/0021-the-clang-of-the-installation-is-the-only-supported-c-compil.md), amending [ADR-0007](../adr/0007-clang-as-the-reference-c-compiler-gcc-still-supported.md)). `CC` reaches any other compiler without support; a Grizzly built from source uses `clang` from the `PATH`, and `gcc` or `cc` come last, also without support ([ADR-0063](../adr/0063-the-command-finds-or-downloads-its-c-compiler-and-a-package.md)). The C output stays for good. From stage 13 a second output, LLVM IR as text, is compiled by one pinned version of Clang that the installers download into the Grizzly installation; it is not built yet ([ADR-0018](../adr/0018-two-code-generation-paths-c-stays-and-llvm-ir-as-text-is-add.md)).
- **Program targets**: the host systems from stage 1; ESP32-S3 and Arduino Uno from stage 8. `--cpu` (from stage 8) compiles for a processor newer than the baseline of a system.
- **The book**: mdBook with `mdbook-i18n-helpers`, Python tools for translation and the grammar check (Lark).

## Architecture Overview

Four phases: reading (lexer and parser, one file at a time), signatures (the only global phase, producing an immutable table), bodies (types and rules checked one function at a time with only the signature table) and emission (one C file per module, an internal header and the runtime). The driver runs the phases and calls the C compiler. Every check is local to a function, which is what lets later stages run phases 1, 3 and 4 in parallel and recompile incrementally. See [ADR-0001](../adr/0001-pipeline-architecture-for-the-compiler.md) and the [compiler page](../architecture/compiler.md).

## Non-Functional Requirements

### Correctness and safety

- No undefined behaviour is reachable from a Grizzly program that compiles: the emitted C follows the emission profile (FR-053 of `specs/001-nucleo/spec.md`), and the acceptance suite of every stage runs with `-fsanitize=address,undefined` with no report (Linux and macOS).
- The emitted C compiles with `-std=c11 -Wall -Wextra -Werror`. Any complaint from the C compiler about an accepted program is a compiler defect.
- Every run-time check stops the program with `trap: <kind> at file:line` on standard error and exit code 101.
- Diagnostics follow the book's format (`error[E0000]: message`, ` --> file:line:column`, source excerpt, `note:` and `help:`), in English, and independent errors are reported in one run.
- The acceptance suite of the current and every earlier stage passes on Linux, macOS and Windows in CI before a release.

### Performance

- Stage 1 has no compile-speed target. From stage 5, `grizzly build` on an unchanged project must not recompile modules whose public interface did not change.
- The cost of the checks, set by the risk prototype report (`specs/008-risk-prototype/report.md`): with optimization on, a program of the book runs in at most **1.5** times the time of the same program in C, and a loop whose positions are proven in range in at most **1.05** times (`loop_proven` in `bench/programs`). The evaluation of every stage (`bench/evaluate.py`, [ADR-0022](../adr/0022-every-stage-ends-with-an-evaluation-against-c-rust-c-and-go.md)) reads these two numbers from this line and marks each program within or over them.
- The goal is the speed of the same program in C and in Rust, and tasks that handle work as well as Go's, measured by the performance suite ([ADR-0014](../adr/0014-performance-is-measured-against-c-rust-and-go-outside-the-cr.md)) and reached in the steps of [ADR-0017](../adr/0017-performance-equal-to-c-and-rust-and-tasks-equal-to-go-are-pr.md). A program is equal to C when the ratio of the medians is at most 1.03; the suite is equal when the geometric mean of the ratios is at most 1.00.

  | Release | Every program against C | Geometric mean | Tasks against Go |
  | --- | --- | --- | --- |
  | v1.0.0 (stage 9) | at most 1.25 | at most 1.10 | measured |
  | Stage 12, range analysis | at most 1.10 | at most 1.03 | measured |
  | Stage 13, LLVM IR path | at most 1.03 | at most 1.00 | measured |
  | Stage 14, task runtime | at most 1.03 | at most 1.00 | at least Go's throughput; at most its 99th percentile and memory per idle task |

- A step gates its release, never a pull request. No check is turned off to reach a step; a step that is missed is reported with its reason and decided by the owner.
- No garbage collector and no mandatory runtime: a program uses the heap only through an allocator it passes explicitly.

### Security and Privacy

The compiler reads source files and writes generated C and executables; it makes no network access until package dependencies arrive in stage 5. It collects no telemetry. Package downloads (stage 5) are verified against `grizzly.lock`.

### Availability and Recovery

Not applicable: Grizzly is a local tool, not a service.

### Accessibility and Localization

Compiler messages are in English. The book is written in Portuguese and published in Portuguese, English, French and Spanish by machine translation with hand corrections. Specifications, product and technical documents are in English.

## Integrations

- **C compiler** (required): a child process called by the driver. If none is found, `build` and `run` list where they looked and offer `grizzly toolchain`, which downloads the Clang of the installation; `check` and `emit-c` still work.
- **C code** (from stage 8): `import c` with a `.bind.toml` file, and `@export` for C callers.
- **Debuggers**: `#line` directives let `gdb` and other debuggers stop on Grizzly lines.
- **Package registry** (from stage 5, published in stage 9): not designed yet.

## Data

The compiler keeps no data between runs in stage 1. From stage 5 it reads `grizzly.toml` and `grizzly.lock` and keeps a cache of each module's public interface for incremental builds. Formats change additively before `v1.0.0` whenever possible.

## Constraints

- The compiler is licensed under FSL-1.1-ALv2 and the runtime under MIT-0; contributions require the CLA.
- The book defines the language; the specifications and the compiler follow it ([ADR-0004](../adr/0004-the-book-defines-the-language-and-is-the-acceptance-test.md)).
- One release per roadmap stage ([ADR-0006](../adr/0006-one-release-per-roadmap-stage.md)).
- One maintainer: each stage must leave a usable language on its own.
- No macros, no lifetime annotations, no way to turn the always-on checks off.

## Open Questions

None.
