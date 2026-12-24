# Tasks: Pools, `Drop` and `Linear`

**Input**: `specs/027-pools-and-drop/spec.md`, `plan.md` and `research.md`

## Phase 1: The book (M1)
- [x] T001 `docs/src/ch24-pools.md` and `ch23-task-graph.md`: the answers of the clarifications, the life of a place (R1), the mark of an empty place (R4) (FR-001)
- [x] T002 `ch18-generics.md`, `ch26-concorrencia.md`, `ch33-biblioteca.md` and Appendices A, C, D and E: `@changes` (ADJ-002), the codes and the grammar (FR-001)

## Phase 2: Left over (M2)
- [x] T003 Cases of rule 29, seen failing; the order of the declarations in `src/emit.rs` (BUG-058)
- [x] T004 A test of rule 30, seen failing; `src/complete.rs` (BUG-059)

## Phase 3: Drop (M3)
- [x] T005 Cases of rules 16 to 19, seen failing
- [x] T006 `src/ifaces.rs`, `src/sigs.rs`, `src/check.rs`, `src/emit.rs`: the interface and the call at the end of a value (R4)
- [x] T007 The empty place: `take`, the mark and the trap `empty` (rule 21)
- [x] T008 The moves out of a type with `Drop` (rule 18), in `src/borrow.rs`
- [x] T008a Rules 31 and 32, with cases seen failing; `src/borrow.rs` (BUG-060, BUG-061)
- [x] T009 The generated programs that count each `drop` (SC-006)

## Phase 4: Linear (M4)
- [x] T010 Cases of rules 22 to 28, seen failing
- [x] T011 `src/borrow.rs`, `src/check.rs` (R5)

## Phase 5: Module pools (M5)
- [ ] T012 Cases of rules 1 to 7 and 20, seen failing; `task-graph` in the suite
- [ ] T013 `src/parser.rs`, `src/sigs.rs`, `src/check.rs`, `src/modules.rs`: the declaration, the types and the operations
- [ ] T014 `src/emit.rs`, `src/rt/grz_rt.h`: the places, the uses and the end of the program (R1)
- [ ] T015 `src/bounds.rs`, `src/emit.rs`: the checks that are not made (R2), SC-003

## Phase 6: What a function changes (M6)
- [ ] T016 Cases of rules 12 to 15, seen failing
- [ ] T017 `src/changes.rs`, `src/borrow.rs`, the summary of a module, `src/doc.rs`, `src/lsp.rs` (R3)
- [ ] T018 `@pure` and `@changes`

## Phase 7: Growing pools and pools in a struct (M7)
- [ ] T019 Cases of rules 8 to 11, seen failing
- [ ] T020 `src/std/pool.grz`, `src/check.rs`, `src/emit.rs` (R6)

## Phase 8: Speed (M8)
- [ ] T021 `list_ops`, `probe`, `ring_buffer` and `iter_chain`, each change measured alone (R7), SC-004
- [ ] T022 The new program of `bench/` in the five languages (SC-002)

## Phase 9: Docs and close (M9)
- [ ] T023 Editors, `src/complete.rs`, `src/std/decl/`, `src/explain/`, `editors/skill/`; translations; `tests/book-*/`; `tests/fuzz/`
- [ ] T024 ADR-0047 and ADR-0048, the constitution, architecture pages, README
- [ ] T025 `bench/` against `dev` (SC-005), the checks of the `lint` job, `cargo test`, protocol checks, pull request into `dev`
