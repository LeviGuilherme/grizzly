# Tasks: Proofs and references

**Input**: `specs/016-proofs-and-references/spec.md`, `plan.md`, `research.md`, `data-model.md`, `contracts/`, `quickstart.md`

Tests come first in every phase. The cases of `tests/etapa-4/` are written, and seen failing, before the code that makes them pass. An existing case is never changed to make it pass. At the end of every phase:

- `cargo test` (with the sanitizers), `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` pass.
- The milestone's pull request carries the `bench/run.py` table against `dev`.

## Phase 1: Setup

- [x] T001 `tests/suite.rs` and `tests/README.md`: the directive `// expect-no-check: <bounds|overflow> @ L`, read against the generated C of the case (R6), with a unit test of the runner
- [ ] T002 [P] `tests/architecture.rs`: the phase of `fields`, between `check` and `bounds` (M4, with the module)

## Phase 2: Blocks end their variables (US1, P1, M1, BUG-008)

- [x] T003 [P] [US1] `tests/etapa-4/fail/`:
  - each shape of US1: a slice of an inner array kept in an outer `str`; a list from an inner arena; a loop body kept to the next round; `break` and `return` out of the block;
  - the matching `pass/` cases: not used after the block, and assigned again before the use.
- [x] T004 [US1] `src/borrow.rs`: a scope-end step per block, branch, loop body and case, and before each jump out of blocks; a dead origin, `E0504` at the loan with a note at the use (R1, contracts/diagnostics.md)
- [x] T005 [US1] `backlog close BUG-008` with the pull request, on merge

## Phase 3: Elements taken out of a collection (US2, P1, M2, BUG-009)

- [x] T006 [P] [US2] `tests/etapa-4/pass/`:
  - `remove`, then `clear`, then a use of the element;
  - `remove`, then `insert` of the same element;
  - `pop` of a `str`, then `clear`;
  - `fail/`: a write to the buffer while the popped `str` is used, and a method that returns a slice of its elements.
- [x] T007 [US2] `src/sigs.rs`: `can_point_into(holder, place)`, and the implementers of an interface for `ref dyn I` (R2, data-model); covered by the `tests/etapa-4/` cases `p50` and `f91` to `f93`, since the relation needs the types of a whole program
- [x] T008 [US2] `src/borrow.rs`: under the cautious rule, the result borrows an argument only when `can_point_into` holds, and otherwise takes the argument's loans (R2)
- [ ] T009 [US2] `backlog close BUG-009` with the pull request, on merge

## Phase 4: Remainders and early exits (US3, P2, M3, IMP-005)

- [x] T010 [P] [US3] `tests/etapa-4/`:
  - `pass/` with `expect-no-check: bounds` for `data[e % N]`, `data[e % xs.len()]`, and an index after `if (i >= xs.len()) return;`;
  - near misses that keep the check: `% (N + 1)`, the index changed after the test, and a signed `e`.
- [x] T011 [US3] `src/bounds.rs`: facts from `%` by the length, from the negation of a condition after an early exit, and from equality guards with an upper bound; facts keyed by field paths, killed by writes to the path or its prefixes (R3, data-model)
- [x] T012 [US3] `ring_buffer` and `generic_queue` in the suite: the generated C has lost the checks of `(head + count) % N`; performance note

## Phase 5: Ranges of private fields (US3, P2, M4, IMP-013)

- [x] T013 [P] [US3] `tests/etapa-4/`:
  - `pass/` with `expect-no-check` for the queue's `data[head]`, `count += 1` and `head + 1`, and for the ring buffer of Chapter 7;
  - near misses that keep the checks: a `pub` field, a literal `{ .count = N + 1 }` in the module, a write that leaves the range unproven, and two fields whose proofs depend on each other;
  - a `trap/` case that still traps when the range is broken by another write.
- [x] T014 [US3] `src/fields.rs`: candidates, writes, induction to a fixed point, `FieldRanges` (R4, data-model); unit tests on small modules
- [x] T015 [US3] `src/driver.rs`, `src/bounds.rs`: run `fields` between `check` and `bounds`; the proven ranges as facts on every read of the field in its module, also for overflow
- [x] T016 [US3] `bench/run.py --compare` against `dev`: `ring_buffer` and `generic_queue` within 5% of C (SC-002); performance note

## Phase 6: Facts for Clang (US4, P3, M5, IMP-014)

- [x] T017 [US4] `src/rt/grz_rt.h`: `GRZ_ASSUME`; `src/emit.rs`: assumptions for proven field ranges at the start of functions, and for facts that removed a check (R5, contracts/generated-c.md)
- [x] T018 [US4] Measure each kind of assumption with `bench/run.py`. Keep the kinds that slow no program down, remove the others, and record both in the performance note.
- [x] T018a BUG-013, found by the review of this phase: `emit` keeps a scalar operand in a temporary when a later part of the same expression or call may change memory, so the parts are read from left to right (Chapter 4); `pass/p59`

## Phase 7: Performance and docs (M6)

- [x] T019 [P] `docs/architecture/compiler.md` (`fields`, scope ends, the narrowed cautious rule, the new facts) and `runtime.md` (`GRZ_ASSUME`); ADR-0028 and ADR-0029; `architecture-docs build_index` and `check_docs`; the constitution regenerated
- [x] T020 [P] The performance notes of this plan; `specs/performance-path.md` (the checks stage 4 already removes); `bench/evaluate.py --quick` shows fewer checks left (SC-003)
- [x] T021 [P] MT-RUN-010 gains a step on the generated C of the queue; `quality-assurance manual_tests validate`
- [x] T022 Run `quickstart.md` end to end

## Phase 8: Views into elements (M7, BUG-010 and BUG-011, added on 2026-12-18)

- [x] T023 [P] `tests/etapa-4/`: `fail/f95` (a view into an element, then `clear`) and `f96` (a view returned by a method of an element, then `push`), both `E0501`; `pass/p55`, the same views used before the list changes and through a `const` slice parameter
- [x] T024 `src/borrow.rs`: a place reached through a position of a slice borrows what the slice refers to, and the block a `@release` collection owns
- [x] T026 [P] `tests/etapa-4/`: `fail/f97` to `f101`, a view or a `dyn` through a list inside a list, a `Text` of a list shown as `str`, an element lent to one call with its list, a `dyn` of an element and a view through a slice a call returned, all `E0501`; `pass/p56`, the same forms used before their lists change
- [x] T027 `src/borrow.rs`: a collection that is an element of a slice is kept alive by what keeps that slice alive; an element lent with `&` lends the list to the other arguments of the call; a `dyn` of an element borrows the list
- [x] T028 [P] BUG-011: `fail/f102` to `f104`, a `for` over a slice expression, over an array in an element and over a list inside a list, then a change of the list in the body, all `E0501`
- [x] T029 BUG-011, `src/check.rs`: a `for` over a slice that is not a variable, or over an array in an element of a slice, keeps the slice in a hidden variable for the whole loop
- [x] T030 Review fixes: `fail/f105` and `f106`, a resource written into an element (or a field of one) while a view into it is used, `E0501`; `pass/p57`, an element taken out of a list inside a list is its own; `pass/p58`, a `for` over part of a variable's own array lets the array change
- [x] T032 Second review: a resource written through a slice that no collection here owns (a slice variable, a `ref T[]` parameter) changes what the slice points into, so a view through the same slice ends there; `fail/f107`, `f108`, `pass/p60`. BUG-014 (a struct with a slice field of resources fails in the C compiler) goes to the backlog
- [x] T031 `python3 bench/evaluate.py --save v0.4.0` again on Linux, with the stage's final code (BUG-013, BUG-010, BUG-011): the same weak points as the first run, all covered by the backlog items the owner approved
- [ ] T025 `backlog close BUG-010` and `backlog close BUG-011` with the pull request, on merge

## Dependencies

- Phase 1 blocks the proofs (Phases 4 to 6). Phases 2 and 3, the bugs, come first and do not depend on each other. Phase 5 needs Phase 4's facts about fields. Phase 6 needs Phase 5. Phase 7 runs at the end.
- Milestones of the plan file: M1 = Phase 2 (with T001 and T002 done in Phase 1 before it), M2 = Phase 3, M3 = Phase 4, M4 = Phase 5, M5 = Phase 6, M6 = Phase 7.
