# Tasks: The two boards

**Input**: `specs/037-boards/spec.md`, `plan.md` and `research.md`

## Phase 1: Toolchains (M1)
- [x] T001 Keep the C of every case of the suite, to compare (SC-004)
- [x] T002 `installer/toolchain/`: Espressif's Clang trimmed for the three systems, the AVR for Windows (R5), and the helpers of compiler-rt for both chips
- [x] T003 The echo of R1 and R4 built and run by GitHub's runners on Linux, macOS and Windows, before anything is built on them
- [x] T004 `src/toolchain.rs`: `grizzly toolchain <target>` and the search of the emulators, with cases in `tests/toolchain.rs` (rule 22)

## Phase 2: The book (M2)
- [x] T005 `docs/src/ch29-uart-driver.md`: `unsafe = true`, where the target package comes from, `--port` (rules 1, 10, 20)
- [x] T006 `docs/src/ch04-conceitos-comuns.md`, `ch30-baixo-nivel.md`, `ch34-comando.md` and Appendices A, C, D and E, where they differ from the rules (rules 2 to 22)

## Phase 3: Targets (M3)
- [x] T007 Cases of rules 1 to 6, seen failing; the directive `// target:` in `tests/suite.rs` and `tests/README.md`
- [x] T008 `src/target/`, `src/project.rs`, `src/driver.rs`, `src/modules.rs`: the target, and what exists in it (rules 1 to 4)
- [x] T009 `src/types.rs`, `src/check/`, `src/bounds.rs`, `src/emit/`: `usize` of the target (rules 5 and 6, IMP-008, ADJ-015)
- [x] T010 `src/rt/grz_rt.h` divided in checks and system; the comparison with T001 (SC-004)
- [x] T011 `src/cache.rs`: the files of each target apart

## Phase 4: Unsafe and registers (M4)
- [x] T012 Cases of rules 7 to 16, seen failing
- [x] T013 `src/lexer.rs`, `src/parser.rs`, `src/ast.rs`, `src/check/`, `src/project.rs`: `unsafe`, `unsafe = true`, `check --unsafe` (rules 7 to 11)
- [x] T014 `src/std/hardware.grz`, `src/sigs/`, `src/emit/`: registers, `@at` and `hardware.at` (rules 12 to 16)

## Phase 5: ESP32-S3 (M5)
- [x] T015 `src/rt/boards/esp32s3/`: the start, the memory map with flash, the trap by the serial port (R1, R3, rules 19 and 21)
- [x] T016 `src/target/`: the image, the memory used, the emulator and `--port` (rules 17, 20 and 22)
- [x] T017 `src/stacks.rs`: the stack of `main` (rule 18)
- [x] T018 `uart-driver` and the programs of Chapter 29 in the suite (SC-001); the suite on the chip (SC-003)

## Phase 6: Arduino Uno (M6)
- [x] T019 `src/rt/boards/atmega328p/`: the start, the memory map, the wait of blink
- [x] T020 The trap as a number, its table, and its reading in the emulator (R6, R7, rule 21)
- [x] T021 Constants in program memory (R8, rule 19); the `.hex`
- [x] T022 Blink and echo in Grizzly and in C, with their sizes checked (SC-002)

## Phase 7: Docs and close (M7)
- [x] T023 The job `boards` in `.github/workflows/`, the packing in the release, `uart-driver` in the Candidate workflow and in the integration round
- [x] T024 `src/fmt.rs`, `src/complete.rs`, `src/lsp.rs`, `src/explain.rs`, `tests/explain/`, `editors/`: what is new
- [x] T025 The three translations and the paragraphs of `docs/spec/` (SC-005)
- [x] T026 The two ADRs, `docs/architecture/`, README
- [x] T027 The checks of the protocol, the performance table against `dev`, the pull request

## Order

The phases follow one another, except that phases 5 and 6 do not depend on each other and T005 and T006 may go beside phase 1.
