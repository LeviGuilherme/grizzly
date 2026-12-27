# Tasks: Failures and orders

**Input**: `spec.md`, `plan.md` and `research.md`

## Phase 1: Proof (M1)
- [x] T001 The list of the values alive in the C of three programs of `bench/`, by hand, and its cost (R1)
- [x] T002 The holder of an end of a channel, when it is given to a task (R3)

## Phase 2: The book (M2)
- [x] T003 `docs/src/ch26-concorrencia.md`, `ch27-counter-server.md`, `ch34-comando.md` and the appendices: rules 1 to 14

## Phase 3: Supervised groups (M3)
- [x] T004 Cases of rules 1 to 8, seen failing
- [x] T005 `src/emit/`: the list of the values alive (R1)
- [x] T006 `src/rt/grz_sched.c`: the end of a task that failed, `failed()`, `poisoned` (R2)
- [x] T007 `src/std/task.grz` and `src/check/tasks.rs`: `supervised`, `Failure`, `spawn` refused
- [x] T008 A trap at each check of each program of tasks (SC-002)

## Phase 4: Deadlock in part (M4)
- [ ] T009 Cases of rules 9 and 10, seen failing
- [ ] T010 `src/rt/grz_sched.c`: what can still be woken (R3)

## Phase 5: Chosen orders (M5)
- [ ] T011 Cases of rules 11 to 14, seen failing
- [ ] T012 `src/rt/grz_sched.c`: one thread, the seed and the virtual clock (R4)
- [ ] T013 `src/driver.rs`: `--schedules`, `--seed` and the report

## Phase 6: Docs and close (M6)
- [ ] T014 The `Tasks` workflow, the editor, `grizzly help`, the three translations
- [ ] T015 The ADR, `docs/architecture/`, the checks of the protocol, the pull request

## Order

The phases follow one another. Phase 1 decides whether the others go as written.
