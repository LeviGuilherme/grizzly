# Research: Contribution governance

## Rulesets instead of classic branch protection

- **Decision**: Two repository rulesets on `refs/heads/dev` and `refs/heads/main`.
- **Rationale**: Rulesets can be exported and imported as JSON, so they are versioned and reviewed like code; several rulesets combine, which lets the force-push rule have no bypass at all while the review rule lets an admin merge inside a pull request.
- **Alternatives considered**: Classic branch protection (one rule per branch, no import, an admin exemption that covers every rule at once).

## The owner's own pull requests

- **Decision**: The repository admin role may bypass the review ruleset in `pull_request` mode only.
- **Rationale**: GitHub never counts an author's approval of their own pull request; while the owner is the only reviewer, a required approval would block every pull request of the owner. Pull-request mode still refuses direct pushes.
- **Alternatives considered**: A second account to approve (artificial), no required approval (lets anyone with write access merge).

## Where the conformance check reads its input

- **Decision**: The pull request event (description, base and head SHAs, author association) and `git diff --name-status base...head`.
- **Rationale**: No API call and no token beyond the read-only default; works the same for forks.
- **Alternatives considered**: A GitHub App or `pull_request_target` with the API (needs write tokens near untrusted code).

## Declaring the path

- **Decision**: A line `Path: full`, `Path: short` or `Path: release` in the description, prefilled by the template.
- **Rationale**: The path is the protocol's own choice (full or short) and decides which documentation is required; labels would need write access to set.
- **Alternatives considered**: Inferring the path from the files (a small fix in `src/` and a feature look the same), labels.

## First-time contributors

- **Decision**: The agreement sentence is required when the event's `author_association` is `FIRST_TIME_CONTRIBUTOR`, `FIRST_TIMER` or `NONE`.
- **Rationale**: Those are GitHub's values for authors with no merged commit in the repository.

## Architecture test

- **Decision**: A Rust integration test reads `src/*.rs`, collects `crate::<module>` and `grizzly::<module>` references, and compares each with a constant phase table.
- **Rationale**: Runs in the existing `cargo test` on every system, no dependency (ADR 0002).
- **Alternatives considered**: An `xtask` crate (a second crate for one check), clippy configuration (cannot express layers).
