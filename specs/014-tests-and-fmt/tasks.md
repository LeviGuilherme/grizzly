# Tasks: Tests in the language and one style for every file

**Input**: `specs/014-tests-and-fmt/spec.md`, `plan.md`

`cargo test`, `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` keep passing after every task; `python3 docs/tools/extract_cases.py --check` and `check_grammar.py` after every change to the book.

## Phase 1: The book (M1)

- [x] T001 [US1] Appendix C: `E0217`, an attribute where it does not apply; Chapter 20: the rules of `@test` and `@trap` (where they go, what a test may take and return, the kinds of `@trap`) and that `assert` outside a test stops like `panic` (FR-009)
- [x] T002 [US1] Regenerate the book cases; the translations' `.po` files synced with the protocol's book tool

## Phase 2: Attributes and `assert` (M1, US1, P1)

- [x] T003 [US1] Lexer: the `@` token; unit test
- [x] T004 [US1] Parser and AST: attributes before a function; unit test (R6)
- [x] T005 [US1] Checker: `@test` and `@trap` rules, E0217 for every other attribute and misuse; `fail/` cases f35 to f39 (R6)
- [x] T006 [US1] `assert(cond)` and `assert(cond, format, args...)` in the checker, the emitter and `grz_rt.h` (`grz_assert_begin` and `grz_assert_end`); `pass/` p17 (a true assert), `trap/` t07 (a false one) (R5)
- [x] T007 [US2] `build`, `run` and `emit-c` leave tests out; driver test that the emitted C, and so the `--release` executable, is the same with and without tests (R4, SC-003)

## Phase 3: `grizzly test` (M2, US1 and US2, P1)

- [x] T008 [US2] The test entry point: `--grz-list` and running one test by name, `void!E` reported as `returned <Error>` (R1, R2)
- [x] T009 [US2] The runner in the driver: filter, `--list`, `--release`, a thread pool, one process per test, outcomes and output (R1, R2, R3)
- [x] T010 [US2] Sanitizers on Linux and macOS for the test program (FR-006)
- [x] T011 [US2] The suite's `test/` folder kind in `tests/suite.rs` and `tests/README.md`; cases t-01 to t-06: passing tests, a failing assert with its message, `void!E`, `@trap` matched and missed, a folder program with a filter, `--list` (R9)
- [x] T012 [US2] `grizzly test` without `main`; `build` and `run` still ask for it

## Phase 4: `grizzly fmt` (M3, US3, P1)

- [x] T013 [US3] Lexer mode that keeps comments as tokens; unit test
- [x] T014 [US3] `src/fmt.rs`: the rules of R7, unit cases per rule and idempotence
- [x] T015 [US3] `grizzly fmt <file | folder> [--check]`: refuses what does not parse, writes through a temporary file
- [x] T016 [US3] The corpus test: every `.grz` of `tests/` that parses and every program of `tests/book*/` unchanged by `fmt`; the Chapter 2 example (R8, SC-002)
- [x] T017 [US3] CI: the corpus test of T016 runs in every `cargo test` of CI; a `grizzly fmt --check tests` step would stop at the `fail/` cases that do not parse, which `fmt` refuses by design

## Phase 5: Docs, editors and manual tests (M4)

- [x] T018 [P] ADR-0023; `docs/architecture/compiler.md` and `runtime.md`; regenerate the constitution with the protocol's generator
- [x] T019 [P] README: the commands and features; `--help` text of the driver
- [x] T020 [P] Editors: `@test`, `@trap` and `assert` in the TextMate grammar, the highlighting check and the editor snapshot
- [x] T021 [P] `tests/MANUAL_TESTS.md`: MT-RUN for `grizzly test` and `grizzly fmt`, with the protocol's manual test tool
- [x] T022 The protocol's documentation, README, manual test, backlog and roadmap checkers

## Dependencies

Phase 1 before Phase 2 (the book first). Phase 2 before Phase 3. Phase 4 needs only T003 (the lexer) and can run beside Phase 3. Phase 5 last, T022 at the end.
