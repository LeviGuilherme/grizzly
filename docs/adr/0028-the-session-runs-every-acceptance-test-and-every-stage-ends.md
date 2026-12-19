---
id: 28
title: The session runs every acceptance test and every stage ends with a cumulative integration round
status: accepted
date: '2026-12-19'
version: v0.4.0
subsystems: [acceptance, repository]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0028: The session runs every acceptance test and every stage ends with a cumulative integration round

## Context

The protocol hands the acceptance of a release candidate to the owner: the owner installs the candidate and marks each test of `tests/MANUAL_TESTS.md` Pass, Fail or Blocked. The suite has 24 tests, on Windows, macOS, Linux and the Unix shells of Windows. The owner has one Windows machine, no Mac, an ESP32-S3 and no Arduino Uno, so part of the suite could never be run by hand, the rest grew slower with every stage, and a result marked by hand can be wrong.

Each stage is also checked alone: its acceptance cases, the programs of the book, the manual tests and the evaluation of ADR-0022. Nothing runs what all the stages delivered together, the way a reader who installs the release and follows the book would, and nothing attacks the guarantees of the language beyond the cases written for them.

## Decision

- The owner runs no test by hand. The session that prepares a release candidate runs every test of `tests/MANUAL_TESTS.md` itself and marks the result of the run, with the evidence in `Notes` (the command and its output, the workflow run, a screenshot).
- A test runs where it can run: in the session's sandbox (Linux), on a hosted runner of GitHub for Windows, macOS and Linux through a workflow started on demand, or in a simulator (QEMU) for the boards. That workflow never runs on a pull request. The Windows wizard is run in its silent mode and its pages are captured as screenshots attached to the report. A real board is used only when the owner offers it, connected to the owner's machine and driven by the session.
- A test the session cannot run anywhere is marked `Blocked` with the reason and becomes a backlog item to make it runnable. It is never handed to the owner.
- A test that a program can decide moves out of `tests/MANUAL_TESTS.md` into the acceptance suite, CI or the on-demand workflow, and is removed from the file. The file shrinks to what still needs judgment.
- Every roadmap stage ends with an integration round, after its last milestone and next to the evaluation of ADR-0022, before its release candidate. The round covers the book from Chapter 1 to the last chapter the stage delivers, never only the new chapters, on five fronts, each from the stage that brings it:
  1. one program in the repository that uses what every stage delivered together, and grows with each stage;
  2. a clean installation from the public installers on the three systems, then the book followed as a reader, in Portuguese (the three translations at v1.0.0);
  3. an attack on the guarantees: fuzzing of the compiler (it never crashes and never emits C that Clang refuses) and of the generated programs under the sanitizers, for a time budget written in the report;
  4. the boards in QEMU and a long-running service under load (from the stages of tasks and hardware);
  5. the tools and publishing, end to end (formatter, debugger and editor now; packages, language server, `doc` and `fix` from their stage).
- Every defect the round finds is recorded in the backlog as a bug, gets a case in the acceptance suite that fails before the fix, and is fixed before the next stage starts. The round is run again after the fixes, and the cycle repeats until a round finds nothing. Its report is kept with the stage and is what the owner reads at the acceptance gate.
- The first round covers everything delivered so far and runs at the end of the stage in progress when this decision was taken (v0.4.0).
- The owner's gates do not change: plan approval, the acceptance of the candidate, now decided from the reports, and the release.

## Alternatives Considered

- **Keep the manual run by the owner**: slow, open to mistakes, and impossible for macOS and the Arduino Uno with the machines the owner has.
- **Run everything on every pull request**: an installation on three systems, fuzzing and the simulators would add tens of minutes to each pull request.
- **Only the session's sandbox**: it is Linux; the Windows wizard and the macOS installer would stay untested.
- **A single general test at v1.0.0**: a defect of integration from an early stage would be found many stages later, when it costs the most to fix.
- **A round that covers only the stage's new chapters**: misses what a new stage breaks in an old one.
- **Real boards in every round**: the owner has only one of the two, and a simulator runs in a workflow without anyone present.

## Consequences

The owner's time at a candidate goes to reading two reports. macOS and the Arduino Uno are covered for the first time. The look of the Windows wizard is no longer seen by a person in every release: the screenshots in the report stand for it. A simulator does not reproduce real time or a physical peripheral, so a defect of that kind can pass until a real board is used. Each round takes longer than the one before, and fuzzing has no natural end, so the budget of each round is a number in its report. The on-demand workflow, the integration program, the fuzzing and the simulators are backlog items; until the workflow exists, the session runs each test with what it already has (its sandbox, the `installer` and `release` workflows, the owner's machine through the session) and marks the rest `Blocked`. The decision holds while every run in `tests/MANUAL_TESTS.md` carries its evidence and every stage has its integration report.
