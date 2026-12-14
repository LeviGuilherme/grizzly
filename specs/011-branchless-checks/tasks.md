# Tasks: Checked branches without a jump

**Input**: `specs/011-branchless-checks/spec.md`, `plan.md`

`cargo test`, `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` keep passing after every phase.

## Phase 1: Evidence

- [x] T001 Reproduce the hand measurements on hailstone (today's form, the deferred flag, the choice with builtins, the choice with constant limits) with Clang and GCC; keep the numbers for the ADR (spec input, R3, R4)

## Phase 2: Tests first (US1, US2, P1)

- [x] T002 [P] [US1] `tests/etapa-3/trap/`: odd side overflows at its line; both sides overflow, the first of the side taken is named; signed sides with a negative constant (FR-003)
- [x] T003 [P] [US1] `tests/etapa-3/pass/`: the side not taken would overflow and nothing traps; the assignment form; a side that is a plain variable (FR-001, FR-003)
- [x] T004 [US2] Unit tests in `src/driver.rs` on the emitted C: a pure choice (return and assignment forms) has it; a side with a call or a division by a variable keeps the jump (FR-001, FR-002, FR-005)

## Phase 3: The choice (M1, US1, P1)

- [x] T005 [US1] `src/rt/grz_rt.h`: `grz_f<op>_<T>` and the constant-limit forms `grz_f<op>k_<T>` (R2, R3, FR-004)
- [x] T006 [US1] `src/emit.rs`: the recognizer of a pure choice (R1, FR-002)
- [x] T007 [US1] `src/emit.rs`: the emission under `#if defined(__clang__) && defined(__OPTIMIZE__)` (R2, R4, FR-005, FR-006)

## Phase 4: Decision, docs and measurement

- [x] T008 [P] ADR-0020; regenerate the constitution with the protocol's generator
- [x] T009 [P] `docs/architecture/compiler.md` and `runtime.md`
- [x] T010 The performance suite with Clang and with GCC against `dev` (SC-001, SC-002, FR-007); `cargo test` and `CC=gcc cargo test --test suite` (SC-003)
- [x] T011 The protocol's documentation, README and constitution checkers

## Dependencies

Phase 1, then Phase 2, then Phase 3 (T005 before T007, T006 before T007), then Phase 4.
