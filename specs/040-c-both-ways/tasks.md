# Tasks: C both ways, and chips described by others

**Input**: `specs/040-c-both-ways/spec.md`, `plan.md` and `research.md`

## Phase 1: The book (M1)
- [x] T001 `docs/src/ch30-baixo-nivel.md`: pointers, types of C, callbacks, `c_include`, `c_flags`, `libraries`, `.bind.toml`, libraries and threads (rules 1 to 29)
- [x] T002 `docs/src/ch30-baixo-nivel.md`: `hardware.Chip` and the package of a target (rules 30 to 35)
- [x] T003 `docs/src/ch34-comando.md` and Appendices B, C, D, E and F, where they differ from the rules

## Phase 2: Pointers (M2)
- [x] T004 Keep the C and the time of every case of the suite, to compare (SC-005)
- [x] T005 Cases of rules 1 to 3, seen failing
- [x] T006 `src/std/pointer.grz`, `src/check/`, `src/emit/`: `Ptr` and `Ptr?`

## Phase 3: Calling C (M3)
- [x] T007 Cases of rules 4 to 15, seen failing
- [x] T008 `src/parser.rs`, `src/modules.rs`: `import c`, and where a header is looked for (rule 4)
- [x] T009 `src/cheader/`: the reading by Clang, the macros, and its cache (rules 5, 6, SC-003)
- [x] T010 `src/sigs/`: types, structs, functions and variables of C, and `E0805` (rules 7 to 10)
- [x] T011 `src/check/`, `src/emit/`: the calls, and the file that holds the header (rules 9, 11, 12, R3)
- [x] T012 `src/project.rs`, `src/cache.rs`, `src/driver.rs`: `c_sources` and the other fields (rules 13 to 15)
- [x] T012b `src/driver.rs`: `grizzly test --checked` (rule 36)

## Phase 4: Descriptions (M4)
- [x] T013 Cases of rules 16 to 21, seen failing
- [x] T014 `src/cheader/`: `.bind.toml`, and the safe functions (rules 16 to 21)
- [x] T015 A program with SQLite and one with zlib

## Phase 5: Called by C (M5)
- [x] T016 Cases of rules 22 to 29, seen failing
- [x] T017 `src/sigs/`, `src/check/`, `src/emit/`: `@export` and callbacks (rules 22 to 25, 29)
- [x] T018 `src/library_c.rs`, `src/driver.rs`: `--lib` (rules 26 to 28)
- [x] T019 Python, and the C project with one module replaced (SC-008)

## Phase 6: Chips by others (M6)
- [ ] T020 Cases of rules 30 to 35, seen failing
- [ ] T021 `src/target.rs`, `src/project.rs`, `src/boards/`: a target read from a package (rules 30, 31, 34, 35)
- [ ] T022 `src/std/hardware.grz`, `src/rt/grz_sched_board.c`: the interfaces of the chip and `grz_interrupt` (rules 32, 33)
- [ ] T023 The package of the Cortex-M3, and the cases of stage 7 on it (SC-006)

## Phase 7: Docs and close (M7)
- [ ] T024 ggml, OpenCL and HIP (SC-001, SC-002), and the cost of the calls (SC-004)
- [ ] T025 `src/fmt.rs`, `src/complete.rs`, `src/lsp.rs`, `src/explain.rs`, `editors/`: what is new
- [ ] T026 The three translations and the paragraphs of `docs/spec/` (SC-007)
- [ ] T027 The three ADRs, `docs/architecture/`, README (ADJ-020), the backlog item
- [ ] T028 The integration round, the checks of the protocol, the performance table against `dev`, the pull request

## Order

The phases follow one another. Phase 6 depends only on phases 2 and 3.
