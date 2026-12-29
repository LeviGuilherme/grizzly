# Tasks: Counting bits

**Input**: `spec.md` and `plan.md`

## Phase 1: Counting bits (M1)
- [X] T001 `docs/src/ch04-conceitos-comuns.md`: rules 1 to 6, after the bits by name (FR-001)
- [X] T002 `tests/etapa-1/pass/p18_counting_bits.grz` and three cases in `tests/etapa-1/fail/` (FR-004)
- [X] T003 `src/tast.rs` and `src/check/given.rs`: the three entries of `BitOp`, no argument, the type `u32` (FR-002)
- [X] T004 `src/emit/expressions.rs` and `src/rt/grz_rt.h`: the call and the functions over the builtins, zero answered first (FR-003)
- [X] T005 `src/complete.rs` and `src/std/decl/language.grz`: completion, hover and declaration (FR-005)
- [X] T006 `docs/po/`: English, French and Spanish; `tests/book*/` regenerated (FR-001)
- [X] T007 ADR-0060, the runtime page, the README, the protocol's checks, the pull request

## Phase 2: Map with control bytes (M2)
- [X] T008 `src/std/map.grz`: the search finds the byte with `trailing_zeros`, and a put is one walk (prototype, branch `feat/032-map-control-bytes-v2`)
- [X] T009 The parts of map_lookup beside today's map, measured locally: 79 ms against 96 ms growing, 55 ms against 36 ms with the room reserved; not at or under today's map in every part (FR-006), so it was not taken to a hosted runner
- [X] T010 It stops: the record is in IMP-093, and the owner chose the lookups placed in the caller instead (specs/033-library-functions-in-the-caller)

## Order

Phase 1 is one pull request. Phase 2 starts after it merges and is another.
