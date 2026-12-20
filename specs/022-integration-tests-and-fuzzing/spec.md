# Feature Specification: Integration tests and fuzzing

**Feature Branch**: `feat/022-integration-tests-and-fuzzing`

**Created**: 2026-12-20

**Status**: Approved (owner, 2026-12-20)

**Input**: The fifth and last of the plans of stage 5 of the roadmap (`specs/roteiro.md`), release v0.5.0, in the order the owner chose on 2026-12-20. The items are:

- **FEAT-026**: integration tests and fuzzing, the parts of Chapter 20 a package uses: the tests in `tests/`, a test that receives bytes, `grizzly test --fuzz` and `--seconds`.
- **IMP-044**: fuzzing of the compiler and of the generated programs in the integration round (ADR-0030).

The book in `docs/src/` stays the source of truth (ADR-0004): Chapters 20 and 34 and Appendices C and D change first where they need to.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| The integration tests live in `tests/` at the root of the package, which `grizzly new` creates with a first test; each file is a module of its own that imports the package as a user would and sees only what is `pub` | Ch. 20 | `grizzly new` writes `tests/example.grz`, and `grizzly test` never reads it |
| `@test void name(const u8[] data)` is a test that receives bytes; it asserts that no input stops it with a trap | Ch. 20 | `E0217`: a test takes no parameters |
| `grizzly test pkg --fuzz name` generates inputs without end, follows the paths each input takes to choose the next ones, reduces an input that fails to the smallest that still fails, and saves it in `tests/inputs/<test>/NNN` | Ch. 20, 34 | No such option |
| Without `--fuzz`, the test runs with the saved inputs and the empty input, as fast as a common test | Ch. 20 | - |
| `--seconds n` gives the search an end, for continuous integration | Ch. 20, 34 | - |
| Every stage's integration round attacks the guarantees with fuzzing of the compiler and of the generated programs, for a time budget written in its report | ADR-0030 | The round names the step and marks it for IMP-044 |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Integration tests (Priority: P1)

A package author writes `tests/outside.grz`, which imports the package by name. `grizzly test .` runs it with the unit tests; a private item is `E0301`-style refused there, as from any other user.

**Acceptance**:
1. **Given** a library with `pub u32 add(...)` and `tests/outside.grz` that imports it, **When** `grizzly test .` runs, **Then** both the unit tests and `outside.<name>` run and count.
2. **Given** a test in `tests/` that uses a private function of the package, **Then** the package's own privacy error, at that line.
3. **Given** a program (not a library), **Then** the files of `tests/` import its modules the same way, and `main` is never run.

### User Story 2 - A test that receives bytes (Priority: P1)

**Acceptance**:
1. **Given** `@test void parse_survives_anything(const u8[] data)`, **When** `grizzly test` runs without `--fuzz`, **Then** it runs with the empty input and with every file of `tests/inputs/parse_survives_anything/`, each as its own run.
2. **Given** a saved input that makes it trap, **Then** the test fails and the report names the input's file.
3. **Given** any other parameter list on a test, **Then** `E0217`.

### User Story 3 - `--fuzz` (Priority: P1)

**Acceptance**:
1. **Given** a function that traps on one rare input (a three-byte prefix), **When** `grizzly test pkg --fuzz name --seconds 60` runs, **Then** it finds the input, reduces it, saves it as `tests/inputs/name/001`, prints the trap and the path, and exits with 1.
2. **Given** a function that never traps, **Then** the search stops at `--seconds`, prints how many inputs ran, and exits with 0.
3. **Given** the saved input, **When** `grizzly test` runs without `--fuzz`, **Then** the test fails at that input until the defect is fixed.

### User Story 4 - The compiler is attacked in every round (IMP-044, Priority: P2)

**Acceptance**:
1. **Given** the round of a stage, **When** step 3 runs for its budget, **Then** its report says how many programs were generated and mutated, the seeds, and every finding.
2. A finding is any of: the compiler crashes or never ends; it accepts a program whose C the C compiler refuses or warns about; an accepted program shows an address or undefined-behaviour report under the sanitizers. Each is recorded as a bug in the backlog with a failing case, before anything else.

### Edge Cases

- A test that receives bytes and also has `@trap(kind)`: `E0217`, since its promise is that nothing traps.
- An input larger than the limit (4096 bytes by default): never generated; a saved file larger than that still runs.
- A test that loops forever on one input: each run has a time limit (1 s), and the input is saved as a hang.
- `--fuzz` with a name that matches no test, or a test without the bytes parameter: an error message and exit 2, before anything is built.
- `--fuzz` on a C compiler without coverage instrumentation: a message that names Clang, and exit 2.
- Two files of `tests/` with the same name as a module of the package: the module of `tests/` is refused with `E0102`.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The book changes first: Chapters 20 and 34, and Appendices C and D where a code or an attribute changes.
- **FR-002**: `grizzly test` on a package also checks and runs every `.grz` file of its `tests/` folder, each as a module that imports the package by its name.
- **FR-003**: `@test` accepts exactly one parameter list besides none: `(const u8[] data)`.
- **FR-004**: Without `--fuzz`, a bytes test runs once with the empty input and once per saved input, in its own process, with the sanitizers, as every test does.
- **FR-005**: `--fuzz name` runs a coverage-guided search inside one process built with the sanitizers and the C compiler's coverage instrumentation, mutating a corpus that starts from the saved inputs and the empty one; `--seconds n` stops it.
- **FR-006**: A failing input is reduced, saved under `tests/inputs/<test>/`, and reported with the trap or the sanitizer's report.
- **FR-007**: The integration round runs the compiler fuzzer of IMP-044 for the budget written in its report, and every finding becomes a backlog bug with a failing case.

### Key Entities

- **Bytes test**: a `@test` with `(const u8[] data)`.
- **Corpus**: the saved inputs of a test, `tests/inputs/<test>/NNN`, one file each.
- **Finding** (IMP-044): a program, the seed that produced it, and what went wrong.

## Success Criteria *(mandatory)*

- **SC-001**: The book's example of Chapter 20 (`parse_survives_anything`) finds the defect it describes within the time the book's console shows, on Linux, macOS and Windows with Clang.
- **SC-002**: Every case of `tests/etapa-5/test/` for these items passes, and every new rule has a `pass/` and a `fail/` case.
- **SC-003**: The round of v0.5.0 runs the compiler fuzzer for its budget and reports zero open findings.
