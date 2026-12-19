---
plan_id: grizzly_candidate_tests_and_the_integration_round
project: grizzly
title: Candidate tests and the integration round
kind: feature
version: v0.4.0
status: completed
author: LeviGuilherme
created_at: '2026-12-19T03:54:47'
updated_at: '2026-12-19T06:23:13'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-042
- IMP-043
spec_dir: specs/017-candidate-tests-and-integration-round
milestones:
- name: The candidate workflow
  done: true
  done_at: '2026-12-19'
  by: LeviGuilherme
- name: The manual file shrinks
  done: true
  done_at: '2026-12-19'
  by: LeviGuilherme
- name: The round and the integration program
  done: true
  done_at: '2026-12-19'
  by: LeviGuilherme
- name: The first round of v0.4.0
  done: true
  done_at: '2026-12-19'
  by: LeviGuilherme
status_log:
- at: '2026-12-19T03:54:47'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-19T03:55:02'
  by: LeviGuilherme
  status: active
  note: Plan updated
- at: '2026-12-19T06:23:12'
  by: LeviGuilherme
  note: Milestone 'The candidate workflow' completed
- at: '2026-12-19T06:23:12'
  by: LeviGuilherme
  note: Milestone 'The manual file shrinks' completed
- at: '2026-12-19T06:23:13'
  by: LeviGuilherme
  note: Milestone 'The round and the integration program' completed
- at: '2026-12-19T06:23:13'
  by: LeviGuilherme
  note: Milestone 'The first round of v0.4.0' completed
- at: '2026-12-19T06:23:13'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Candidate tests and the integration round

## Goal and decisions

The last plan of stage 4, release v0.4.0, as the owner decided on 2026-12-19: ADR-0030 takes the manual tests away from the owner and ends every stage with a cumulative integration round, and the v0.4.0 candidate waits for both pieces.

- **IMP-042**: `candidate.yml`, a workflow started only on demand, with a candidate's tag or with a commit. It installs the candidate on clean hosted runners of Windows, macOS and Linux with the public installers (the `setup.exe` silent and through its wizard with a screenshot per page, the one-line installer on macOS, on a Linux without GCC, in Git Bash and MSYS2), checks the release archives, runs the book's programs, the command-line checks and the debugger with the installed compiler on the three systems, checks the `.vsix` and the rules of `dev` and `main`, and ends with one report. The 21 tests it covers leave `tests/MANUAL_TESTS.md`; the performance tests stay (they need a quiet machine), and the Mac without the command line tools leaves too if the runner can run it.
- **IMP-043**: `tests/integration/round.py`, one command that runs the round and writes a numbered report: the integration program (`inventory`, a service in four modules using every stage up to v0.4.0, also a suite case), the clean installation and the book as a reader through `candidate.yml` on the commit under test, and the tools end to end. Fuzzing (IMP-044), the long-running service and the boards (IMP-045) are listed as not covered yet. The first round runs now and is repeated, with a bug and a failing case per defect, until it finds nothing.

The language, the book and the compiler's behaviour do not change; the acceptance suite only learns to test an installed compiler (`GRIZZLY_BIN`). No new ADR: ADR-0030 is the decision.

## Detail

The specification, plan and tasks are in `specs/017-candidate-tests-and-integration-round/`.

## Plan approval

Approved by the owner on 2026-12-19, with BUG-012 and BUG-014 moved into v0.4.0 to be fixed before its candidate. Gate 3 still reports `installer/toolchain/llvm.env` as a tracked credential file because of its extension; it holds only the pinned LLVM version and SHA-256 sums, as the owner already accepted in the plan of the proofs and references.
