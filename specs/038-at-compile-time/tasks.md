# Tasks: At compile time

**Input**: `specs/038-at-compile-time/spec.md`, `plan.md` and `research.md`

## Phase 1: The book (M1)
- [x] T001 `docs/src/ch32-compilacao.md`: `switch`, the values of variants, `std.types`, `@named` and `@skip`, floating point, the steps (rules 2, 7, 14, 20, 21, 25)
- [x] T002 `docs/src/ch12-erros.md`, `ch30-baixo-nivel.md`, `ch31-heartbeat.md`, `ch33-biblioteca.md`, `ch34-comando.md` and Appendices A, C, D and E, where they differ from the rules

## Phase 2: Conditions (M2)
- [x] T003 Keep the C and the time of every case of the suite, to compare (SC-003)
- [x] T004 Cases of rules 1 to 5, seen failing
- [x] T005 `src/std/target.grz`, `src/std/build.grz`, `src/target.rs`, `src/sigs/`: the constants of the target and of the command (rule 5)
- [x] T006 `src/check/statements.rs`, `src/absent.rs`: the side kept, the names of the other, and the modules that leave with it (rules 1 to 4)

## Phase 3: Targets and options (M3)
- [ ] T007 Cases of rules 6 to 11, seen failing
- [ ] T008 `src/project.rs`, `src/deps.rs`, `src/driver.rs`: `targets`, `--all-targets` and the targets of a dependency (rules 6 to 8)
- [ ] T009 `src/project.rs`, `src/modules.rs`, `src/sigs/`, `src/driver.rs`: `[options]`, `import options`, `--option`, `--all-options` (rules 9 to 11)
- [ ] T010 `src/cache.rs`: the files of each target, mode and set of options apart

## Phase 4: Evaluator (M4)
- [ ] T011 Cases of rules 12 to 17, seen failing
- [ ] T012 `src/evaluate.rs`: values, places, numbers, texts, structs, enums, control, `defer`, errors, functions and interfaces
- [ ] T013 `src/evaluate.rs`: the functions of `std.mem` that the collections use (R4)
- [ ] T014 `src/sigs/consts.rs`, `src/driver.rs`: constants, lengths and arguments of templates in the rounds (R3, rules 12 and 16)
- [ ] T015 `E0901`, `E0902`, `const_steps` (rules 13 and 14); contracts (rule 17)
- [ ] T016 The comparison of the two times, over the suite and the fuzzer (SC-002)

## Phase 5: Assertions and sizes (M5)
- [ ] T017 Cases of rules 18 and 19, seen failing
- [ ] T018 `src/sigs/layout.rs`, `src/emit/`: the size and the alignment of every type, with `_Static_assert` in the C (R6, rule 19)
- [ ] T019 `src/parser.rs`, `src/sigs/`: `assert` outside functions and `E0903` (rule 18)

## Phase 6: Reflection (M6)
- [ ] T020 Cases of rules 20 to 25, seen failing
- [ ] T021 `src/std/types.grz`, `src/check/`: the constants of a type and `T is Interface` (rules 1, 20 and 21)
- [ ] T022 `src/check/`, `src/sigs/`: the `for` written out, `get` and `set`, `pub`, and `E0702` with the field (rules 22 to 24)
- [ ] T023 `src/parser.rs`, `src/sigs/`: `@named` and `@skip` (rule 25)

## Phase 7: Docs and close (M7)
- [ ] T024 `src/fmt.rs`, `src/complete.rs`, `src/lsp.rs`, `src/explain.rs`, `tests/explain/`, `editors/`: what is new
- [ ] T025 The three translations and the paragraphs of `docs/spec/` (SC-006)
- [ ] T026 The two ADRs, `docs/architecture/`, README
- [ ] T027 The integration round, the checks of the protocol, the performance table against `dev`, the pull request

## Order

The phases follow one another, except that phase 3 does not depend on phase 4, and T002 may go beside phase 2.
