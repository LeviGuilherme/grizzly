# Tasks: Checked branches without a jump

**Input**: `specs/011-branchless-checks/spec.md`, `plan.md`

`cargo test`, `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` keep passing after every phase.

## Phase 1: Evidence

- [ ] T001 Reproduce the hand measurements on hailstone (today's form, the deferred flag, the choice with builtins, the choice with constant limits) with Clang and GCC; keep the numbers for the ADR (spec input, R3, R4)

## Phase 2: Tests first (US1, US2, P1)

- [ ] T002 [P] [US1] `tests/etapa-3/trap/`: odd side overflows at its line; both sides overflow, the first of the side taken is named; signed sides with a negative constant (FR-003)
- [ ] T003 [P] [US1] `tests/etapa-3/pass/`: the side not taken would overflow and nothing traps; the assignment form; a side that is a plain variable (FR-001, FR-003)
- [ ] T004 [US2] A suite check on `emit-c --release`: hailstone's `next` has the choice under `#if defined(__clang__)`; a branch with a call keeps the jump (FR-001, FR-002, FR-005)

## Phase 3: The choice (M1, US1, P1)

- [ ] T005 [US1] `src/rt/grz_rt.h`: `grz_f<op>_<T>` with the constant-limit form and `grz_trap_first` (R2, R3, FR-004)
- [ ] T006 [US1] `src/emit.rs`: the recognizer of a pure choice, with unit tests (R1, FR-002)
- [ ] T007 [US1] `src/emit.rs`: the emission under `#if defined(__clang__)`, release build only (R2, R4, FR-005, FR-006)

## Phase 4: Decision, docs and measurement

- [ ] T008 [P] ADR-0020; regenerate the constitution with the protocol's generator
- [ ] T009 [P] `docs/architecture/compiler.md` and `runtime.md`
- [ ] T010 The performance suite with Clang and with GCC against `dev` (SC-001, SC-002, FR-007); `cargo test` and `CC=gcc cargo test --test suite` (SC-003)
- [ ] T011 The protocol's documentation, README and constitution checkers

## Dependencies

Phase 1, then Phase 2, then Phase 3 (T005 before T007, T006 before T007), then Phase 4.
