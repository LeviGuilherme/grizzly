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
- [ ] T008 `src/std/map.grz`: the search finds the byte with `trailing_zeros`, generated in the caller
- [ ] T009 The parts of map_lookup on a hosted runner, beside today's map, Blood and Rust (FR-006, SC-003)
- [ ] T010 The owner's decision on `p32_a_map_with_no_memory_to_grow`, then the pull request, or the record of why it stops

## Order

Phase 1 is one pull request. Phase 2 starts after it merges and is another.
