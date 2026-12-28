# Tasks: The command

**Input**: `spec.md`, `plan.md` and `research.md`

## Phase 1: The book (M1)
- [x] T001 `docs/src/`: Chapters 2, 14, 26 and 34 and Appendix C, rules 1 to 18

## Phase 2: The path of the program (M2)
- [x] T002 Cases of rules 1 to 5, seen failing, with a link, spaces, accents, a long path and a deleted file
- [x] T003 `src/std/decl/process.grz`, `src/rt/grz_rt.h` and the emission (R1, R2)

## Phase 3: The version of the project (M3)
- [ ] T004 Cases of rules 6 to 11 in `tests/packages.rs`, seen failing
- [ ] T005 `src/project.rs`, `src/deps.rs` and `src/manage.rs`: the field and `E0310` (R3)

## Phase 4: The C compiler (M4)
- [ ] T006 Cases of rules 12 to 18, seen failing, with a local server and a false toolchain
- [ ] T007 `src/toolchain.rs`: the search, `gcc` and `cc`, the places it looked in
- [ ] T008 `grizzly toolchain` and the question in the terminal (R4, R5)
- [ ] T009 The workflow of the installers on the three systems, and the suite with the `gcc` it finds

## Phase 5: Docs and close (M5)
- [ ] T010 The editor, `grizzly help`, the three translations
- [ ] T011 The ADR, `docs/architecture/`, the manual tests, the checks of the protocol, the pull request

## Order

The phases follow one another. Phases 2, 3 and 4 do not depend on each other.
