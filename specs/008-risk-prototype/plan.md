# Implementation Plan: Risk prototype

**Branch**: `feat/008-risk-prototype` | **Date**: 2026-12-13 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/008-risk-prototype/spec.md`

## Summary

A throwaway prototype, kept in `prototype/risk/` and outside the compiler, answers the four questions of the roadmap's risk prototype and delivers a short report (`specs/008-risk-prototype/report.md`) with a verdict per question. The cost of the checks is measured on Linux by compiling the C that `grizzly emit-c` writes and a hand-written C version of the same program with the same Clang flags, timing both and counting the checks left in the generated C. The pool inference and the stack analysis are one small whole-program analyzer in Rust, run on hand-written descriptions of programs (functions, calls, pool changes, frame sizes), because pools, `fn` values, interfaces and tasks do not exist in the compiler yet. The size on the Arduino Uno is read from AVR GCC builds of a blink and a serial echo, in plain C and in the C the compiler would emit with the small-target choices of Chapter 30.

## Technical Context

**Language/Version**: Rust stable (the analyzer, as its own package with an empty workspace so it never joins the compiler's build), Python 3.12 (the measurement scripts, like the book's tools), C11 (the hand-written programs).

**Primary Dependencies**: none beyond the standard libraries; Clang 18 for the host measurement; AVR GCC and avr-libc from the Ubuntu archive for the size measurement, installed only where the prototype runs.

**Storage**: files: measurement results as CSV and Markdown tables under `prototype/risk/results/`.

**Testing**: `cargo test` inside `prototype/risk/analyzer` (every hand-written case checked against its expected answer); the measurement scripts check that both versions of each program print the same output before timing them.

**Target Platform**: Linux x86-64 for the host measurements; ATmega328P (Arduino Uno) for the size measurement, by cross-compilation only.

**Project Type**: a one-off study with a report; no change to the compiler.

**Performance Goals**: the analyzer handles a generated program of 10,000 functions; its time and growth are reported, not targeted.

**Constraints**: no change to `src/`, `tests/`, `docs/src/` or the compiler's `Cargo.toml` (FR-010); timings stated with their noise (median and spread of at least 30 runs).

**Scale/Scope**: 3 programs of the book (`hailstone`, `probe`, `ring-buffer`) and 2 check-stress loops; about 20 analyzer cases; 2 Arduino programs in 2 forms each.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | How this plan meets it |
| --- | --- |
| I. Design (modularity, clean code, explicit errors) | The analyzer has three units: the case reader, the analysis (call graph, strongly connected components, pool sets, stack depth) and the report writer; errors in a case file name the file and line. |
| II. Simplicity first | No framework, no third-party crate; one Python script per measurement. The analyzer reads a line-based description, not Grizzly source. |
| III. Architecture style: pipeline | The analyzer is a pipeline: read case → build call graph → resolve indirect calls → condense cycles → pool sets and stack depth → compare with the expected answer. |
| IV.2 Evidence | Every analyzer case carries its expected answer and is a `cargo test`; every timing is preceded by an output equality check. |
| IV.3 Documentation describes today | The report is the new document; `AGENTS.md` gains one map row for `prototype/risk/` while it exists. |
| IV.9 No attribution | Checked on every commit and on the pull request. |
| Constraint: single crate, stable Rust, no `unsafe`, no dependencies (ADR-0002) | Untouched: the analyzer is a separate package that the compiler never depends on, with `unsafe_code = "forbid"` and no dependencies. |
| Constraint: the book defines the language (ADR-0004) | The book is not changed; proposed changes become backlog items (Clarifications). |
| Constraint: three systems from the first release (ADR-0005) | Not affected: no driver, runtime or installer change. The measurement is Linux only, as the owner decided. |

No violation; Complexity Tracking is empty. Re-checked after Phase 1: still no violation.

## Project Structure

### Documentation (this feature)

```text
specs/008-risk-prototype/
├── spec.md
├── plan.md              # this file
├── research.md          # decisions on method
├── data-model.md        # case, measurement, verdict
├── quickstart.md        # how to reproduce every number
├── contracts/
│   ├── case-format.md   # the analyzer's input description
│   └── report.md        # the report's required shape
├── report.md            # the deliverable (written during implementation)
└── tasks.md
```

### Source Code (repository root)

```text
prototype/risk/
├── README.md            # what this is, that it is throwaway, how to run it
├── cost/
│   ├── programs/        # the Grizzly programs measured (copied from the suite and the book)
│   ├── c/               # their hand-written C versions and the two check-stress loops
│   ├── inputs/          # standard input for probe and ring-buffer
│   └── measure.py       # emit-c, compile both with the same flags, check outputs, time, count checks
├── analyzer/            # Rust package: pool inference and stack analysis
│   ├── Cargo.toml       # [workspace] empty, no dependencies
│   ├── src/
│   └── cases/           # hand-written descriptions with expected answers
├── avr/
│   ├── c/               # blink and serial echo in plain C
│   ├── grizzly-form/    # the same programs as the compiler would emit them, small-target runtime
│   └── measure.py       # build with avr-gcc, read sizes with avr-size
└── results/             # tables written by the scripts and quoted by the report
```

**Structure Decision**: one folder per question family under `prototype/risk/`, apart from `src/` and `tests/`, so the later removal is a single folder deletion. The report lives in the spec folder so it outlives the prototype's code.

## Complexity Tracking

Empty: the Constitution Check has no violation.

## Dev Cycle Protocol

### Backlog items and release

FEAT-013 (Risk prototype), release v0.3.0 (`docs/ROADMAP.md`). Closes when the report is merged. Each change the author approves from the report becomes a new backlog item in the release of the stage it affects (FR-013); this plan adds those items only after the author's decision.

### Tests (quality-assurance)

- Automated: the analyzer's cases run under `cargo test` in `prototype/risk/analyzer`; the measurement scripts refuse to time a pair whose outputs differ. The compiler's own `cargo test` must still pass unchanged (SC-005).
- CI: the analyzer's tests are not added to CI; the prototype is throwaway and its numbers come from one machine.
- Manual tests: none added, changed or removed; the curated suite covers the product, and this feature ships nothing to users.
- Acceptance: every question has a verdict (SC-001); a second run reproduces the numbers within the stated noise (SC-002); every case the analyzer claims to answer matches its expected answer (SC-003); the report proposes a numeric ratio target (SC-004).

### Documentation (architecture-docs, user-docs)

- New: `specs/008-risk-prototype/report.md`, the deliverable; `prototype/risk/README.md`.
- `AGENTS.md`: one row in the map for `prototype/risk/`, removed with the folder.
- No `docs/architecture` page and no ADR: the prototype is not part of the system, and its decisions on method live in `research.md`. Decisions the author takes from the report (for example a target for the cost of checks in `TECH_SPEC.md`) are made in their own backlog items.
- README: unchanged.

### CI, release and observability (devops-release)

No workflow change: the CI already ignores folders outside the compiler, and the conformance check reads the pull request's path (full). No version impact: nothing user-visible changes, the version stays 0.2.0 until the v0.3.0 candidate. No logs or telemetry.

### Security, migration and rollback

No secrets; the AVR toolchain comes from the Ubuntu archive. No data migration. Rollback: revert the pull request; nothing else depends on `prototype/risk/`.
