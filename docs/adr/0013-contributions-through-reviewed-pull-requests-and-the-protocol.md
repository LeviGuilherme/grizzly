---
id: 13
title: Contributions go through reviewed pull requests and the Dev Cycle Protocol
status: accepted
date: '2026-12-13'
version: null
subsystems: [compiler, repository]
supersedes: []
superseded_by: []
amends: []
amended_by: [55]
---

# ADR-0013: Contributions go through reviewed pull requests and the Dev Cycle Protocol

## Context

Grizzly is open to contributions. Until now `dev` and `main` had no protection: anyone with write access could push to them directly or rewrite their history, and nothing checked that a change came with the documentation the project keeps for every feature (spec, plan, decisions) or that it kept the pipeline of ADR 0001. The owner wants to audit every change before it is included, keep the documentation uniform and preserve the architecture (`specs/007-contribution-governance`).

## Decision

- `dev` and `main` are protected by two repository rulesets, versioned in `.github/rulesets/`: one refuses force pushes and deletions for everyone; the other accepts changes only through a pull request with one approval of a code owner (`.github/CODEOWNERS`), dismissed by a new push, with resolved conversations and the CI jobs and the `conformance` check green. Repository admins may bypass the second one only inside a pull request, because GitHub does not count an author's own approval.
- Pull requests from forks run CI only after the owner allows it.
- Every pull request follows the Dev Cycle Protocol and declares its path (`full`, `short` or `release`). The `Contribution` workflow runs `docs/tools/check_contribution.py`, which requires the spec folder and plan of a full-path change to the code, a backlog item on the short path, an ADR or the compiler page for a new file in `src/`, and the contributor agreement sentence on a first contribution.
- `tests/architecture.rs` holds the phase table of the compiler and fails when a module uses a later phase or has no phase.
- The checks cover what is mechanical; the owner's review remains the audit of quality.

## Alternatives Considered

- **Classic branch protection**: one rule per branch, no export or import, and an admin exemption that covers every rule at once, force pushes included.
- **A Developer Certificate of Origin instead of the agreement check**: lighter for contributors, but it does not grant the relicensing the project's agreement grants.
- **Review only, no automated check**: every missing spec or plan would be found by hand, late, and inconsistently.
- **An `xtask` crate for the architecture check**: a second crate for one check, where an integration test runs in the existing `cargo test`.

## Consequences

Nothing reaches `dev` or `main` without the owner. A contributor needs the Dev Cycle Protocol and Spec Kit installed to produce a full-path change; CONTRIBUTING.md explains how. A new module of the compiler is always a recorded decision. Changing the rules means changing the ruleset files and applying them again in the repository settings.
