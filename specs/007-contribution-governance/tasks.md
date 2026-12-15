# Tasks: Contribution governance

**Input**: `specs/007-contribution-governance/spec.md` and `plan.md`

## Phase 1: Protection

- [X] T001 [US1] `.github/rulesets/history.json` and `reviewed-pull-requests.json`, with `conformance` among the required checks (FR-001 to FR-004)
- [X] T002 [US1] `.github/CODEOWNERS` naming the owner for every path (FR-005)

## Phase 2: Conformance check

- [X] T003 [US2] `docs/tools/test_check_contribution.py`: one test per rule of `contracts/pull-request-description.md` (FR-008, FR-009)
- [X] T004 [US2] `docs/tools/check_contribution.py`: pure rules plus the edge that reads the event and `git diff` (FR-008, FR-009, SC-005)
- [X] T005 [US2] `.github/workflows/contribution.yml`, job `conformance`, on `pull_request` into `dev` and `main` (FR-003, FR-008)
- [X] T006 [US4] `.github/pull_request_template.md` (FR-007)

## Phase 3: Architecture

- [X] T007 [US3] `tests/architecture.rs` with the phase table of ADR 0001 (FR-010)

## Phase 4: Documentation

- [X] T008 [US4] CONTRIBUTING.md: process, protocol and Spec Kit install, checks, review, agreement, maintainers section with the rulesets and the fork setting (FR-006, FR-011)
- [X] T009 ADR 0013, `docs/architecture/compiler.md`, README pointer, MT-GOV-001, regenerate the constitution (FR-012)

## Dependencies

T003 before T004; T004 before T005; T001 lists the job of T005.
