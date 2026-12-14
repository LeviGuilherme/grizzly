# Tasks: Performance suite

**Input**: `specs/010-performance-suite/spec.md`, `plan.md`

Nothing under `src/` changes. `cargo test`, `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` keep passing; from Phase 3 on, `python3 bench/run.py --quick` and the runner's unit tests pass.

## Phase 1: Setup

- [ ] T001 `bench/` with `README.md` (what is measured, how to run, how to add a program) and `programs/`, `results/` (FR-001)
- [ ] T002 `AGENTS.md`: a map row for `bench/`

## Phase 2: The programs (M1, US1, P1)

- [ ] T003 [P] [US1] `bench/programs/<name>/` for hailstone, probe, ring_buffer, loop_proven and loop_runtime: the Grizzly and C versions copied from `prototype/risk/cost/`, and `input.py` with the prototype's inputs (FR-002, R1)
- [ ] T004 [P] [US1] The Rust version of each program, same algorithm and integer widths, buffered input (R1)
- [ ] T005 [P] [US1] The Go version of each program, same algorithm and integer widths, buffered input (R1)

## Phase 3: The runner (M2, US1 and US2, P1)

- [ ] T006 [US1] `bench/run.py`: find the tools, build every version with the modes of R2, leave out missing languages with a message (FR-003, FR-005)
- [ ] T007 [US1] Output check by hash before any timing; exit 1 naming the program and versions that differ (FR-004)
- [ ] T008 [US1] Alternating runs, median, interquartile range, ratios to C, Rust and Go, the warning under 100 ms; `--quick`, `--only`, `--runs`, `--grizzly` (R3)
- [ ] T009 [US2] `--save` (Markdown and JSON with machine and tool versions) and `--compare` with the regression rule of R4 (FR-006)
- [ ] T010 [P] [US2] `bench/test_run.py`: unit tests for median, interquartile range, the regression rule, refusing a comparison across C compilers, reading a report

## Phase 4: CI, docs and the baseline (M3, US3, P2)

- [ ] T011 [US3] `.github/workflows/bench.yml` (manual and `workflow_call`, read-only permissions, actions pinned by commit, report as artifact) and a `bench` job in `release.yml` that no publishing job needs (FR-007, R5, R6)
- [ ] T012 [US3] `ci.yml`: the lint job runs `python3 bench/run.py --quick` and `python3 -m unittest bench/test_run.py`
- [ ] T013 [P] ADR-0014 in `docs/adr/`; regenerate the constitution with the protocol's generator
- [ ] T014 [P] `docs/architecture/benchmarks.md`; README development section; `.agents/memory/workflow.md` line on milestone pull requests (FR-009)
- [ ] T015 [P] `tests/MANUAL_TESTS.md`: "Measure a milestone" with the protocol's manual test tool
- [ ] T016 Measure `dev` with `--save v0.3.0-base` twice on the same machine; check SC-001 and SC-002; commit the report
- [ ] T017 The protocol's documentation, README, design and manual test checkers

## Dependencies

Phase 1, then Phase 2 (its three tasks in parallel), then Phase 3, then Phase 4. T016 needs `--release`, which PR 47 brings to `dev`.
