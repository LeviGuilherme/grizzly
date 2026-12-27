# Tasks: Library functions in the caller

**Input**: `spec.md` and `plan.md`

## Phase 1: Map lookups (M1)
- [X] T001 `tests/etapa-6/fail/f100_inline_is_the_library_s_mark.grz` (FR-003)
- [X] T002 `src/sigs/`: `inline` in the record of a function, accepted only in the library (FR-001, FR-003)
- [X] T003 `src/emit/header.rs` and `src/rt/grz_rt.h`: `GRZ_INLINE` on both forms of a function (FR-001, FR-002)
- [X] T004 `src/std/map.grz`: `get`, `find`, `edit`, `has` and their search (FR-004)
- [X] T005 The whole suite on a hosted runner beside Blood and Rust, with sizes (FR-005): map_lookup 0.093 s to 0.074 s, Blood 0.057 s, Rust 0.198 s; no other program moves and no executable grows
- [X] T006 ADR-0061, the compiler and runtime pages, IMP-093, the protocol's checks, the pull request

## Phase 2: Text appends (M2)
- [ ] T007 `src/std/text.grz`: the fast path of append marked and measured (IMP-094)

## Order

Phase 1 is one pull request. Phase 2 is another, after it.
