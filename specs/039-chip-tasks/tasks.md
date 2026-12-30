# Tasks: Interrupts and tasks on the chip

**Input**: `specs/039-chip-tasks/spec.md`, `plan.md` and `research.md`

## Phase 1: The book (M1)
- [x] T001 `docs/src/ch30-baixo-nivel.md`: the timers taken, `Transfer` and `lend`, one processor, deep sleep, the watchdog, target packages by others (rules 1 to 10, 16 to 24)
- [x] T002 `docs/src/ch12-erros.md`: `trap.Info` on each target (rules 25 to 28)
- [x] T003 `docs/src/ch26-concorrencia.md`, `ch31-heartbeat.md`, `ch33-biblioteca.md` and Appendices B, C, D and E, where they differ from the rules

## Phase 2: Bits and layout (M2)
- [x] T004 Keep the C and the time of every case of the suite, to compare (SC-005)
- [x] T005 Cases of rules 1 to 8 and 29, seen failing
- [x] T006 `src/parser.rs`, `src/sigs/`: `@as`, `@bits`, `@packed`, `@align`, with `E0802` and `E0804` (rules 1, 2, 4, 6, 7)
- [x] T007 `src/check/`, `src/borrow.rs`: the range of a field, conversions, and the references refused (rules 3, 5, 6)
- [x] T008 `src/emit/`, `src/sigs/layout.rs`, `src/evaluate/`: masks and shifts, `Reg` of an `@as` struct, sizes held by the C compiler (SC-006)
- [x] T009 The order of bytes, and the conversion of BUG-079 at both times (rules 8, 29)

## Phase 3: Tasks and time (M3)
- [x] T010 Cases of rules 11 to 15, seen failing
- [x] T011 `src/rt/boards/`: the vectors, what an interrupt saves, the change of task, the timer and the sleep of each chip
- [x] T012 `src/rt/grz_sched_board.c`: groups, channels, `select`, times, locks, priorities, `deadlock`
- [x] T013 `src/absent.rs`, `src/emit/board.rs`, `src/boards.rs`: what exists, and what enters the build (rules 11, 15)
- [x] T014 `src/stacks.rs`: the room for an interrupt in each stack (rule 14, R6)
- [x] T015 `heartbeat`, and the cases of stage 7 on the ESP32-S3 (SC-001, SC-002)

## Phase 4: Interrupts (M4)
- [x] T016 Cases of rules 9, 10 and 16 to 21, seen failing
- [x] T017 `src/std/esp32s3.grz`, `src/std/atmega328p.grz`: `Irq`, `Gpio`, `Watchdog`, `Dma` (rules 9, 10)
- [x] T018 `src/std/task.grz`, `src/rt/`: `Handler` and `interrupt` (rules 16 to 18)
- [x] T019 `src/check/`, `src/changes.rs`: what may wait, and `E0803` (rule 19)
- [x] T020 `src/std/sync.grz`: `Critical`, and `Atomic` on both chips (rules 20, 21)
- [x] T021 The echo by interrupt, its size on the Uno and the long run (SC-001, SC-003, SC-004)

## Phase 5: Waits and lent memory (M5)
- [x] T022 Cases of rules 22 to 24, seen failing
- [x] T023 `src/std/hardware.grz`: `wait_until`, `Transfer`, `Loan`, `lend`

## Phase 6: Traps (M6)
- [x] T024 Cases of rules 25 to 28, seen failing
- [x] T025 `src/std/trap.grz`, `src/sigs/`, `src/check/`: `on_trap` and `trap.Info` (rules 25, 27)
- [x] T026 `src/rt/`, `src/boards/emulator.rs`: when it runs, on each target (rules 26, 28)

## Phase 7: Docs and close (M7)
- [x] T027 `src/fmt.rs`, `src/complete.rs`, `src/lsp.rs`, `src/explain.rs`, `editors/`: what is new
- [x] T028 The three translations and the paragraphs of `docs/spec/` (SC-007)
- [x] T029 The two ADRs, `docs/architecture/`, README, the two backlog items
- [X] T030 The integration round with `heartbeat` on the boards (IMP-045), the checks of the protocol, the performance table against `dev`, the pull request

## Order

The phases follow one another. Phases 2 and 6 depend on no other.
