# Feature Specification: An evaluation of the language at the end of every stage

**Feature Branch**: `feat/013-stage-evaluation`

**Created**: 2026-12-14

**Status**: Draft

**Input**: Backlog items IMP-025, IMP-018 and ADJ-001 (release v0.3.0). The owner asked (2026-12-14) for a complete evaluation at the end of every roadmap stage, comparing Grizzly with C, Rust, C++ and Go in that order of priority, on speed, memory and size, safety, the cost of the checks, compile time, predictability, diagnostics and code size, ending with proposals against each weak point that respect the language's philosophy. IMP-018 adds the two programs the suite misses (several modules, a lot of printing). ADJ-001 writes the cost target of the checks in `TECH_SPEC.md`, which the evaluation checks.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - One report per stage (Priority: P1)

At the end of a stage, before its release candidate, the owner runs one command and gets one report that says where Grizzly stands against C, Rust, C++ and Go on every measure the stage can support, and what to do about each weak point.

**Why this priority**: it is what the owner asked for; the speed table alone hides memory, safety and the cost of writing the program.

**Independent Test**: `python3 bench/evaluate.py --save v0.3.0` on a machine with Clang, Rust, a C++ compiler and Go writes `bench/results/v0.3.0-evaluation.md` with one section per measure and a final section of weak points, and exits 0.

**Acceptance Scenarios**:

1. **Given** the programs of `bench/programs` in the five languages, **When** the evaluation runs, **Then** the report has, per program and language: time (median and spread), peak memory, binary size, compile time and lines of code, each with the ratio to C.
2. **Given** a language that is not installed, **When** the evaluation runs, **Then** its columns are left out with a line saying so, and the report is still written.
3. **Given** a measure the stage cannot support yet (data races before tasks exist, incremental compile time before the compiler has it, latency under load before a server program exists), **When** the report is written, **Then** the measure is listed under "Not measured yet" with the stage that brings it.

---

### User Story 2 - Safety, measured the same way for every language (Priority: P1)

A fixed set of small programs, each with one classic defect, is written in every language the way an ordinary programmer would write it. The evaluation builds and runs each one with the language's usual release settings and says, for each defect and language, whether the defect was caught at compile time, caught at run time at the right line, caught at run time without the line, or went unnoticed.

**Why this priority**: safety is Grizzly's reason to exist; it must be shown, not claimed.

**Independent Test**: the safety table lists every defect of the set for every installed language, and each cell is decided by the program's own behaviour (exit code, output, the line named), never written by hand.

**Acceptance Scenarios**:

1. **Given** the defects integer overflow, index out of range, use after free (or after a move), absent value (null), uninitialized variable, division by zero and a narrowing conversion that loses the value, **When** the evaluation runs, **Then** each cell is one of `compile`, `run, line`, `run` or `silent`, and the Grizzly column has no `silent`.
2. **Given** a defect a language rejects at compile time, **When** the diagnostic is read, **Then** the report says whether it names the line of the defect (each program marks that line).
3. **Given** a program with three independent compile errors, **When** each language's compiler runs, **Then** the report says how many of the three it reported in one run.

---

### User Story 3 - The cost of the checks against the target (Priority: P2)

The report shows, per program, how many checks the generated C still holds and what Grizzly's time is against C, and checks them against the cost target written in `TECH_SPEC.md`.

**Why this priority**: the checks are always on by design; their cost is what to keep proving down.

**Independent Test**: a program whose ratio to C is above the target is marked in the report and appears among the weak points.

**Acceptance Scenarios**:

1. **Given** `TECH_SPEC.md` with the target (a program of the book at most 1.5 times C, a loop whose positions are proven at most 1.05 times C), **When** the evaluation runs, **Then** each program is marked within or over its target.
2. **Given** the generated C of each program, **When** the evaluation runs, **Then** the report shows the number of checks left in it (overflow, bounds, conversion, division, contract).

---

### User Story 4 - Weak points become proposals (Priority: P2)

The report ends with every weak point it found (a measure where Grizzly is behind C, or behind the language that leads it, by more than the noise), and for each one the measure that showed it, its likely cause and a proposed change in the spirit of the language. The owner decides which become backlog items.

**Why this priority**: an evaluation that does not change the plan is a number nobody acts on.

**Independent Test**: the report's last section lists the weak points found automatically; the session adds the cause and proposal and, for each one the owner accepts, a backlog item with the weakness, the measure, the cause and the change.

**Acceptance Scenarios**:

1. **Given** a weakness that comes from a deliberate choice (checks kept in the optimized build), **When** its proposal is written, **Then** it proposes to prove more and check less, never to drop the check.
2. **Given** the v0.3.0 report, **When** the stage closes, **Then** its proposals are in the backlog or recorded as declined by the owner.

### Edge Cases

- A program that runs for less than 100 ms: the suite already warns; peak memory and size are still measured.
- Peak memory on Windows: the standard library cannot read it; the column is left out there and says why.
- A language's compiler that does not reject a safety program and the program does not stop: the cell is `silent`, even if the output happens to look right.
- A C or C++ safety program whose behaviour is undefined: the cell records what happened on that machine and compiler, with the compiler named, and the note says the behaviour may differ elsewhere.
- Rust in release mode wraps on overflow: that is its usual release setting and is measured as such; Rust with overflow checks stays a separate column, as in the suite.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Every program of `bench/programs` MUST have a C++ version, written as an ordinary C++ programmer would (standard library containers and streams), compiled with `-std=c++20 -O2`.
- **FR-002**: The suite MUST gain a program in several modules and a program that prints a line for most of its work, each in the five languages (IMP-018).
- **FR-003**: The runner MUST record, per run, the peak memory of the process where the operating system gives it, and per version the size of the executable and the time to build it.
- **FR-004**: The suite MUST measure start-up: a program that does nothing, in every language, timed like the others.
- **FR-005**: `bench/safety/` MUST hold one folder per defect with a program per language and, in each, a comment marking the line of the defect; the evaluation MUST classify each one by building and running it with the language's usual release settings.
- **FR-006**: `bench/safety/` MUST hold a program with three independent compile errors per language, and the evaluation MUST count the errors each compiler reports in one run.
- **FR-007**: The evaluation MUST count the checks left in Grizzly's generated C per program and kind, and compare each program's ratio to C with the target of `TECH_SPEC.md`.
- **FR-008**: The evaluation MUST count the lines of each version, leaving out blank lines and comments.
- **FR-009**: The evaluation MUST report the spread between the fastest and the slowest run of each version, as the first measure of predictability, until a program under load exists (IMP-023).
- **FR-010**: `python3 bench/evaluate.py --save <version>` MUST write `bench/results/<version>-evaluation.md` and `.json`, with the machine and the version of every tool, and end with the weak points it found.
- **FR-011**: `TECH_SPEC.md` MUST state the cost target of the checks (ADJ-001), and the stage's release process MUST include the evaluation before the release candidate.
- **FR-012**: Nothing in the compiler crate changes, and the tools use Python's standard library only.

### Key Entities

- **Measure**: a name, the unit, which languages it applies to, and the stage from which it is measured.
- **Safety case**: a defect, one program per language, the marked line, and per language the class `compile`, `run, line`, `run` or `silent`.
- **Weak point**: the measure, the program, Grizzly's value and the leader's, the cause and the proposal.
- **Evaluation report**: everything above, per version, with the machine and tools.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: One command writes the whole v0.3.0 report on Linux in under 20 minutes.
- **SC-002**: Every cell of the safety table is decided by running the programs; running the evaluation twice gives the same safety table.
- **SC-003**: The Grizzly column of the safety table has no `silent` for the defects of stages 1 to 3.
- **SC-004**: `bench/results/v0.3.0-evaluation.md` exists before the v0.3.0 release candidate, and its weak points are in the backlog or declined by the owner.

## Assumptions

- Linux is the machine of record, as for the suite; macOS and Windows run the evaluation only by hand.
- C++ uses the system's C++ compiler and library (`clang++`, or `g++` when Clang is missing), because the toolchain Grizzly installs carries only what C needs.
- The usual release settings are: C and C++ at `-O2` without sanitizers, Rust's release mode, Go's default build, Grizzly's `--release`.
- Data races join the safety set with tasks (stage 7), latency under load with the server program (IMP-023), incremental compile time when the compiler has it, and the count of checks proven and removed with `grizzly check --traps` (stage 8).
