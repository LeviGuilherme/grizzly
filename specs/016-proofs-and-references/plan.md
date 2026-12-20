# Implementation Plan: Proofs and references

**Branch**: `feat/016-proofs-and-references` | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/016-proofs-and-references/spec.md`

## Summary

This plan fixes the two reference bugs found in the first plan of stage 4, then removes the checks the compiler can prove never fail. Every check that can fail stays.

- **BUG-008**: `borrow` gets a step for the end of each block (R1).
- **BUG-009**: the cautious rule for templates, `dyn` and builtins is narrowed by what the result's type can point into (R2).
- **IMP-005**: `bounds` learns the remainder by the length, the facts after an early exit, and facts about fields (R3).
- **IMP-013**: a new analysis infers the ranges of private fields over their module and proves them by induction (R4). This is what lets the queue of Chapter 17 and the ring buffer of Chapter 7 drop their checks.
- **IMP-014**: `emit` gives Clang the proven facts as assumptions, kept only where they are measured not to slow anything down (R5).

The language and the book do not change.

## Technical Context

**Language/Version**: Rust, stable, edition of the crate (ADR-0002); the generated code is C11

**Primary Dependencies**: none (one crate, no third-party dependencies, no `unsafe`)

**Storage**: N/A

**Testing**: `cargo test`: the acceptance suite in `tests/etapa-4/`, with the sanitizers on Linux and macOS, and unit tests in each module. Also `python3 bench/run.py` and `bench/evaluate.py`.

**Target Platform**: Linux, macOS and Windows (ADR-0005), with the Clang of the installation (ADR-0021)

**Project Type**: compiler (command-line tool)

**Performance Goals**: `ring_buffer` and `generic_queue` within 5% of C. No program of the suite more than 5% slower than before. Compile time of the suite's programs within 10% of today.

**Constraints**: no check that can fail is removed. Facts given to the C compiler are only the proven ones. The book is not changed to make a proof possible.

**Scale/Scope**: two bug fixes in `borrow` and `sigs`; two extensions of `bounds`; one new module (`fields`, the ranges of private fields); assumptions in `emit` and `grz_rt.h`. About 30 new acceptance cases.

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The field ranges are one new module with one job, inferring and proving ranges, fed the typed tree and read by `bounds`. The bug fixes stay inside `borrow` and `sigs`. Each piece is unit-tested. |
| II. Simplicity First | Facts stay on straight paths and tested branches, as today, with no loop analysis (stage 12). Ranges are inferred only for private fields. Assumptions are added only where measured to help. |
| III. Architecture Style: pipeline | One stage added between `check` and `bounds`: `fields`, which takes the typed program and returns the field ranges. `tests/architecture.rs` gets the new module. Stages do not call each other. |
| IV. Development Cycle | Each fix starts with a regression case. Each proof comes with a `pass/` case and a near-miss case. Bugs come first, in milestones 1 and 2. |
| Product requirements (TECH_SPEC) | Checks stay in the optimized build, except the ones proven impossible, as ADR-0017 and ADR-0022 ask (prove more and check less, never drop a check). Diagnostics stay at the user's line. |
| Architecture decisions | Follows ADR-0001 to ADR-0027. Adds ADR-0028 (the ranges of private fields are inferred over their module) and ADR-0029 (proven facts are given to Clang as assumptions). |

Re-checked after the design: no violation.

## Project Structure

### Documentation (this feature)

```text
specs/016-proofs-and-references/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── diagnostics.md
│   └── generated-c.md
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
src/
├── borrow.rs        # end-of-block step (R1); cautious calls narrowed by type (R2)
├── sigs.rs          # can_point_into, implementers of an interface (R2)
├── fields.rs        # new: ranges of private fields, inferred and proven over the module (R4)
├── bounds.rs        # % by the length, early exits, facts about fields, field ranges (R3, R4)
├── emit.rs          # GRZ_ASSUME for proven facts (R5)
├── driver.rs        # runs fields between check and bounds
└── rt/grz_rt.h      # GRZ_ASSUME

tests/
├── etapa-4/{pass,fail,trap}/   # regression cases of BUG-008 and BUG-009, proof cases and near misses
├── suite.rs                    # the expect-no-check directive (R6)
├── README.md                   # the new directive
└── architecture.rs             # the fields phase
```

**Structure Decision**: one crate, as today. The only new module is `src/fields.rs`, one phase of the pipeline.

## Milestones

1. **Blocks end their variables** (BUG-008): R1, with its regression cases.
2. **Elements taken out of a collection** (BUG-009): R2, with its regression cases.
3. **Remainders and early exits** (IMP-005): R3, with the `expect-no-check` directive.
4. **Ranges of private fields** (IMP-013): R4, with overflow checks removed.
5. **Facts for Clang** (IMP-014): R5, measured.
6. **Performance and docs**:
   - the performance notes, the bench against `dev`, and ADR-0028 and ADR-0029;
   - the architecture pages and the manual tests.

## Complexity Tracking

None.

## Dev Cycle Protocol

### Backlog items and release

BUG-008, BUG-009, IMP-005, IMP-013 and IMP-014, all in release v0.4.0 (`docs/ROADMAP.md`). The evaluation of the stage (ADR-0022) follows this plan, before the release candidate.

### Tests (quality-assurance)

- A regression case per bug: in `fail/` for BUG-008 (each shape of US1), and in `pass/` for BUG-009 (each shape of US2). The cases of `tests/etapa-4/fail/` that refuse a real escape stay unchanged.
- Per proof, a `pass/` case with `expect-no-check` and a near-miss that keeps the check (a `trap/` case).
- The whole suite with the sanitizers on every milestone.
- Manual test: MT-RUN-010 gains a step that reads the generated C of the queue and finds no index check in `push` and `pop`.

### Documentation (architecture-docs, user-docs)

- **Architecture**: `docs/architecture/compiler.md` (the `fields` phase, the end of blocks in `borrow`, the narrowed cautious rule, the new facts of `bounds`) and `runtime.md` (`GRZ_ASSUME`).
- **ADRs**: ADR-0028 and ADR-0029.
- **Performance**: the notes of this plan, with the before and after of each proof, and `specs/performance-path.md` (what stage 4 already removed).
- **Other**: `tests/README.md` (the new directive). No change to the README or the book: the language does not change.

### CI, release and observability (devops-release)

- **Workflows**: no change.
- **Version**: part of v0.4.0 (minor, new release of the stage).
- **Diagnostics**: `grizzly emit-c` shows which checks remain, and `bench/evaluate.py` counts them.

### Security, migration and rollback

- **Main risk**: a wrong proof removes a check that could fail. It is contained by the induction of R4, by the near-miss cases, and by the sanitizers on the whole suite.
- **Assumptions**: they are written only for proven facts.
- **Rollback**: each milestone is one pull request that can be reverted on its own. There is no data migration and there are no secrets.
