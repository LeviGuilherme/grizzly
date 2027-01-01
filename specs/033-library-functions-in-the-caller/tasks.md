# Tasks: Library functions in the caller

**Input**: `spec.md` and `plan.md`

## Phase 1: Map lookups (M1)
- [X] T001 `tests/etapa-6/fail/f225_inline_is_the_library_s_mark.grz` (FR-003)
- [X] T002 `src/sigs/`: `inline` in the record of a function, accepted only in the library (FR-001, FR-003)
- [X] T003 `src/emit/header.rs` and `src/rt/grz_rt.h`: `GRZ_INLINE` on both forms of a function (FR-001, FR-002)
- [X] T004 `src/std/map.grz`: `get`, `find`, `edit`, `has` and their search (FR-004)
- [X] T005 The whole suite on a hosted runner beside Blood and Rust, with sizes (FR-005): map_lookup 0.093 s to 0.074 s, Blood 0.057 s, Rust 0.198 s; no other program moves and no executable grows
- [X] T006 ADR-0061, the compiler and runtime pages, IMP-093, the protocol's checks, the pull request

## Phase 2: Text appends (M2)
- [X] T007 `src/std/text.grz`: the append of a text with an allocator marked and measured on text_build, locally: 0.166 s before and 0.170 s after, no gain, so it is not marked; the cost of text_build is in the short copies and in `format` (IMP-094, IMP-095)

## Order

Both phases are in one pull request: phase 2 measured no gain and changes no code.
