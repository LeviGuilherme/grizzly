# Tasks: The measures

**Input**: `spec.md`, `plan.md` and `research.md`

## Phase 1: The lock (M1)
- [ ] T001 `docs/src/ch26-concorrencia.md`: who gets a lock that is freed
- [ ] T002 Cases of rules 1 to 3, with the thread sanitizer, a held lock that sleeps and the chosen orders
- [ ] T003 `src/rt/grz_sched.c`: the lock (R3), measured on SC-001 to SC-003

## Phase 2: Printing (M2)
- [ ] T004 Where the time goes (R5), then the change, measured on SC-004

## Phase 3: The programs of tasks (M3)
- [ ] T005 `bench/run.py` and `bench/evaluate.py`: a program whose reference is Go, with their tests
- [ ] T006 The six programs, in Grizzly and in Go

## Phase 4: The generator (M4)
- [ ] T007 `tests/fuzz/`: the generator, the reduction and their tests
- [ ] T008 The fixes of BUG-050 to BUG-055 taken out one by one (SC-005); the hour of SC-006, and a bug for each finding
- [ ] T009 The generator in the integration round

## Phase 5: Docs and close (M5)
- [ ] T010 ADR-0064, `docs/architecture/`, `bench/README.md`, `specs/performance-path.md`, the translations
- [ ] T011 The checks of the protocol and the pull request

## Order

The phases follow one another. Phases 3 and 4 depend on neither of the first two.
