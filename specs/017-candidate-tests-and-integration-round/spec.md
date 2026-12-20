# Feature Specification: The candidate's tests on demand and the integration round of a stage

**Feature Branch**: `feat/017-candidate-tests-and-integration-round`

**Created**: 2026-12-19

**Status**: Draft

**Input**: Backlog items IMP-042 and IMP-043 (release v0.4.0), from ADR-0030. The owner runs no test by hand: the session that prepares a release candidate runs every test of `tests/MANUAL_TESTS.md`, and every stage ends with a cumulative integration round from Chapter 1. IMP-042 is a workflow started on demand that installs a candidate on clean hosted runners of Windows, macOS and Linux with the public installers and runs every test of the manual file a program can decide; those tests leave the file. IMP-043 is one command that runs the round and writes its report, an integration program that uses what every stage delivered together, and the first round, from Chapter 1 to v0.4.0, repeated with its fixes until it finds nothing. The owner decided (2026-12-19) that both go into v0.4.0, before its candidate.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A candidate is tested on the three systems without anyone at a machine (Priority: P1)

The session that prepares a release candidate starts one workflow with the candidate's tag. The workflow installs the published candidate on clean hosted runners of Windows, macOS and Linux with the same installers and commands a user would use, runs every check the manual file used to describe, and ends with one report that names each test, the system, Pass or Fail and its evidence. The session copies the result into the candidate's run.

**Why this priority**: it is what lets the owner stop running tests by hand; macOS is covered for the first time.

**Independent Test**: starting the workflow for the published `v0.3.0` produces a report with a row for every test it covers on every system, and every row is Pass.

**Acceptance Scenarios**:

1. **Given** a published candidate tag, **When** the workflow is started with it, **Then** it downloads only the candidate's public assets (installers, archives, `SHA256SUMS`, the `.vsix`) and never builds the compiler itself.
2. **Given** a pull request or a push, **When** CI runs, **Then** this workflow does not run.
3. **Given** a check that fails on one system, **When** the workflow ends, **Then** the other systems and checks still run, the report marks that row Fail with the output that shows why, and the run fails.
4. **Given** a commit instead of a tag (the integration round, before a candidate exists), **When** the workflow is started with it, **Then** it packages the release from that commit exactly as the release workflow does and runs the same checks against that package.

---

### User Story 2 - The Windows wizard is seen without a person (Priority: P1)

The interactive Windows wizard is driven page by page in Portuguese, on a runner with and without a C compiler, including the finish page that offers Clang, and each page is captured as a screenshot attached to the run.

**Why this priority**: the wizard's look and its finish page are the part of the Windows tests that silent mode cannot reach; ADR-0030 replaces the person who looked at it with the screenshots.

**Independent Test**: the run of User Story 1 holds an artifact with one image per page of the wizard (welcome, license, user or all users, folder, tasks, progress, finish), in Portuguese, for the round with a compiler and the round without one.

**Acceptance Scenarios**:

1. **Given** a runner without a C compiler on the `PATH`, **When** the wizard is driven with "Compilador C Clang" unchecked, **Then** the finish page shows the box to download Clang, the wizard downloads it after **Concluir**, and a program then builds and runs.
2. **Given** a page that does not appear or a button that cannot be pressed, **When** the driver waits for it, **Then** it fails after a bounded time with a screenshot of what the screen showed.

---

### User Story 3 - The manual file keeps only what needs judgment (Priority: P1)

Each test the workflow covers leaves `tests/MANUAL_TESTS.md`; the file keeps only the tests a program cannot decide, each still run by the session.

**Why this priority**: ADR-0030 says the file shrinks to what still needs judgment; a test in two places drifts.

**Independent Test**: every test removed from the file is named in the workflow's report, and `manual_tests validate` passes on what is left.

**Acceptance Scenarios**:

1. **Given** the 24 tests of the file today, **When** this feature is merged, **Then** each one is either in the file or named by the workflow's report or the integration round, never in both and never in neither.
2. **Given** a test that cannot run on a hosted runner, **When** the feature is merged, **Then** it stays in the file with the reason, and a backlog item makes it runnable.

---

### User Story 4 - One command runs the integration round and writes its report (Priority: P1)

At the end of a stage, after its last milestone and next to the evaluation, the session runs one command with the stage's version. The command runs every front of the round the stage supports, from Chapter 1 to the last chapter the stage delivers, and writes one report: what ran, on which systems, with what evidence, and every defect found with its backlog id.

**Why this priority**: the round is what checks the stages together, the way a reader would use them; its report is what the owner reads at the acceptance gate.

**Independent Test**: `python3 tests/integration/round.py --save v0.4.0` writes `tests/integration/results/v0.4.0-round-1.md` and `.json` with one section per front and exits 0 when the round found nothing.

**Acceptance Scenarios**:

1. **Given** the fronts of ADR-0030, **When** the round runs at v0.4.0, **Then** the report has the integration program, the clean installation and the book as a reader, and the tools end to end; fuzzing, the boards and the long-running service are listed under "Not covered yet" with the release that brings each one (IMP-044 in v0.5.0, the service in v0.7.0, IMP-045 in v0.8.0).
2. **Given** the round's clean installation, **When** it runs, **Then** it starts the workflow of User Story 1 on the commit under test, waits for it and folds its report into the round's report.
3. **Given** a defect, **When** the round ends, **Then** it exits 1 and the report lists the defect with the command and output that show it.
4. **Given** a second run after fixes, **When** it is saved, **Then** it is written as the next numbered round and the earlier reports are kept.

---

### User Story 5 - One program uses every stage together (Priority: P1)

The repository holds one integration program that uses what every stage delivered, together, the way a real program would, and grows with each stage. At v0.4.0 it is a small inventory service of several modules: it reads commands from standard input, keeps its records in the standard collections with explicit allocators, uses generic types and interfaces, enums with data and exhaustive `switch`, error unions with `try`, slices, references and single ownership, checked arithmetic and contracts, and has `@test` functions of its own.

**Why this priority**: it is the first front, and the only one that exercises the features in combination instead of one chapter at a time.

**Independent Test**: the program runs in the acceptance suite on Linux, macOS and Windows, with the sanitizers, and `grizzly test` and `grizzly fmt --check` pass on it.

**Acceptance Scenarios**:

1. **Given** the program and its scripted input, **When** it runs, **Then** its output matches the expected output exactly, and an input that overflows a counter or reaches past a collection ends in the trap the book promises at the right line.
2. **Given** a later stage, **When** it adds features, **Then** the program grows with them and keeps every earlier feature in use.

---

### User Story 6 - The first round runs until it finds nothing (Priority: P1)

The first round covers everything delivered up to v0.4.0. Every defect it finds becomes a bug in the backlog with an acceptance case that fails before the fix, is fixed before the candidate of v0.4.0, and the round runs again until a round finds nothing.

**Why this priority**: it is the decision of ADR-0030 for the stage in progress; the v0.4.0 candidate waits for it.

**Independent Test**: the last saved round of v0.4.0 reports no defect, and every bug found by an earlier round is closed with its case in the suite.

**Acceptance Scenarios**:

1. **Given** a defect the round finds, **When** it is recorded, **Then** it has a `BUG-NNN` with severity, a case in `tests/` that fails on the code before the fix and passes after.
2. **Given** a defect that is not small (a change of the language or of the book), **When** it is found, **Then** it is brought to the owner before a fix is chosen, and the candidate waits.

### Edge Cases

- A hosted runner image changes (a compiler added to the `PATH`, a new macOS): the checks that need a machine without a compiler remove it from the `PATH` themselves and say what they removed.
- The candidate's release is not published yet, or an asset is missing: the workflow fails at the first step with the missing asset's name.
- The workflow cannot be started from the session (no permission to dispatch): the round takes the id of a run the owner or another session started (`--installation-run <id>`) and says so in the report; without one, the front is reported as not run and the round fails.
- A test of the book needs input typed while the program runs: the input is fed from the case's `stdin` lines, the same ones the acceptance suite uses.
- The macOS runner always has the Xcode command line tools: the check of a Mac without them moves them aside on the ephemeral runner; if Apple's update service does not offer them there, the test stays in the manual file as `Blocked` with a backlog item.
- Network failures while downloading the candidate or Clang: the download is retried a bounded number of times, then the row fails with the URL.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A workflow MUST be startable only on demand, with either a candidate tag or a commit of this repository, and MUST NOT run on pull requests or pushes.
- **FR-002**: With a tag, the workflow MUST use only the release's public assets; with a commit, it MUST package the release as the release workflow does, and use only that package.
- **FR-003**: The workflow MUST cover, on hosted runners: the Windows `setup.exe` in silent mode with and without a C compiler, the upgrade and the uninstall; the interactive wizard with screenshots of each page, including the finish page's Clang download; the one-line installer on macOS and on a Linux without GCC or the C library's development files; the one-line installer in MSYS2 and in Git Bash, with the uninstall; a Mac without the command line tools when the runner allows it; the release archives and their checksums on the three systems.
- **FR-004**: On each of the three systems, after installing the candidate, the workflow MUST run the book's programs from `tests/book/` with the installed compiler, with their scripted input and expected output, errors and traps, in the development and the release build.
- **FR-005**: The workflow MUST run with the installed compiler the command-line behaviours of the manual file: the exit code of a trap, `grizzly test` with a filter and `--list`, `grizzly fmt` and `--check`, and the C of `grizzly emit-c` for the Chapter 17 queue.
- **FR-006**: The workflow MUST stop on a line of a Grizzly file in the system's debugger with the installed compiler: `gdb` on Linux, `lldb` on macOS, `gdb` with GCC on Windows.
- **FR-007**: The workflow MUST check the released `.vsix`: its grammar gives the expected scopes for the book's programs, and its manifest declares the language, the icon, the line comment and the closing pairs.
- **FR-008**: The workflow MUST check the rules of `dev` and `main` through GitHub's API: changes only through a pull request, a code owner's approval, no force push, no deletion, the `conformance` check required.
- **FR-009**: The workflow MUST end with one report (Markdown and JSON) with a row per test and system: the test's id, Pass or Fail, and the evidence (the command, its output, the screenshot's name), attached to the run and written to the run's summary.
- **FR-010**: Each test the workflow covers MUST leave `tests/MANUAL_TESTS.md`; the tests that stay MUST each say why a program cannot decide them.
- **FR-011**: One command MUST run the integration round for a version and write its report, numbered per run, in `tests/integration/results/`.
- **FR-012**: The round MUST cover, at v0.4.0: the integration program; the clean installation and the book as a reader through the workflow of FR-001 on the commit under test; the tools end to end (the formatter over every program of the book and the integration program, the debugger, the editor grammar over the book's programs). It MUST list the fronts not covered yet with the release that brings each.
- **FR-013**: The integration program MUST live in the repository, run in the acceptance suite on the three systems with the sanitizers, and have `@test` functions that `grizzly test` runs.
- **FR-014**: The round MUST exit with 1 when it finds a defect and list each one with its evidence; every defect MUST become a backlog bug with a failing acceptance case, and the round MUST be repeated after the fixes until a round finds nothing.
- **FR-015**: Nothing in this feature MAY change the language or the book; a defect that needs such a change is brought to the owner.

### Key Entities

- **Candidate report**: one row per test and system: id (`MT-...` or the check's name), system, result, evidence; written by the workflow.
- **Round report**: version, round number, commit, the fronts with what ran and their evidence, the fronts not covered yet, the defects with their `BUG` ids; written by the round command.
- **Integration program**: a folder of Grizzly modules with its scripted input, expected output and tests.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The owner runs no test for the v0.4.0 candidate: every test of the manual file is either in the workflow's report or run by the session from the file.
- **SC-002**: At least 20 of the 24 tests of the manual file leave it.
- **SC-003**: The workflow finishes in under 60 minutes for a candidate.
- **SC-004**: macOS has at least the one-line installer, the archive, the book's programs and the debugger checked in every candidate.
- **SC-005**: The last round of v0.4.0 reports no defect, and every defect of earlier rounds is a closed bug with its case.

## Assumptions

- GitHub's hosted runners (`windows-latest`, `macos-latest` with Apple silicon, `ubuntu-latest`) stay free for this public repository; the workflow's time is not a cost.
- The Windows runner can show and capture the wizard's window (it runs with a desktop); if a runner image stops allowing it, the screenshots are the one check that falls back to the manual file.
- The session can start a workflow and read its runs through GitHub's API; where it cannot, the owner starts it with one click and the session reads the result.
- The performance tests (MT-PERF-001, MT-PERF-002) stay in the manual file: they need a quiet machine, which a shared runner is not, and the session runs them in its sandbox as ADR-0022 says.
- Fuzzing (IMP-044) and the boards in QEMU (IMP-045) are later items; the round lists them as not covered yet.
