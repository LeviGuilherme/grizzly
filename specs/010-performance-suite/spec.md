# Feature Specification: Performance suite

**Feature Branch**: `feat/010-performance-suite`

**Created**: 2026-12-14

**Status**: Draft

**Input**: Backlog item IMP-015 (release v0.3.0): a set of programs written in Grizzly, C, Rust and Go, built and timed the same way, so each version has its numbers and no regression passes unseen. It starts from the programs and the method of the risk prototype (`prototype/risk/cost/`), with Rust measured with and without overflow checks. The owner decided (2026-12-13) that every milestone of the stage is measured with it before its pull request.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Measure a change against C, Rust and Go (Priority: P1)

A contributor finishes a change to the compiler and runs one command. It builds every benchmark program in the four languages, runs them alternately, and prints a table with the time of each and the ratio of Grizzly to C, Rust and Go.

**Why this priority**: it is what the owner asked for: numbers after every implementation.

**Independent Test**: the command, run on a machine with Clang, Rust and Go, prints the table for every program and exits 0; a program whose versions print different output is refused.

**Acceptance Scenarios**:

1. **Given** the five programs of the prototype in the four languages, **When** the command runs, **Then** each program is built once per language (Grizzly with `--release`, C at `-O2`, Rust in release mode with and without overflow checks, Go with its default compiler), each version runs at least the configured number of times, alternating, and the table shows the median, the spread and the ratio to C.
2. **Given** two versions of a program whose outputs differ for the same input, **When** the command runs, **Then** it stops and names the program and the versions.
3. **Given** a machine without Rust or Go, **When** the command runs, **Then** it measures what is installed, says which languages were left out, and still exits 0.

---

### User Story 2 - Compare with the previous numbers (Priority: P1)

The command compares the new Grizzly to C ratios with the numbers saved for the latest release and marks every program whose ratio got worse beyond the noise.

**Why this priority**: without the comparison, a regression is a number nobody looks at.

**Independent Test**: with a saved baseline and a slower build of one program, the table marks that program.

**Acceptance Scenarios**:

1. **Given** a baseline file for the latest release, **When** the command runs with `--compare`, **Then** each row shows the change of the ratio and marks the rows that got worse by more than the larger of 5% and the measured spread.
2. **Given** `--save <version>`, **When** the command ends, **Then** it writes the results, with the machine and the tool versions, to `bench/results/<version>.md` and a machine-readable copy next to it.

---

### User Story 3 - Numbers for every release (Priority: P2)

Every release has its numbers, measured the same way, kept with the repository.

**Why this priority**: it gives the history; local runs give the day-to-day check.

**Independent Test**: running the workflow by hand produces the report as an artifact.

**Acceptance Scenarios**:

1. **Given** a release tag, or a manual run of the workflow, **When** the workflow ends, **Then** the report is attached to the run as an artifact, and the job never blocks a pull request.
2. **Given** a pull request of a milestone of a stage, **When** it is opened, **Then** its description carries the table of a local run compared with `dev`.

### Edge Cases

- A benchmark that runs for less than 100 ms on the machine: its input is too small to measure; the command warns.
- A Grizzly program that does not compile yet with a later stage's feature: programs are added only when the compiler supports them.
- The C compiler is GCC instead of Clang: the table says which one was used; ratios are only compared between runs with the same compiler.
- Noise: the GitHub runners vary; their numbers are kept but never used to decide a pull request.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The suite MUST live in `bench/`, outside the compiler crate, with one folder per program holding its Grizzly, C, Rust and Go versions and the input it reads.
- **FR-002**: It MUST start with the five programs of `prototype/risk/cost/` (hailstone, probe, ring-buffer and the two index loops), each version doing the same work and printing the same output.
- **FR-003**: `python3 bench/run.py` MUST build every version (Grizzly with `grizzly build --release`, C with `-std=c11 -O2`, Rust with `-C opt-level=3` with and without `-C overflow-checks`, Go with `go build`), run them alternately at least `--runs` times (default 30), and print median, interquartile range and the ratios to C, Rust and Go.
- **FR-004**: It MUST refuse to report a program whose versions print different output for the same input.
- **FR-005**: It MUST measure the languages that are installed and say which ones it left out.
- **FR-006**: `--save <version>` MUST write `bench/results/<version>.md` and `bench/results/<version>.json` with the machine, the operating system and the versions of every tool; `--compare <file>` MUST mark the rows whose Grizzly to C ratio got worse by more than the larger of 5% and the measured spread.
- **FR-007**: A workflow MUST run the suite on every release tag and by hand, upload the report as an artifact, and never be a required check.
- **FR-008**: The suite MUST NOT add a dependency to the compiler crate; the runner uses Python's standard library only.
- **FR-009**: The protocol's pull request description for a milestone of a stage MUST carry the table of a local run compared with `dev` (recorded in the repository's workflow memory).

### Key Entities

- **Benchmark program**: name, what it measures, input, and one source per language.
- **Run result**: per program and language, the times of every run, the median, the spread and the output's hash.
- **Report**: the table, the machine, the tools and their versions, saved per version.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: One command measures the five programs in the four languages on Linux and prints the table in under 10 minutes with the default 30 runs.
- **SC-002**: Two runs on the same machine give Grizzly to C ratios within ±5% of each other.
- **SC-003**: `bench/results/v0.3.0.md` exists when stage 3 is released, and every milestone pull request of the stage after this one carries its table.

## Assumptions

- Timing is done on Linux, as in the risk prototype; macOS and Windows build the programs in the workflow only if it is cheap, and their times are informative.
- The C version is the reference of every ratio, as in the prototype; Rust and Go are context.
- `prototype/risk/` is still removed by its own pull request after the author's decisions; the suite copies what it needs and does not depend on it.
- The first baseline is measured on `dev` with this feature, before milestone 1 of stage 3, and saved as `bench/results/v0.3.0-base.md`.
