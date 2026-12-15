# Tasks: An evaluation of the language at the end of every stage

**Input**: `specs/013-stage-evaluation/spec.md`, `plan.md`

Nothing under `src/` changes. `cargo test`, `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` keep passing; from Phase 2 on, `python3 bench/run.py --quick` and the unit tests in `bench/` pass, and from Phase 5 on, `python3 bench/evaluate.py --quick` too.

## Phase 1: Setup

- [x] T001 `bench/README.md`: the five languages, the safety set and the evaluation, in outline (filled in by T020)
- [x] T002 `ci.yml` lint job: run every `bench/test_*.py`

## Phase 2: Five languages, two more programs (M1, US1, P1)

- [x] T003 [P] [US1] `<name>.cpp` for hailstone, probe, ring_buffer, loop_proven and loop_runtime, same algorithm and widths as the C version (FR-001, R1)
- [x] T004 [P] [US1] `bench/programs/modules/` in the five languages, the step function in a second module or file (FR-002, R2)
- [x] T005 [P] [US1] `bench/programs/print_heavy/` in the five languages (FR-002, R2)
- [x] T006 [P] [US1] `bench/programs/startup/` in the five languages (FR-004, R4)
- [x] T007 [US1] `bench/run.py`: the `cpp` row (`clang++`, else `g++`), programs made of several files, the compiler named in the report; unit tests (R1)

## Phase 3: More than time (M2, US1, P1)

- [x] T008 [US1] `bench/run.py`: each run reaped with `os.wait4`, peak memory normalized to kilobytes, left out on Windows; executable size; build time as the median of three clean builds; spread as slowest over median; all in the JSON and the table (FR-003, FR-009, R3)
- [x] T009 [P] [US1] Line counter for the five languages, with unit tests (FR-008, R8)

## Phase 4: Safety and diagnostics (M3, US2, P1)

- [x] T010 [P] [US2] `bench/safety/<defect>/` for overflow, index, use_after_free, null, uninitialized, div_zero and narrowing, a program per language with `// defect` on its line and the input that triggers it (FR-005, R5)
- [x] T011 [P] [US2] `bench/safety/many_errors/` in the five languages, three marked lines (FR-006, R6)
- [x] T012 [US2] The classification (`compile`, `run, line`, `run`, `silent`), whether a compile error names the marked line, and the count of distinct marked lines named; a 10-second limit per run; unit tests on recorded outputs (R5, R6)

## Phase 5: The report and the v0.3.0 evaluation (M4, US3 and US4, P2)

- [x] T013 [US3] `bench/evaluate.py`: runs the suite and the safety set, counts the checks left in each program's generated C per kind, reads the target from `TECH_SPEC.md` and marks each program within or over it (FR-007, R7)
- [x] T014 [US4] The weak point rule and the report: the sections of the contract, "Not measured yet" with the stage of each, `--save` to `bench/results/<version>-evaluation.{md,json}` (FR-010, R9)
- [x] T015 [P] `bench/test_evaluate.py`: classification, check count, line count, weak point rule, report sections
- [x] T016 [P] ADJ-001: the cost target in `docs/product/TECH_SPEC.md`; ADR-0022 extending ADR-0014; regenerate the constitution with the protocol's generator (FR-011)
- [x] T017 [P] `bench.yml`: the `evaluate` input, informative only (R10)
- [x] T018 [P] Section 2 of `AGENTS.md`: the evaluation before each release candidate (FR-011, R10)
- [x] T019 [P] `tests/MANUAL_TESTS.md`: MT-PERF-002 "Evaluate a stage", with the protocol's manual test tool
- [x] T020 [P] `docs/architecture/benchmarks.md` and `bench/README.md` edited in place
- [x] T021 Run `evaluate.py --save v0.3.0` on the machine of record; check SC-001 to SC-003; write the cause and proposal of each weak point and bring them to the owner; the accepted ones become backlog items (SC-004)
- [x] T022 The protocol's documentation, README, manual test, backlog and roadmap checkers

## Dependencies

Phase 1, then Phase 2 (T003 to T006 in parallel, then T007), Phase 3, Phase 4 (T010 and T011 in parallel, then T012), Phase 5 (T013 and T014, then the rest; T021 last but one, T022 last).
