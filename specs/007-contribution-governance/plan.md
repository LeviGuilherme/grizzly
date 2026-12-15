# Implementation Plan: Contribution governance

**Branch**: `feat/007-contribution-governance` | **Date**: 2026-12-13 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/007-contribution-governance/spec.md`

## Summary

Every change reaches `dev` and `main` only through a pull request that the owner approves and that passes CI. Two GitHub rulesets, versioned as JSON in `.github/rulesets/`, block direct pushes, force pushes and deletions; a code owners file makes the owner the required reviewer. A new CI workflow, `contribution`, runs a conformance check over the pull request's description and changed files: the declared path of the Dev Cycle Protocol, the spec folder and plan of a full-path change, the backlog item of a short-path change, the ADR of a new compiler module and the contributor agreement sentence. A new test, `tests/architecture.rs`, holds the phase table of ADR 0001 and fails when a compiler module uses a later phase. CONTRIBUTING.md explains it all, and ADR 0013 records the decision so the constitution carries it.

## Technical Context

**Language/Version**: Rust 1.95 (the architecture test, std only, ADR 0002); Python 3.12 (the conformance check, standard library only, like the other scripts in `docs/tools/`); GitHub ruleset JSON.

**Primary Dependencies**: None added.

**Storage**: N/A.

**Testing**: `cargo test` runs `tests/architecture.rs`; `python -m unittest docs/tools/test_check_contribution.py` runs the check's own tests in the `contribution` workflow; the rulesets are verified by a manual test.

**Target Platform**: GitHub (Actions on `ubuntu-latest`, rulesets on the repository).

**Project Type**: Repository process for a compiler.

**Performance Goals**: The conformance check finishes in under one minute (SC-005): it reads the event and one `git diff`.

**Constraints**: The check must be safe for pull requests from forks: it runs on `pull_request` (read-only token, no secrets), never on `pull_request_target`, like the CI that already builds the pull request's code.

**Scale/Scope**: 2 rulesets, 1 code owners file, 1 template, 1 workflow, 1 script with its tests, 1 Rust test, CONTRIBUTING.md, ADR 0013, 1 manual test.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Result |
| --- | --- | --- |
| I. Design | The check is one script with pure rule functions (input: path, body, files, author association; output: failures) and a thin edge that reads the event and runs `git diff`. | Pass |
| II. Simplicity First | No framework, no new dependency, no configuration file: the rules are a short list in the script; the phase table is a constant in the test. | Pass |
| III. Pipeline | The architecture test enforces the style: a module uses only its own or earlier phases; the driver is the orchestrator. | Pass |
| IV. Development Cycle | Evidence: unit tests for every rule, the architecture test in `cargo test`, a manual test for the rulesets. Docs edited in place (CONTRIBUTING.md, compiler page), ADR 0013 for the decision. The owner applies the rulesets; nothing is done for the owner. | Pass |
| Constraints (TECH_SPEC) | No dependency in the compiler; the CLA stays as it is. | Pass |

Post-design re-check: unchanged, Pass.

## Project Structure

### Documentation (this feature)

```text
specs/007-contribution-governance/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── pull-request-description.md
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
.github/
├── CODEOWNERS                              # * @LeviGuilherme
├── pull_request_template.md                # path, backlog item, checklist, agreement
├── rulesets/
│   ├── history.json                        # no force push, no deletion, no bypass
│   └── reviewed-pull-requests.json         # PR, code owner approval, CI, admin bypass in PR only
└── workflows/
    └── contribution.yml                    # job "conformance"
docs/
├── adr/0013-contributions-through-reviewed-pull-requests-and-the-protocol.md
├── architecture/compiler.md                # names the architecture test
└── tools/
    ├── check_contribution.py               # the conformance check
    └── test_check_contribution.py          # its unit tests
tests/
├── architecture.rs                         # phase table of ADR 0001
└── MANUAL_TESTS.md                         # MT-GOV-001: the rulesets are applied
CONTRIBUTING.md                             # the process
```

**Structure Decision**: Repository files only; the compiler's code does not change. The check lives with the other Python tools in `docs/tools/`; the architecture test lives with the other Rust tests in `tests/`.

## Complexity Tracking

None.

## Dev Cycle Protocol

### Backlog items and release

IMP-003 "Contribution governance" (captured with this plan). It changes no shipped artifact, so it is not tied to a language release; it lands in `dev` and goes to `main` with the next release.

### Tests (quality-assurance)

- `docs/tools/test_check_contribution.py`: one test per rule and per path (full with and without spec folder or plan, short with and without backlog item, release, missing path, an open clarification marker left, new `src/` file with and without ADR, first-time contributor with and without the sentence, documentation-only change).
- `tests/architecture.rs`: the current tree passes; the test's own helper is checked on a later-phase import and on a module with no phase.
- Manual test MT-GOV-001: with the rulesets applied, a direct push and a force push to `dev` are refused, and a pull request without approval cannot be merged.
- Acceptance criteria: the spec's acceptance scenarios; the conformance check passes on this feature's own pull request.

### Documentation (architecture-docs, user-docs)

- ADR 0013: contributions through reviewed pull requests and the protocol (alternatives: classic branch protection, DCO instead of the CLA check, no automated check).
- `docs/architecture/compiler.md`: a line saying the phase rule is enforced by `tests/architecture.rs` and that a new module needs its phase there and an ADR or this page.
- CONTRIBUTING.md rewritten in place: paths, installing the protocol and Spec Kit, template, checks, review, agreement, and a maintainers section on applying the rulesets and the fork setting.
- README: one line pointing to CONTRIBUTING.md if not already there.
- The constitution is regenerated after ADR 0013.

### CI, release and observability (devops-release)

- New workflow `contribution.yml` on `pull_request` (`opened`, `edited`, `synchronize`, `reopened`) into `dev` and `main`; job `conformance`, `contents: read`. Editing the description runs it again.
- The `conformance` job joins the required checks in `reviewed-pull-requests.json`.
- No version impact: no compiler, runtime or installer change.
- Diagnostics: each failure prints what is missing and the fix as a GitHub error annotation and in the job summary.

### Security, migration and rollback

- The check never runs on `pull_request_target` and receives no secrets. A pull request that changes the check itself (`docs/tools/check_contribution.py`, the workflow or the rulesets) is visible in the diff and is approved by the code owner like any other change.
- Forks: CI waits for the owner's approval (repository setting, documented).
- Rollback: disable a ruleset in the settings (it stays versioned), or revert the pull request; nothing is migrated.
