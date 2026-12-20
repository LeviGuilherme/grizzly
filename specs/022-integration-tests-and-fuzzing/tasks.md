# Tasks: Integration tests and fuzzing

**Input**: `specs/022-integration-tests-and-fuzzing/spec.md`, `plan.md` and `research.md`

## Phase 1: The book (M1)
- [ ] T001 `docs/src/ch20-testes.md` and `ch34-comando.md`: what R1 to R3 fix that the chapters leave open (`--max-len`, the time per run, the GCC message, the names `<file>.<function>`)
- [ ] T002 Appendices C and D; translations; `check_grammar.py`, `extract_cases.py`

## Phase 2: Integration tests (M2)
- [ ] T003 Cases in `tests/etapa-5/test/` (a library and a program with `tests/`, a private item, a name clash), seen failing
- [ ] T004 `src/driver.rs`, `src/project.rs`, `src/modules.rs`: `tests/` as dependents of the package in `grizzly test`

## Phase 3: Bytes tests (M3)
- [ ] T005 Cases: a bytes test with saved inputs, one that fails on a saved input, `E0217` for other shapes and for `@trap`
- [ ] T006 `src/sigs.rs`, `src/emit.rs`, `src/driver.rs`: the shape, the harness, the runner over the inputs

## Phase 4: Fuzzing (M4)
- [ ] T007 `src/rt/grz_fuzz.h`: coverage, mutations, corpus, limits
- [ ] T008 `src/driver.rs`: `--fuzz`, `--seconds`, `--max-len`, supervision, reduction, saving
- [ ] T009 `tests/fuzz.rs`: a planted defect found and reduced; a clean function stops at `--seconds`; GCC refused
- [ ] T010 CI on Linux, macOS and Windows

## Phase 5: Compiler fuzzing (M5)
- [ ] T011 `tests/fuzz/fuzz.py` (generator, mutator, oracles, reduction) and `tests/fuzz/test_fuzz.py`
- [ ] T012 Step 3 of `tests/integration/round.py` with the budget in the report
- [ ] T013 A first run; each finding as a bug with a failing case, fixed or brought to the owner

## Phase 6: Docs and close (M6)
- [ ] T014 ADR-0036; `docs/architecture/tools.md`, `runtime.md`; README; `tests/MANUAL_TESTS.md`
- [ ] T015 Protocol checks, `cargo test`, PR into `dev`; close FEAT-026 and IMP-044 on merge
