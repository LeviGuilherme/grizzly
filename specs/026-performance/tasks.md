# Tasks: Performance against Rust

**Input**: `specs/026-performance/spec.md`, `plan.md` and `research.md`

## Phase 1: Numbers and texts (M1)
- [x] T001 Cases of the limits of every integer type, in `println`, `eprintln`, `show` and `Text.format`
- [x] T002 `src/rt/grz_rt.h`: the digits (R5)
- [x] T003 `mem.copy` in `src/std/mem.grz`, `text.grz` and the arena (R5)

## Phase 2: Library traps (M2)
- [ ] T004 Cases of the line of a trap from the program, a closure, an interface, a drop and a derived `==` (rule 4)
- [ ] T005 `src/emit.rs`: the place as a parameter (R1)

## Phase 3: Map (M3)
- [ ] T006 Cases of story 2, and the comparison with a list of pairs
- [ ] T007 `src/std/map.grz`: the empty places and the mask; the walk in `src/check.rs` and `src/emit.rs` (R4)
- [ ] T018 Chapters 16 and 18, with translations (FR-005); cases of story 4
- [ ] T019 `src/rt/grz_rt.h`, `src/emit.rs`: the secret and the two hashes (R7)

## Phase 4: Sums and positions (M4)
- [ ] T008 Cases of story 3, with every way out of the loop
- [ ] T009 `src/bounds.rs`: the position proven by the `for` over a collection (IMP-036)
- [ ] T010 `src/emit.rs`: one check for the sum (R2)

## Phase 5: Chains (M5)
- [ ] T011 Cases of the edges of `skip`, `limit`, `filter` and `map`, with closures that trap
- [ ] T012 `src/emit.rs`: the chain as one loop (R3)

## Phase 6: Alignment and BUG-049 (M6)
- [ ] T013 The measures of R6 on the three systems, and the decision in `src/driver.rs`
- [ ] T014 `BUG-049`: a case with a time limit, then the answer kept for each type

## Phase 7: Docs and close (M7)
- [ ] T015 ADR-0043 and ADR-0044, the constitution, architecture pages
- [ ] T016 `bench/` against `dev` and Rust (SC-001 to SC-005); the fuzzer against `dev`
- [ ] T017 `cargo test`, protocol checks, pull request into `dev`
