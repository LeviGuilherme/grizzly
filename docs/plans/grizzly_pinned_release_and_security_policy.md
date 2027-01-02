---
plan_id: grizzly_pinned_release_and_security_policy
project: grizzly
title: The release runs pinned actions, and a flaw has a private way to be reported
kind: feature
version: v0.8.0
status: completed
author: LeviGuilherme
created_at: '2027-01-02T01:45:03'
updated_at: '2027-01-02T01:45:04'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-131
- ADJ-037
milestones:
- name: A
  done: true
  done_at: '2027-01-02'
  by: LeviGuilherme
- name: B
  done: true
  done_at: '2027-01-02'
  by: LeviGuilherme
status_log:
- at: '2027-01-02T01:45:03'
  by: LeviGuilherme
  status: in_progress
  note: Plan created
- at: '2027-01-02T01:45:04'
  by: LeviGuilherme
  note: Milestone 'A' completed
- at: '2027-01-02T01:45:04'
  by: LeviGuilherme
  note: Milestone 'B' completed
- at: '2027-01-02T01:45:04'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# The release runs pinned actions, and a flaw has a private way to be reported

Stage 8 (v0.8.0). Backlog: IMP-131 (high), ADJ-037 (high). Branch: `chore/pinned-release-and-security-policy`.

## Goal

What builds and publishes a release runs only code named by commit, with the least access, and who finds a flaw can tell the owner in private.

## Decisions

1. **Pinned by full commit, with the version in a comment**, in `release.yml`, `package.yml` and `tag-on-merge.yml`, and in `board-toolchains.yml` and `bench.yml`, which the release calls. The other workflows are IMP-133, in v0.9.0. `dtolnay/rust-toolchain` is pinned with `toolchain: stable` written, so the compiler stays the stable one and only the action stops moving.
2. **`release.yml` reads by default and only the job `publish` writes.** `tag-on-merge.yml` keeps the write access that creating the tag and calling the release need, and stops passing `secrets: inherit` if no called workflow reads a secret.
3. **A check in CI** (`docs/tools` or a step of the lint) refuses an action without a commit in these five files.
4. **Dependabot sends alerts and opens no pull request.** Its pull requests would bring branches and commits signed by a tool, which ADR-0054 and the branch rules refuse. The pins are updated once per stage, before the evaluation, and that step is written in `docs/architecture/distribution.md`.
5. **`SECURITY.md`**, short: which versions get fixes (the last release), how to report in private (the form of GitHub), what to send, and when to expect an answer (proposed: first answer in 7 days). `CONTRIBUTING.md` and the README point to it.
6. **Settings of the repository**: private vulnerability reporting and Dependabot alerts on. Done through the API when the access allows it; otherwise the owner gets the link of each switch.

## Tests

`actionlint` on the changed files; the check of decision 3 with a file that fails; the Candidate workflow started by hand on the branch, which goes through `package.yml` and the toolchains without publishing. `publish` runs for the first time in the candidate of v0.8.0, and its release is verified there.

## Release, security, rollback

No change to the compiler. Rollback is reverting the pull request.

## Milestones

- A: the pins, the access and the check.
- B: `SECURITY.md`, the links and the settings.
