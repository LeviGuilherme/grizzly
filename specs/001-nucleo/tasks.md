# Tasks: Compiler core

**Input**: `specs/001-nucleo/spec.md`, `specs/001-nucleo/plan.md`
**Tests**: the acceptance cases already exist in `tests/etapa-1/`, and follow the book since the 2026-12-09 session. Do not change them.

Format: `[ID] [P?] [Story] Description`. `[P]` marks tasks that can run in parallel.

## Phase 1: Setup

- [X] T001 Create the `grizzly` crate with `Cargo.toml` and the empty modules of `plan.md` in `src/`
- [X] T002 [P] Set up `cargo fmt` and `cargo clippy -- -D warnings`, and a CI workflow that builds, lints and runs the suite on Linux, macOS and Windows (FEAT-007)
- [X] T003 Implement the suite runner in `tests/suite.rs`, as described in `tests/README.md`

**Checkpoint**: `cargo test` runs the 39 cases and all fail with "not implemented", with no runner error.

## Phase 2: Foundational

- [X] T004 [P] Positions and diagnostics in `src/span.rs` and `src/diag.rs` (FR-054)
- [X] T005 Lexer in `src/lexer.rs`, with unit tests per literal and comment form (FR-006 to FR-010)
- [X] T006 Command line in `src/driver.rs`: `build`, `run`, `emit-c`, `check`, the `grz` alias as the crate's second binary, and the choice of the C compiler (FR-001 to FR-005, FR-060, FR-063, FR-071)
- [X] T007 Runtime `src/rt/grz_rt.h`: trap, and the output of integers, `bool` and text used by `std.io` (FR-040, FR-057)

**Checkpoint**: `grizzly check` reads a file and reports lexical errors.

## Phase 3: User Story 1 - Compile and run a program (P1)

**Independent Test**: `pass/p01` to `p04`, `p09`, `p11`, `p12`, `trap/t04` to `t06`

- [X] T008 [US1] Smallest end-to-end program: `void main()` with `io.println` and a format text (FR-039, FR-040). Passes: `pass/p01_hello.grz`
- [X] T009 [US1] Pratt expressions in `src/parser.rs`, with the precedence of FR-021 and the parentheses rule of FR-064 (FR-020 to FR-022). Passes: `fail/f18`
- [X] T010 [US1] Variables, `auto`, `const` and literals typed by context in `src/check.rs` (FR-015, FR-017, FR-019). Passes: `pass/p02_arith.grz`
- [X] T011 [US1] Control flow, including the three forms of `for` (FR-030, FR-033). Passes: `pass/p03_control.grz`
- [X] T012 [US1] Signature phase in `src/sigs.rs` and function calls (FR-034, FR-035, FR-038, FR-058, FR-059). Passes: `pass/p04_functions.grz`
- [X] T012a [US1] Left-to-right evaluation order, with temporaries in emission (FR-061). Passes: `pass/p09_eval_order.grz`
- [X] T012b [US1] Trap `overflow` on integer addition, subtraction, multiplication and negation, in the runtime and in emission (FR-067). Passes: `trap/t04_overflow.grz`, `trap/t05_unsigned_underflow.grz`
- [X] T012c [US1] `wrap(expr)` and `sat(expr)`: checking marks the operators written inside, and emission picks the runtime variant (FR-068, FR-069). Passes: `pass/p11_wrap_sat.grz`, `trap/t06_wrap_stops_at_calls.grz`

**Checkpoint**: US1 works on its own.

## Phase 4: User Story 2 - Clear errors (P1)

**Independent Test**: `fail/f01`, `f02`, `f05` to `f08`, `f10`, `f11`, `f14`, `f15`

- [X] T013 [US2] Name errors: `E0101`, `E0102` (FR-018). Passes: `fail/f01`, `fail/f15`
- [X] T014 [P] [US2] Type and variable errors: `E0201`, `E0208`, `E0209` (FR-016, FR-017, FR-023). Passes: `fail/f02`, `fail/f10`, `fail/f11`
- [X] T015 [P] [US2] Syntax and control errors: `E0002`, `E0003`, `E0004`, `E0204` (FR-031, FR-032). Passes: `fail/f05`, `fail/f06`, `fail/f14`
- [X] T015a [US2] Comparisons that do not chain (FR-066). Passes: `fail/f20_chained_comparison.grz`, `pass/p12_comparisons.grz`
- [X] T015b [US2] A literal or constant calculation that does not fit the type: `E0214`, with the calculation accepted inside `wrap` and `sat` (FR-070). Passes: `fail/f21_constant_overflow.grz`
- [X] T016 [US2] Function errors: `E0205`, `E0206` (FR-036, FR-037). Passes: `fail/f07`, `fail/f08`
- [X] T017 [US2] Error recovery in the parser and in checking, to report several errors per run (FR-055)

**Checkpoint**: US1 and US2 work.

## Phase 5: User Story 3 - Compound data (P2)

**Independent Test**: `pass/p05` to `p07`, `trap/t01`, `trap/t02`, `fail/f03`, `f04`, `f09`, `f12`

- [X] T018 [US3] Conversions: widening, `T(expr)`, `T.wrap(expr)`, `T.sat(expr)`, `T.min`, `T.max`, traps `convert` and `div` (FR-024 to FR-029, FR-062, FR-065). Passes: `pass/p07`, `trap/t02`, `trap/t03`, `fail/f03`, `fail/f04`
- [X] T019 [US3] Structs: declaration, literals, fields, copy (FR-013, FR-019, FR-041, FR-042). Passes: `pass/p05`, `fail/f09`, `fail/f17`
- [X] T020 [US3] Fixed arrays: declaration, `.len()`, checked index, copy (FR-012, FR-043, FR-044). Passes: `pass/p06`, `trap/t01`, `fail/f12`

## Phase 6: User Story 4 - Several modules (P2)

**Independent Test**: `pass/p08_modules/`, `pass/p10_hyphen_name/`, `fail/f13_private/`, `fail/f16`, `fail/f19_private_field/`

- [X] T021 [US4] Module loading and `import` in `src/modules.rs`, with circular imports and hyphenated file names (FR-045, FR-047, FR-048). Passes: `fail/f16`, `pass/p10_hyphen_name/`
- [X] T022 [US4] `pub` visibility of items and fields, and qualified names (FR-046). Passes: `fail/f13_private/`, `fail/f19_private_field/`
- [X] T023 [US4] Emission of one `.c` per module and the internal header (FR-050, FR-052). Passes: `pass/p08_modules/`

## Phase 7: User Story 5 - Debug in the source (P3)

- [X] T024 [US5] `#line` directives on every emitted statement (FR-051)
- [X] T025 [US5] Add to the suite: every `pass/` case compiles with `-Wall -Wextra -Werror` (FR-049)
- [X] T026 [US5] Check the emitter item by item against the emission profile (FR-053)
- [X] T026a [US5] Add to the suite: every `pass/` and `trap/` case runs with `-fsanitize=address,undefined` with no report (SC-006)

## Phase 8: The book as the test (FEAT-006)

- [X] T030 [US1] Add the `// stdin:` directive to `tests/README.md` and to the runner: the following `// text` lines are fed to standard input
- [X] T031 [US1] `io.ask_<T>` in `std.io` and in the runtime, with the `input` trap (FR-072, FR-074). New cases: `pass/p13_ask.grz`, `trap/t07_input_ends.grz`
- [X] T032 [US1] Field paths in format texts (FR-073). New cases: `pass/p14_format_fields.grz`, `fail/f22_format_unknown_field.grz`
- [X] T033 Extractor in `docs/tools/` that turns the code blocks and terminal outputs of Chapters 1 to 4 into acceptance cases under `tests/book/`, using the markers "Não compila", "Gera trap" and "Comportamento indesejado" (SC-008)
- [X] T034 Run the extracted cases in the suite; every difference is fixed in the compiler or, when the book is wrong, reported to the author

**Checkpoint**: `hello-world` and `hailstone` run as the book shows.

## Phase 9: Polish

- [X] T027 Confirm that no `fail/` case calls the C compiler (FR-056, SC-003)
- [X] T028 Check a `gdb` breakpoint on a line of the Grizzly source (SC-004), automated in `tests/debugger.rs`
- [X] T029 Record in the Clarifications of `spec.md` every point where the specification was silent and the decision taken

## Dependencies

- Phase 1 and Phase 2 block all the others.
- US2 depends on US1. US3 and US4 depend on US1 and are independent of each other.
- US5 depends on US1 to US4.
