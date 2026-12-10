# Tasks: Integer bit methods

**Input**: `specs/002-bit-methods/spec.md` and `plan.md`

## Phase 1: Tests first

- [ ] T001 [P] [US1] `tests/etapa-1/pass/p17_bits.grz`: the Chapter 4 example, `with_bit`, a field as wide as the type, signed receivers, positions of other integer types, left-to-right evaluation
- [ ] T002 [P] [US2] `fail/` cases: constant position out of the type (`E0401`), field past the end and width 0 (`E0401`), constant value that does not fit (`E0214`), unknown method on an integer (`E0207`)
- [ ] T003 [P] [US2] `trap/` cases: position known at run time out of range (`bounds`), value known at run time that does not fit (`convert`)

## Phase 2: Implementation

- [ ] T004 [US1] Runtime functions in `src/rt/grz_rt.h` (FR-001, FR-006)
- [ ] T005 [US1] Typed node in `src/tast.rs` and checking in `src/check.rs` (FR-001 to FR-005, FR-008)
- [ ] T006 [US1] Emission in `src/emit.rs` (FR-006, FR-007)

## Phase 3: Polish

- [ ] T007 Regenerate `tests/book/` and confirm the Chapter 4 example (SC-001)
- [ ] T008 Update `docs/architecture/runtime.md` and the README

## Dependencies

Phase 1 before Phase 2; T004 before T006; T005 before T006.
