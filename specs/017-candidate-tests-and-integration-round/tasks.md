# Tasks: The candidate's tests on demand and the integration round of a stage

**Input**: `specs/017-candidate-tests-and-integration-round/spec.md`, `plan.md`

The compiler's behaviour does not change. `cargo test`, `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` keep passing, and from Phase 2 on the unit tests in `tests/candidate` and `tests/integration` pass in CI.

## Phase 1: Setup

- [x] T001 `tests/suite.rs` and `tests/debugger.rs`: `GRIZZLY_BIN` names the compiler to test, default the one Cargo built (FR-004, FR-006)
- [x] T002 `tests/suite.rs`: the collector accepts the `integration` folder (FR-013)
- [x] T003 `ci.yml`: run `tests/candidate/test_*.py` and `tests/integration/test_*.py` next to the bench tests

## Phase 2: The candidate workflow (M1, US1, US2, P1)

- [x] T004 [US1] Move the build and package steps of `release.yml` into a reusable workflow; `release.yml` calls it unchanged in behaviour (FR-002)
- [x] T005 [US1] `candidate.yml`: `workflow_dispatch` with `tag` or `ref`, the `assets` job (download and checksum, or the reusable packaging) (FR-001, FR-002)
- [x] T006 [P] [US1] `tests/candidate/report.py` and its unit tests: rows `{id, system, result, evidence}`, the Markdown and JSON report, the run summary, a missing job is a Fail (FR-009)
- [x] T007 [P] [US1] `windows-silent` job with `installer/test/setup-exe.ps1` on the candidate's `setup.exe` (MT-INST-001, 002, 004) (FR-003)
- [x] T008 [US2] `tests/candidate/wizard.ps1` and the `windows-wizard` job: pages in Portuguese, one screenshot each, with and without a C compiler, the finish page's Clang download (MT-INST-005) (FR-003)
- [x] T009 [P] [US1] `unix-install` jobs: macOS (MT-INST-003), macOS without the command line tools (MT-INST-006), Debian without GCC or `libc6-dev` (MT-INST-008), Git Bash and MSYS2 with the uninstall (MT-INST-007) (FR-003)
- [x] T010 [P] [US1] `archives` job on the three systems (MT-REL-001) (FR-003)
- [x] T011 [US1] `tests/candidate/cli_checks.py` and the `programs` job on the three systems: the book's cases and the debugger with `GRIZZLY_BIN`, the CLI checks (MT-RUN-001 to 010, MT-DBG-001); `lldb` in `tests/debugger.rs` on macOS (FR-004, FR-005, FR-006)
- [x] T012 [P] [US1] `tests/candidate/vsix_checks.py` and the `editor` job (MT-EDIT-001) (FR-007)
- [x] T013 [P] [US1] `tests/candidate/rules_check.py` and the `rules` job (MT-GOV-001) (FR-008)
- [x] T014 [US1] Run the workflow with `tag: v0.3.0` and with `ref` of this branch; fix until both are green (SC-003, SC-004). Green with `ref`; a tag made before this change has neither the checks nor `GRIZZLY_BIN`, so the tag mode first runs on the v0.4.0 candidate

## Phase 3: The manual file shrinks (M2, US3, P1)

- [x] T015 [US3] Remove from `tests/MANUAL_TESTS.md` every test the workflow covers; the introduction says where each one runs; MT-INST-006 stays as `Blocked` with a backlog item if T009 could not run it; `manual_tests validate` (FR-010, SC-002)

## Phase 4: The round and the integration program (M3, US4, US5, P1)

- [x] T016 [US5] `tests/integration/pass/inventory/`: the program in four modules with its input, expected output and `@test` functions; its two `trap/` cases (FR-013). Done as the round's trap scenario instead: a case of the suite cannot share the program's modules, so `round.py` runs the program with the input that traps and checks the kind and the marked line
- [x] T017 [US4] `tests/integration/round.py` and its unit tests: the fronts, starting and waiting for `candidate.yml` on the commit, the numbered report, the fronts not covered yet, the exit code (FR-011, FR-012, FR-014)
- [x] T018 Docs: `docs/architecture/acceptance.md`, `docs/architecture/distribution.md`, `tests/README.md`, `AGENTS.md` section 5; `check_docs`, `build_index`

## Phase 5: The first round of v0.4.0 (M4, US6, P1)

- [x] T019 [US6] Run `round.py --save v0.4.0`; record every defect as a bug in v0.4.0 with a case that fails before the fix
- [x] T020 [US6] Fix each bug on its own branch (`fix/<slug>`) into `dev`; bring to the owner any defect that needs a change of the language or the book (FR-015)
- [x] T021 [US6] Run the round again until it finds nothing; commit the last report (SC-005)
