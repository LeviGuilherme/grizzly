# Tasks: Tasks and channels

**Input**: `specs/028-tasks-and-channels/spec.md`, `plan.md` and `research.md`

## Phase 1: Split (M1)
- [x] T001 Keep the C and the diagnostics of every case of the suite, to compare (FR-008)
- [x] T002 `src/check.rs`, `src/sigs.rs` and `src/emit.rs` into `src/check/`, `src/sigs/` and `src/emit/`, a file per concern, with no change of behaviour; `tests/architecture.rs` (IMP-055)
- [x] T003 The comparison with T001, and a pull request of its own

## Phase 2: The book (M2)
- [x] T004 `docs/src/ch25-sensor-pipeline.md` and `ch26-concorrencia.md`: the answers of the clarifications, how a long loop is handled (R1), the limits of threads and tasks (R1, R4), rule 16 (FR-001)
- [x] T005 `ch27-counter-server.md`, `ch28-desenho.md` and Appendices A, C and E, where they differ from the rules (FR-001)

## Phase 3: Runtime (M3)
- [ ] T006 `src/rt/grz_sched.h`: the change of tasks for x86_64 and arm64, the fibers of Windows, the calls of the sanitizers (R2)
- [ ] T007 The variables of the runtime that become of a thread or of a task (R6), rule 10
- [ ] T008 T006 on GitHub's runners, on the three systems and arm64, before T009
- [ ] T009 Threads, queues, priorities and the watcher (R1, R3); stacks and the trap `stack` (R4, rule 9); timers
- [ ] T010 The job of the thread sanitizer in `.github/workflows/` (SC-002)

## Phase 4: Groups (M4)
- [ ] T011 Cases of rules 1 to 13 and 25, seen failing
- [ ] T012 `src/std/task.grz`, `src/std/time.grz`, `src/modules.rs`, `src/check/`, `src/emit/` (FR-002, FR-003)
- [ ] T013 Story 4: long loops and waits inside the system (rule 7)

## Phase 5: What crosses (M5)
- [ ] T014 Cases of rules 14 to 18, seen failing
- [ ] T015 `src/borrow.rs`, `src/changes.rs`: the loans of a group, pools, and allocators (R5, FR-004)

## Phase 6: Channels (M6)
- [ ] T016 Cases of rules 19 to 22, seen failing
- [ ] T017 `src/std/sync.grz` and `src/rt/grz_sched.h` (FR-005)

## Phase 7: Select and deadlock (M7)
- [ ] T018 Cases of rules 23 and 24, seen failing; `sensor-pipeline` and `counter-server` in the suite (SC-001)
- [ ] T019 `src/parser.rs`, `src/ast.rs`, `src/tast.rs`, `src/check/`, `src/borrow.rs`, `src/emit/`, `src/fmt.rs`: `select` (R7, FR-006)
- [ ] T020 The trap `deadlock` and its list (R8, rule 24)

## Phase 8: Speed (M8)
- [ ] T021 The same machine code in the programs with no task (SC-004)
- [ ] T022 Creating a task, and a value that goes and comes, beside Go; ten thousand tasks asleep (SC-005, SC-006)
- [ ] T023 The repeated runs on the three systems (SC-003)

## Phase 9: Docs and close (M9)
- [ ] T024 `src/complete.rs`, `src/lsp.rs`, `src/explain.rs`, `editors/`: what is new (FR-009)
- [ ] T025 The three translations (FR-001)
- [ ] T026 ADR-0052, ADR-0053, `docs/architecture/runtime.md` and `compiler.md`, README
- [ ] T027 The checks of the protocol, the performance table against `dev`, the pull request

## Order

Phase 1 is merged before the others begin. Phases 4 to 7 follow one another. T005 may go beside T006.
