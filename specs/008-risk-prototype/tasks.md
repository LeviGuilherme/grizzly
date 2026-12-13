# Tasks: Risk prototype

**Input**: `specs/008-risk-prototype/spec.md`, `plan.md`, `research.md`, `data-model.md`, `contracts/`, `quickstart.md`

Nothing under `src/`, `tests/`, `docs/src/` or the root `Cargo.toml` changes. The compiler's `cargo test`, `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` pass at the end of every phase; the analyzer's own `cargo test`, `cargo fmt --check` and `cargo clippy -- -D warnings` pass from Phase 4 on.

## Phase 1: Setup

- [X] T001 `prototype/risk/README.md`: what the prototype is, that it is throwaway and removed after the author's decisions, how to run each part (points to `quickstart.md`)
- [X] T002 `AGENTS.md`: one map row for `prototype/risk/` (FR-011)
- [X] T003 [P] `prototype/risk/analyzer/Cargo.toml` with an empty `[workspace]`, no dependencies, `unsafe_code = "forbid"`; check that `cargo build` at the root does not build it (FR-010)

## Phase 2: Foundational

- [X] T004 Record the environment once in `prototype/risk/results/environment.md`: machine, CPU, kernel, Clang version, compiler commit (FR-008)

## Phase 3: The cost of the checks (M1, US1, P1)

- [X] T005 [P] [US1] `prototype/risk/cost/programs/`: `hailstone`, `probe` and `ring-buffer` with the book's functions and their printing moved out of the loop; `measure.py` gives each an input that makes it run for at least 100 ms (FR-002)
- [X] T006 [P] [US1] `prototype/risk/cost/c/`: hand-written C of the three programs, plain idiomatic C with no checks, the same output for the same input (FR-002)
- [X] T007 [P] [US1] The two check-stress loops in Grizzly and C: index proven in range, index read at run time (FR-003)
- [X] T008 [US1] `prototype/risk/cost/measure.py`: `grizzly build` with `GRIZZLY_CFLAGS=-O2` and the C version with `clang -std=c11 -g -O2`, plus the generated C with a cold trap, refuse a pair whose outputs differ, alternate at least 30 runs, median and interquartile range, `.text` size, ratio (R1)
- [X] T009 [US1] Check counts per kind in each generated C file (R3); write `prototype/risk/results/cost.md`
- [X] T010 [US1] Second run on the same machine; record that the medians stay within the stated spread (SC-002)

## Phase 4: The pools each function changes (M2, US2, P1)

- [X] T011 [US2] Analyzer reader for `contracts/case-format.md`, errors naming file and line, unit tests
- [X] T012 [US2] Call graph, resolution of `fn`-type and interface calls in a closed world, Tarjan condensation, pool sets, the `@pure` promise check (R5), unit tests
- [X] T013 [P] [US2] Cases with expected answers: direct calls, mutual recursion, `fn` values, interface methods, a `@pure` function that breaks its promise, a value taken in one module and called in another (FR-004, FR-005)
- [X] T014 [US2] `generate <n>` and the scaling run at 100, 1,000, 10,000 and 100,000 functions, with indirect calls as one node per type and as one edge per candidate; write `prototype/risk/results/analyzer.md`

## Phase 5: The stack analysis (M3, US4, P2)

- [X] T015 [US4] Stack depth per task as the longest path of frame sizes; `cannot` with the cycle or the unresolved call named (FR-006), unit tests
- [X] T016 [P] [US4] Cases: a tree of calls, direct and mutual recursion, a call through an `fn` value whose candidates are known, one whose candidates include a recursive function; the stack answers go to `prototype/risk/results/analyzer.md`

## Phase 6: The Arduino Uno (M4, US3, P2)

- [X] T017 [P] [US3] `prototype/risk/avr/c/`: blink and serial echo in plain C for the ATmega328P
- [X] T018 [P] [US3] `prototype/risk/avr/grizzly-form/`: the same programs as the compiler would emit them, with a small-target runtime following Chapter 30, each choice switchable (traps as number and line, constants in program memory, 16-bit `usize`)
- [X] T019 [US3] `prototype/risk/avr/measure.py`: `avr-gcc -mmcu=atmega328p -Os`, `avr-size`, program and working memory against 32 KB and 2 KB, what each choice saves, with the AVR GCC version (FR-007, FR-008, R6); write `prototype/risk/results/avr.md`

## Phase 7: The report (M5, US5, P1)

- [X] T020 [US5] `specs/008-risk-prototype/report.md` following `contracts/report.md`: one section per question with promise, method, results, verdict and proposed change; the ratio target for `TECH_SPEC.md` (FR-009, FR-012, SC-004)
- [X] T021 [US5] The list of proposed changes for the author, each with where it applies and the release it would go to (FR-013)
- [X] T022 Final checks: the compiler's tests, format and lint unchanged and passing; the protocol's documentation checkers; no attribution text in the diff

## Dependencies

- Phase 1 before everything; Phase 2 before Phases 3 and 6.
- Phase 3 (cost) and Phase 4 (pools) are independent; Phase 5 needs the analyzer of Phase 4; Phase 6 is independent of 3 to 5.
- Phase 7 needs Phases 3 to 6.

## Milestones (plan envelope)

M1 Cost of the checks · M2 Pool inference · M3 Stack analysis · M4 Arduino Uno size · M5 Report
