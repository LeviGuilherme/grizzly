# Tasks: Shared data

**Input**: `spec.md`, `plan.md` and `research.md`

## Phase 1: The book (M1)
- [ ] T001 `docs/src/ch26-concorrencia.md`: rules 1 to 17 (FR-001)
- [ ] T002 Appendices A, C and D, where they differ from the rules (FR-001)

## Phase 2: Atomic and globals (M2)
- [ ] T003 Cases of rules 1 to 3, 15 and 16, seen failing
- [ ] T004 `src/parser.rs`, `src/sigs/`, `src/check/`, `src/borrow.rs`, `src/emit/`: globals (R4, FR-005)
- [ ] T005 `src/std/sync.grz` and `src/check/tasks.rs`: `Atomic` (R1, FR-002)

## Phase 3: Mutex (M3)
- [ ] T006 Cases of rules 4 to 8, seen failing; the case of the lock in `tests/tasks/runtime.c`
- [ ] T007 `src/rt/grz_sched.c`: the lock and who waits (R2)
- [ ] T008 `src/std/sync.grz`: `Mutex` and `lock`; `return` of a `void` call in a template (R6, FR-003)
- [ ] T009 `src/borrow/crossing.rs`: what a lock keeps (rule 7)

## Phase 4: Order of the locks (M4)
- [ ] T010 Cases of rules 9 to 14, seen failing
- [ ] T011 The module of the locks: names, pairs, cycles, `E0511` (R3, FR-004)
- [ ] T012 `lock_both`, and `@pure` (rules 12 to 14)
- [ ] T013 `src/doc.rs`: locks and waits (FR-008)

## Phase 5: Split (M5)
- [ ] T014 Cases of rule 17, seen failing; `src/std/slice.grz` (R5, FR-006)

## Phase 6: Docs and close (M6)
- [ ] T015 Speed beside Go (SC-005), the same machine code (SC-004), repeated runs (SC-003)
- [ ] T016 The editor, `grizzly fmt`, `grizzly help E0511` and the grammars (FR-009)
- [ ] T017 The three translations (FR-001)
- [ ] T018 The ADR, `docs/architecture/`, the checks of the protocol, the pull request

## Order

The phases follow one another; phase 5 depends only on phase 1.
