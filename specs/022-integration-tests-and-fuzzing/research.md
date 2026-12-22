# Research: Integration tests and fuzzing

## R1. Integration tests

- **Decision**: `grizzly test` on a package adds every `.grz` file of `tests/` to the graph as a module whose name is the file's, outside the package: it imports the package by the package's name, as a dependency would, and sees only `pub`. Its `@test` functions are named `<file>.<function>` and run with the unit tests. A file of `tests/` named as a module of the package is `E0102`. `build`, `run` and `check` never read `tests/`.
- **Rationale**: the loader already resolves a dependency by name and enforces `pub` across packages (plan 2), so an integration test is a dependent of one file.
- **Alternatives**: compiling each file as a separate program, which builds the package once per file.

## R2. A test that receives bytes

- **Decision**: `@test void name(const u8[] data)` (also `void!E`). The runner calls it with a slice over a buffer the harness owns. Without `--fuzz` the runner runs the empty input and each file of `tests/inputs/<test>/` in sorted order, each in its own process like every test, and reports `name [input 003]` for a failure. `@trap` on a bytes test is `E0217`.
- **Rationale**: Chapter 20's promise is that no input traps; one parameter shape keeps the harness to one C entry point.

## R3. The search (`--fuzz`)

- **Decision**: an engine of our own, written in C in the runtime (MIT-0) and compiled only into the fuzzing build:
  - Coverage from Clang's `-fsanitize-coverage=trace-pc-guard,trace-cmp`: an 8-bit counter per edge, bucketed as AFL does (1, 2, 3, 4-7, 8-15, 16-31, 32-127, 128+), and the operands of comparisons fed back as a dictionary.
  - One process, built with `-fsanitize=address,undefined` where the system has them. A trap or a sanitizer report ends the process: the engine writes the input to a scratch file before every run, so the parent `grizzly` process, which supervises, knows the input that failed. The parent restarts the child for the next stretch of the search with the corpus so far.
  - Mutations: bit and byte flips, arithmetic on 1, 2, 4 and 8 bytes, interesting values (0, -1, limits), insertion and deletion of chunks, copy of a chunk, splicing two corpus inputs, and dictionary words.
  - An input that reaches a new bucket of any edge joins the corpus (kept in memory, and saved under `tests/inputs/<test>/` only when it fails).
  - Limits: inputs up to 4096 bytes (`--max-len`), 1 s per run (a hang is a failure, saved as one).
  - Reduction: the parent runs the failing input again, removing chunks of halving size and then single bytes, keeping each removal that still fails the same way (same trap kind and line, or same sanitizer report type).
  - Output: a line every second with inputs run and corpus size, as in Chapter 20, and the trap and the saved path at the end; exit 1 on a finding, 0 at `--seconds`, 2 on a usage error.
- **Rationale**: libFuzzer (`-fsanitize=fuzzer`) is not in Apple's Clang and ships its own `main`; AFL++ is a third-party tool to install. Clang's coverage callbacks exist on Linux, macOS and Windows, and the engine is a few hundred lines that the runtime's license already covers.
- **GCC**: has `-fsanitize-coverage=trace-pc` without guards; `--fuzz` with GCC prints that it needs Clang and exits 2. Running the saved inputs works with either compiler.
- **Alternatives**: random inputs without coverage (would not find the book's three-byte prefix in seconds); libFuzzer where available and nothing elsewhere (three systems from the first release, ADR-0005).

## R4. Fuzzing the compiler (IMP-044)

- **Decision**: `tests/fuzz/fuzz.py`, run by step 3 of `tests/integration/round.py` for a budget in seconds written in the report (default 600):
  - **Generator**: random programs inside what the stage's book covers, from a seed: structs, enums, optionals, slices, lists and maps, loops, and above all references: `ref` and `const ref` parameters and results, `ref?` locals, slices of arrays and lists, `&` arguments, moves, with the shapes the borrow checker reasons about (a reference used after a change of its origin, across blocks, loops, `break`, `defer` and `try`).
  - **Mutator**: the book's programs (`tests/book/`) with token-level mutations: delete, duplicate or swap a statement, swap two names, change `&`/`const`/`ref`, change a number to a limit.
  - **Oracles**: the compiler exits 0 or 1 within 10 s, never with a panic; a program it accepts builds with Clang and `-Werror`; it runs under `-fsanitize=address,undefined` with no report (a trap is fine); a generated program and its release build print the same.
  - **Findings**: written to the report with the seed and the program reduced by deleting lines while the finding holds; each becomes a bug with a failing case in the acceptance suite.
- **Rationale**: the item asks for exactly these oracles; Python is what the round already uses, and the compiler stays without dependencies.
- **Alternatives**: a generator in Rust inside `tests/`, which would weigh on every `cargo test`.

## R5. Codes and attributes

No new code. `E0217` covers a test with another parameter list, and `@trap` on a bytes test; Appendix C gains the chapter in its column. Appendix D says what `@test` accepts.
