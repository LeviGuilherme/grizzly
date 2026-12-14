# Implementation Plan: Performance suite

**Branch**: `feat/010-performance-suite` | **Date**: 2026-12-14 | **Spec**: `specs/010-performance-suite/spec.md`

## Summary

IMP-015: a permanent benchmark suite in `bench/`, measuring the same programs written in Grizzly, C, Rust and Go, with one Python command that builds, checks outputs, times alternately, compares with a saved baseline and saves the report per version. It starts from the five programs of the risk prototype. Every milestone of stage 3 runs it locally and puts the table in its pull request; a workflow measures every release and can be run by hand, without ever blocking a pull request.

## Technical Context

**Language/Version**: Python 3.12 (standard library only) for the runner; the benchmark programs in Grizzly, C11, Rust (stable `rustc`, no Cargo) and Go (stable)
**Primary Dependencies**: none; Clang (or GCC), `rustc` and `go` on the `PATH`, each optional except Clang
**Storage**: reports in `bench/results/<version>.{md,json}`
**Testing**: a self-test mode (`--runs 1 --quick`) run in CI's existing lint job, so a broken program or runner is caught without timing anything
**Target Platform**: timing on Linux; building checked on Linux in CI
**Project Type**: a tool outside the compiler crate
**Performance Goals**: the whole suite in under 10 minutes with 30 runs (SC-001)
**Constraints**: no change to the compiler; no new dependency; the job never required
**Scale/Scope**: five programs now; more join as stages bring their features

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The runner is split into building, checking, timing and reporting functions; programs are data (a folder each) |
| II. Simplicity First | Standard library Python, `rustc` and `go build` on single files, no harness framework |
| III. Architecture Style: pipeline | Not touched: nothing in the compiler changes |
| IV. Development Cycle | The quick mode is the test of the suite itself; outputs are compared before any timing |
| Architecture decisions | ADR-0002 holds (no dependency in the crate); a new ADR-0014 records how performance is measured and that it never gates a pull request |

Re-checked after the design: no violation.

## Project Structure

### Documentation (this feature)

```text
specs/010-performance-suite/
├── spec.md
├── plan.md              # this file, with the research decisions
├── tasks.md
└── checklists/requirements.md
```

The decisions, the data and the contract are short enough to live in this plan.

### Source Code (repository root)

```text
bench/
├── README.md            # what is measured, how to run, how to add a program
├── run.py               # the runner
├── programs/
│   ├── hailstone/{hailstone.grz, hailstone.c, hailstone.rs, hailstone.go, input.py}
│   ├── probe/...
│   ├── ring_buffer/...
│   ├── loop_proven/...
│   └── loop_runtime/...
└── results/
    └── v0.3.0-base.{md,json}   # the baseline before stage 3's first milestone
.github/workflows/bench.yml     # workflow_dispatch and workflow_call; called by release.yml
```

**Structure Decision**: a top-level `bench/` folder, as the backlog item and the roadmap's other tools (`installer/`, `editors/`) do.

## Design decisions (research)

**R1. Programs and inputs.** Each program folder holds the four sources and `input.py`, which prints the program's standard input (inputs of several megabytes are generated, not committed). The Grizzly and C versions are copied from `prototype/risk/cost/`; the Rust and Go versions are written to the same algorithm, using fixed-width integers of the same width as the Grizzly version, reading standard input line by line with buffered readers, as an ordinary programmer of that language would. *Alternatives*: the Computer Language Benchmarks Game programs (heavily tuned, not comparable to what the book teaches).

**R2. Build modes.** Grizzly: `grizzly build --release` (IMP-009, `-O2`, every check on). C: `-std=c11 -O2`. Rust: `rustc -C opt-level=3 -C overflow-checks=on` and `=off` (two rows: Rust's default release mode is `off`, and `on` is the one comparable to Grizzly's guarantees). Go: `go build` (bounds checks always on, overflow wraps). Same C compiler for Grizzly and C.

**R3. Timing.** The method of the prototype: build once, check that every version prints the same output (FR-004, compared by hash), then run the versions alternately `--runs` times, timing each with `time.perf_counter` around the process, and report the median and the interquartile range. A version whose median is under 100 ms gets a warning.

**R4. Comparison.** `--compare <json>` reads a saved report; a row regresses when its Grizzly to C ratio grew by more than the larger of 5% and the sum of the two interquartile ranges relative to the medians. Reports carry the C compiler and its version; comparing across compilers is refused.

**R5. Where it runs.** Locally before every milestone pull request of a stage, compared with a run on `dev` (or with the latest saved report). In CI, `bench.yml` runs on `workflow_dispatch` and is called by `release.yml` as a separate job that the publishing jobs do not need, uploading the report as an artifact; it is never a required check. The lint job runs `bench/run.py --quick` (build and output check only, no timing) so the suite does not rot. *Alternatives*: timing every pull request in CI (the runners' noise is larger than the regressions to catch).

**R6. Rust and Go in CI.** The Ubuntu runner has `rustc`; Go comes from `actions/setup-go`, pinned by major version as the other workflows pin their actions. Locally, a missing language is left out with a message (FR-005).

## Contracts

- **Command**: `python3 bench/run.py [--runs N] [--quick] [--only NAME] [--grizzly PATH] [--compare FILE] [--save VERSION]`; exit 0 on success, 1 when outputs differ or a build fails, 2 on bad arguments. `--compare` never changes the exit code: regressions are marked in the table, and the decision stays with the owner.
- **Report** (`bench/results/<version>.json`): `{ "version", "date", "machine", "os", "tools": {name: version}, "runs", "programs": [{ "name", "rows": [{ "lang", "median_s", "iqr_s", "ratio_c" }] }] }`; the `.md` is the same table for people.

## Validation (quickstart)

1. `python3 bench/run.py --quick` builds every version and checks the outputs agree (seconds).
2. `python3 bench/run.py --save v0.3.0-base` on `dev` writes the baseline and prints the table.
3. Running it twice gives ratios within ±5% (SC-002).
4. `gh workflow run bench.yml` (by the owner) uploads the report as an artifact.

## Complexity Tracking

None: no constitution violation.

## Dev Cycle Protocol

### Backlog items and release

IMP-015, in release `v0.3.0` (Cases and errors). It comes before milestone 1 of `grizzly_cases_and_errors`, so every milestone of that plan is measured.

### Tests (quality-assurance)

- `bench/run.py --quick` in the lint job of CI: every program builds in every installed language and the outputs agree.
- Unit tests of the runner's pure parts (median, interquartile range, regression rule, report reading) with `python3 -m unittest bench/test_run.py`, run in the same job.
- Manual suite: a new test, "Measure a milestone", with the steps of the validation above, since timing cannot run in CI reliably.
- Acceptance criteria: SC-001 to SC-003.

### Documentation (architecture-docs, user-docs)

- `bench/README.md`; a row for `bench/` in the map of `AGENTS.md`; a short page `docs/architecture/benchmarks.md`.
- ADR-0014: "Performance is measured against C, Rust and Go by a suite outside the crate, locally per milestone and in CI per release, and never gates a pull request". Plan 2 of the stage (`specs/009-cases-and-errors`) then uses the next numbers for its two ADRs.
- `.agents/memory/workflow.md`: one line saying every milestone pull request of a stage carries the suite's table compared with `dev` (FR-009).
- README: a line in the development section on how to run the suite.

### CI, release and observability (devops-release)

New `bench.yml` (manual and called by `release.yml`); `release.yml` gains a `bench` job that the publishing jobs do not depend on; the lint job of `ci.yml` runs the quick mode and the runner's unit tests. No version bump by itself (part of `0.3.0`). The report is the observability: an artifact per release and the saved files.

### Security, migration and rollback

No secrets; the workflow has read-only permissions. Nothing is migrated. Rollback is reverting the merge on `dev`.

## Execution steps and milestones

1. **M1 Programs**: the five programs in four languages with their inputs, outputs checked equal.
2. **M2 Runner**: build, check, time, report, compare, save; unit tests.
3. **M3 CI and docs**: `bench.yml`, the job in `release.yml`, the quick mode in `ci.yml`, ADR-0014, architecture page, README, memory line, manual test; the baseline `v0.3.0-base` measured on `dev`.
