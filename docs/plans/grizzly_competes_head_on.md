---
plan_id: grizzly_competes_head_on
project: grizzly
title: Grizzly competes head-on
kind: feature
version: v0.7.0
status: planned
author: LeviGuilherme
created_at: '2026-12-27T00:19:58'
updated_at: '2026-12-27T04:38:28'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- ADJ-017
- IMP-083
milestones:
- name: Message and competitors
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Blood in the suites
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
- name: Gaps recorded
  done: true
  done_at: '2026-12-27'
  by: LeviGuilherme
status_log:
- at: '2026-12-27T00:19:58'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-27T00:19:58'
  by: LeviGuilherme
  status: planned
  note: Plan updated
- at: '2026-12-27T00:20:16'
  by: LeviGuilherme
  note: Milestone 'Gaps recorded' completed
- at: '2026-12-27T00:22:09'
  by: LeviGuilherme
  note: Milestone 'Message and competitors' completed
- at: '2026-12-27T04:38:28'
  by: LeviGuilherme
  note: Milestone 'Blood in the suites' completed
---

Path: full. Work base: `dev`. Target release: v0.7.0 for milestones 1 and 2; FEAT-109 is scheduled in v0.7.0 and the other items of milestone 3 stay unscheduled until the owner decides.

## 1. Goal and decisions

Grizzly stops presenting itself as a language for one niche. It is a general systems programming language that takes on C, C++, Rust, Blood, Rattle and whoever comes next, on speed, size, safety and robustness, with benchmarks that are public, repeatable and honest, including where Grizzly loses today. Firmware stays in the message as one of the territories, not as the reason to exist.

Decisions, each recorded as an ADR:

- **ADR-0049: Grizzly is a general systems language and competes head-on.** The opening sentence everywhere becomes "Grizzly is a C-like systems programming language, as fast and light as C and as safe and robust as Rust.". Systems and service developers stand beside embedded developers as primary users. Alternative refused by the owner: narrowing the message to firmware and the reach of C.
- **ADR-0050: every claim of the message has a public number.** "As fast and light as C" and "as safe as Rust" point to the latest stage evaluation, and the README shows where Grizzly is ahead and where it is behind. Today, at v0.6.0, Grizzly is at or under C's time in 11 of 16 programs and behind in `hailstone` (1.24), `text_parts` (1.58), `modules` (1.15), `list_ops` (1.05) and `loop_runtime` (1.04); executables are 1 to 10 KB larger than C's. Alternative refused: a message with no numbers attached.
- **ADR-0051: Blood joins the performance suite and the safety set**, as C++, Rust and Go did (amends ADR-0014 and ADR-0022). The row is measured when Blood is installed, at a version pinned in the suite, because Blood is pre-alpha and breaks compatibility between versions. Rattle stays out until it can build the suite's programs: it needs a written proof per function and runs on one platform.

## 2. Design

No change to the language or the compiler.

- **Message** (milestone 1): one sentence, repeated word for word in `docs/product/VISION.md`, `README.md`, the book's introduction (`docs/src/introducao.md`, Portuguese, then the three translations through `book.py sync`), `Cargo.toml` (`description`), `AGENTS.md` section 1 and `editors/skill/grizzly/SKILL.md`.
- **Vision** (milestone 1): the Problem section names C++ and Blood next to C, Rust, Go and Rattle, each with what it does well and where Grizzly intends to be better; Target Users puts systems and service developers at the same level as embedded developers; Success Metrics gains "ahead of Blood in the safety set and at least equal in the performance suite"; the README gains a short "How Grizzly compares" section with the table of the latest evaluation and a link to the method.
- **Blood in the suites** (milestone 2): `bench/run.py` gains the row `blood` (`blood build` in release mode, version pinned in one constant, skipped with a note when not installed, Linux and macOS only). Each program gets a `<name>.blood` written as an ordinary Blood programmer would, with the same algorithm and integer widths; a program Blood cannot express is listed as "not written" with the reason, never left out silently. `bench/safety.py` gains a `.blood` version of each defect. `bench/evaluate.py` prints the new column and includes Blood in the weak-point rule ("worse than the best of the other languages").
- **Deliberately not done**: no Blood toolchain in the compiler's CI (the evaluation runs it on demand, as today); no claim about Blood's own benchmarks that the suite does not reproduce.

## 3. Affected surfaces and files

- Milestone 1: `docs/product/VISION.md`, `README.md`, `docs/src/introducao.md`, `docs/po/*.po`, `Cargo.toml`, `AGENTS.md`, `editors/skill/grizzly/SKILL.md`, `docs/adr/0049-*.md`, `docs/adr/0050-*.md`, `.specify/memory/constitution.md` (generated).
- Milestone 2: `bench/run.py`, `bench/safety.py`, `bench/evaluate.py`, their tests, `bench/programs/*/<name>.blood`, `bench/safety/*/<name>.blood`, `bench/README.md`, `docs/architecture/benchmarks.md`, `docs/adr/0051-*.md`.
- Milestone 3: `docs/BACKLOG.md`, `docs/ROADMAP.md`.

No command, file format or public interface of the compiler changes.

## 4. Tests

- Milestone 1: the documentation and README checkers of the protocol, `book.py all`, `check_grammar.py`, `extract_cases.py --check`.
- Milestone 2: unit tests in `bench/test_run.py`, `bench/test_safety.py` and `bench/test_evaluate.py` for the new row (present, absent, wrong version, a program not written); `python3 bench/evaluate.py --quick` on Linux with Blood installed, then a full `--save` run whose report goes in the pull request.
- Acceptance: the sentence is identical in every place; the evaluation report shows a `blood` column in speed, memory, size and safety; no existing test changes.
- Manual tests: none added.

## 5. Documentation

ADRs 0049 to 0051; `docs/architecture/benchmarks.md` and `bench/README.md` describe the Blood row and how its version is pinned; the README section "How Grizzly compares".

## 6. CI, release and observability

No workflow changes. No version impact beyond the release that carries it. The evaluation of v0.7.0 is the first with the Blood column.

## 7. Security, migration and rollback

The Blood toolchain is downloaded only on the machine that runs the evaluation, from its public repository, at the pinned version. Nothing to migrate. Rollback: revert the pull requests; older evaluation reports stay valid because the row is optional.

## 8. Execution steps and milestones

1. **Message and competitors.** Backlog item `ADJ-017`. One pull request with the sentence, the vision, the README, the book and ADRs 0049 and 0050.
2. **Blood in the suites.** Backlog item `IMP-083`. One pull request with the row, the programs, the defects, the tests and ADR-0051, with the evaluation report in its description.
3. **The gaps, as backlog items for the owner to schedule.** Recorded only; each gets its own plan later:
   - `ADJ-018`: decide whether the speed step of v1.0.0 moves from "at most 1.25 times C" towards equality, by bringing part of the range analysis (stage 12) forward. ADR-0017 would change.
   - `ADJ-019`: decide the order of the stage 9 library against what Blood already ships (HTTP, SQL, TLS, JSON, compression), and which pieces come before v1.0.0.
   - `FEAT-109`: tests of tasks that run on a virtual clock with a repeatable schedule, proposed for v0.7.0 next to `--schedules` (FEAT-039).
   - `FEAT-110`: study of services a function names and a test replaces (file system, clock, hardware), to test board logic on the computer. A change to the language, so it starts in the book if accepted.
   - `IMP-084`: limits a test can set and the runner enforces (no heap allocation, a step count).
   - `FEAT-111`: a guide in the book for people who come from C and the other C-like languages, the proof of the short learning curve.
   - `IMP-085`: a public migration of an existing C project, one module at a time, after stage 8, the proof of the easy migration.
   - `FEAT-112`: study of `grizzly port`, a first translation of a C file into Grizzly.
   - `IMP-048` (existing): the public study of agent-written programs also covers Blood and C++.

## 9. The owner's answers at approval

1. The sentence, in the book: "Grizzly é uma linguagem de sistemas com a cara do C, tão rápida e leve quanto C e tão segura e robusta quanto Rust."
2. The README shows the table of the latest evaluation as it is, with the programs where Grizzly is behind.
3. Rattle stays out of the suites for now.
4. Milestones 1 and 2 and FEAT-109 go in v0.7.0; the rest is unscheduled until decided.

After the approval the owner added two claims to the message of milestone 1: a programmer of any C-like language learns Grizzly fast, and a project in C migrates easily. They are in the vision, the book's introduction and ADR-0049; the README claims only the first, because calling C arrives with stage 8.
