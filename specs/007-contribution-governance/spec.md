# Feature Specification: Contribution governance

**Feature Branch**: `feat/007-contribution-governance`

**Created**: 2026-12-13

**Status**: Implemented

**Input**: The owner wants contributions that never reach `dev` or `main` without the owner's approval (or a review team's, later), an audit before anything is included, protection against force pushes on `dev` and `main`, and every contribution made with the Dev Cycle Protocol and Spec Kit, so the documentation stays uniform and the architecture of the project (ADR 0001) is preserved.

## Clarifications

### Session 2026-12-13

The owner agreed with the approach. The other points are defaults, confirmed or changed at plan approval:

- Q1. The protection lives in two GitHub rulesets on `dev` and `main`: one that blocks force pushes and deletions with no exception for anyone, and one that requires a pull request, one approval from a code owner, a new approval after every push, resolved conversations and the CI jobs. Repository admins may bypass the second one only inside a pull request, because GitHub does not let a person approve their own pull request; nobody may bypass the first one. → FR-001, FR-002, FR-003
- Q2. The rulesets are kept in the repository as JSON, so a change to them is reviewed like code; they are applied by the owner in the repository settings (import), because changing settings needs the owner's account. → FR-004
- Q3. The code owner of every path is the owner; a review team replaces or joins the owner by editing one file. → FR-005
- Q4. Every pull request declares its path of the protocol in its description: `full` (feature, refactor, anything that changes an interface, CI or several modules) or `short` (a small fix, documentation, tests). A full-path pull request that changes the compiler, the runtime or the tools must bring a Spec Kit folder (`specs/NNN-slug/` with `spec.md`, `plan.md` and `tasks.md`) and a plan in `docs/plans/`. A short-path pull request names the backlog item it closes. → FR-007, FR-008
- Q5. A pull request that adds a module to the compiler must also change an ADR or the compiler's architecture page, so a new piece of the pipeline is always a recorded decision. → FR-009
- Q6. The dependencies between the compiler's modules are checked by an automated test: a module may use only modules of its own phase or of an earlier phase (ADR 0001). → FR-010
- Q7. Pull requests from forks run CI only after the owner allows it (a repository setting, documented with the rulesets). → FR-006
- Q8. The contributor agreement and its sentence in the first pull request stay as they are, and the conformance check also verifies the sentence for first-time contributors. → FR-008

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Nothing reaches dev or main without the owner (Priority: P1)

**Why this priority**: It is the base of the audit: without it every other check can be skipped by pushing directly.

**Independent Test**: With the rulesets applied, a direct push to `dev`, a force push to `main` and the deletion of `dev` are refused, and a pull request into `dev` cannot be merged until the owner approves it and CI passes.

**Acceptance Scenarios**:

1. **Given** the rulesets applied, **When** anyone with write access pushes a commit directly to `dev` or `main`, **Then** GitHub refuses the push.
2. **Given** the rulesets applied, **When** anyone, the owner included, force pushes to or deletes `dev` or `main`, **Then** GitHub refuses it.
3. **Given** a pull request from a contributor, **When** CI passes but the owner has not approved, **Then** the merge button stays blocked.
4. **Given** an approved pull request, **When** the contributor pushes a new commit, **Then** the approval is dismissed and a new one is needed.

---

### User Story 2 - A contributor follows the same documentation standard (Priority: P1)

**Why this priority**: The owner wants the repository to stay uniform: every feature has its spec, plan and decisions in the same place and shape.

**Independent Test**: A pull request that changes `src/` on the full path without a spec folder fails CI with a message that says what is missing and how to produce it.

**Acceptance Scenarios**:

1. **Given** a pull request that changes `src/` and declares the full path, **When** it has no new or changed `specs/NNN-slug/` folder with `spec.md`, `plan.md` and `tasks.md`, or no plan in `docs/plans/`, **Then** the conformance check fails and names the missing files.
2. **Given** a pull request that declares the short path, **When** its description names no backlog item, **Then** the check fails.
3. **Given** a pull request with no path declared, **When** CI runs, **Then** the check fails and points to the pull request template.
4. **Given** a pull request that only changes documentation, **When** it declares the short path with a backlog item, **Then** the check passes.
5. **Given** a pull request whose spec folder still has an open clarification marker of Spec Kit, **When** CI runs, **Then** the check fails.

---

### User Story 3 - The architecture is preserved (Priority: P2)

**Why this priority**: A pipeline whose phases call later phases loses the parallel and incremental compilation the design promises.

**Independent Test**: Adding `use crate::emit` to `src/parser.rs` makes `cargo test` fail with a message that names the two modules and ADR 0001.

**Acceptance Scenarios**:

1. **Given** a module of an earlier phase, **When** it starts using a module of a later phase, **Then** the architecture test fails and names both modules and their phases.
2. **Given** a new file in `src/`, **When** it is not assigned to a phase in the test, **Then** the test fails and asks for its phase.
3. **Given** a pull request that adds a file in `src/`, **When** it changes no ADR and not the compiler's architecture page, **Then** the conformance check fails.

---

### User Story 4 - A contributor knows how to contribute (Priority: P2)

**Why this priority**: The rules only work when a newcomer can find and follow them without asking.

**Independent Test**: Following CONTRIBUTING.md alone, a newcomer installs the protocol, opens a pull request with the template filled in and passes the conformance check.

**Acceptance Scenarios**:

1. **Given** CONTRIBUTING.md, **When** a newcomer reads it, **Then** it explains the two paths, how to install the Dev Cycle Protocol and Spec Kit, the review by the owner, the contributor agreement and what the checks verify.
2. **Given** a new pull request, **When** it is opened on GitHub, **Then** its description starts from the template with the path, the backlog item, the documentation checklist and the agreement sentence.

### Edge Cases

- The owner's own pull requests: they pass through the same checks; the owner may merge without a second approval only through the pull request (admin bypass in pull request mode).
- A pull request from a fork: CI runs only after the owner allows it; the conformance check reads only the pull request's description and file list, and runs no code from the fork with write permissions.
- The release pull request from `dev` to `main`: it carries many features already reviewed; it declares the `release` path, which needs no spec folder.
- Automated commits from the book workflow on a pull request branch: they dismiss no approval of a human, because the ruleset only asks that the last push be approved by someone other than its author.
- A pull request that changes only the spec of a feature (Phase 1 and 2 work): it is a full-path pull request whose spec folder is present, so it passes.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `dev` and `main` MUST refuse force pushes and deletion for everyone.
- **FR-002**: `dev` and `main` MUST accept changes only through a pull request with one approval from a code owner, dismissed by a new push, with resolved conversations.
- **FR-003**: A pull request into `dev` or `main` MUST pass the CI jobs `lint`, `editors`, the four `test` jobs and the conformance check before it can be merged.
- **FR-004**: The rulesets MUST be versioned in the repository as importable JSON, with the steps to apply them and to check they are applied.
- **FR-005**: A code owners file MUST name the owner as reviewer of every path.
- **FR-006**: The documentation of the rulesets MUST include the repository setting that holds CI of pull requests from forks until the owner allows it.
- **FR-007**: A pull request template MUST ask for the path (`full`, `short` or `release`), the backlog item, the spec folder, the plan, the ADRs, the tests and documentation updated, and the agreement sentence for a first contribution.
- **FR-008**: A conformance check in CI MUST fail a pull request that: declares no path; on the full path changes `src/`, `installer/`, `editors/` or `install.sh` without a spec folder with `spec.md`, `plan.md` and `tasks.md` and a plan in `docs/plans/`; has a spec with an open clarification marker of Spec Kit; on the short path names no backlog item; or comes from a first-time contributor without the agreement sentence. Each failure MUST say what is missing and how to fix it.
- **FR-009**: The conformance check MUST fail a pull request that adds a file in `src/` without changing a file in `docs/adr/` or `docs/architecture/compiler.md`.
- **FR-010**: An automated test MUST fail when a compiler module uses a module of a later phase or a module with no phase assigned, naming the modules and ADR 0001.
- **FR-011**: CONTRIBUTING.md MUST explain the process: issue first for large changes, the two paths of the protocol, installing the protocol and Spec Kit, the template, the checks, the review and the agreement.
- **FR-012**: The rules MUST be recorded as an ADR, so the constitution carries them to every future plan.

### Key Entities

- **Ruleset**: a set of GitHub rules on branches `dev` and `main`, with who may bypass it and how.
- **Path declaration**: the line in the pull request description that says `full`, `short` or `release`.
- **Phase table**: the assignment of each compiler module to a phase of the pipeline.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% of the direct pushes, force pushes and deletions on `dev` and `main` are refused once the rulesets are applied.
- **SC-002**: 0 pull requests are merged into `dev` or `main` without an approval of a code owner.
- **SC-003**: Every full-path pull request merged after this feature has its spec folder and plan.
- **SC-004**: A newcomer who follows CONTRIBUTING.md passes the conformance check on the first attempt in a dry run of the manual test.
- **SC-005**: The conformance check finishes in under one minute.

## Assumptions

- The repository stays public and personal (owned by one account); a review team, when it exists, is added in the code owners file and in the ruleset's reviewers.
- The owner applies the rulesets and the fork setting in GitHub's settings: changing settings is the owner's action.
- The contributor agreement text does not change in this feature.
- The check reads the pull request's description and changed files only; it does not judge the quality of the documentation, which stays the owner's review.
