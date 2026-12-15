# Feature Specification: Tests in the language and one style for every file

**Feature Branch**: `feat/014-tests-and-fmt`

**Created**: 2026-12-15

**Status**: Draft

**Input**: Backlog items FEAT-018 (`@test` and `grizzly test`) and FEAT-019 (`grizzly fmt`), the last features of stage 3 (`specs/roteiro.md`: "`@test`, `grizzly test` and `grizzly fmt`"; "from stage 3 on the standard library is written in Grizzly and must be tested in Grizzly"). The book describes them in Chapters 2, 19, 20 and 34 and Appendices A, C and D. This feature brings the part a single program can use; packages, integration tests in `tests/`, fuzzing, schedules, `--watch` and `@bench` arrive with the stages that bring packages, tasks and measurement.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A test next to the function (Priority: P1)

A programmer writes a function and, below it in the same file, a function marked `@test` that calls it and checks the result with `assert`. `grizzly test file.grz` builds the file's tests, runs each one, and says which passed and which failed, with the file and line of each failure.

**Why this priority**: tests are how the logic is checked, the part the compiler cannot check; the standard library of stage 4 is tested this way.

**Independent Test**: a file with three tests, one passing, one with a false `assert`, one that traps, gives three result lines, the line of each failure, and exit code 1; with the two failures fixed, exit code 0.

**Acceptance Scenarios**:

1. **Given** a `@test` function that reaches its end, **When** `grizzly test` runs, **Then** it is reported as passed.
2. **Given** `assert(cond)` with a false condition, **When** the test runs, **Then** it fails with `assert failed at <file>:<line>: <cond as written>`, and with the formatted text on the next line when `assert(cond, "text {x}", ...)` gives one.
3. **Given** a test of type `void!E` that returns an error, **When** it runs, **Then** it fails with `returned <Error.Variant>`.
4. **Given** a test that traps, **When** it runs, **Then** it fails with the trap line (`trap: bounds at <file>:<line>`), and the other tests still run.
5. **Given** `@trap(kind)` before `@test`, **When** the test stops with that trap, **Then** it passes; when it reaches its end or stops for another reason, it fails and says what happened.
6. **Given** `assert(cond)` in an ordinary function of a program, **When** the condition is false, **Then** the program stops like a `panic`, with the `assert failed` text, and exits with 101.

---

### User Story 2 - Running the tests (Priority: P1)

The programmer runs the tests of one file or of a folder program, picks some by name, or lists them without running. Tests run isolated and in parallel, and the exit code says whether all passed.

**Why this priority**: the command is what CI calls; without isolation one trap would hide the other results.

**Independent Test**: `grizzly test folder text` runs only the tests whose full name contains `text`; `--list` prints the full names and runs nothing; a test that traps does not stop the others.

**Acceptance Scenarios**:

1. **Given** a folder program with tests in two modules, **When** `grizzly test folder` runs, **Then** every test runs, each named `<module>.<function>`, sorted by name in the output.
2. **Given** a name filter, **When** the command runs, **Then** only the tests whose full name contains it run, and the summary counts them.
3. **Given** a file without tests, **When** the command runs, **Then** it says there are no tests and exits 0.
4. **Given** Linux or macOS, **When** the tests are built, **Then** the C is compiled with the address and undefined-behaviour sanitizers, as the book says; on Windows without them.
5. **Given** a program with tests, **When** `grizzly build` compiles it, **Then** the tests are not in the executable (and a function used only by tests is not either).

---

### User Story 3 - One style, applied by a command (Priority: P1)

The programmer runs `grizzly fmt` on a file or folder and every `.grz` file is rewritten in the one style of the language: indentation of four spaces, spaces around operators and after commas, braces on the line of their declaration, one statement per line, attributes in their place. `--check` changes nothing and exits 1 when a file is out of style.

**Why this priority**: the book promises it in Chapter 2, and CI needs `--check` to keep every file the same.

**Independent Test**: the messy `hello-world.grz` of Chapter 2 becomes the program at the start of that chapter; every program of the book and of the acceptance suite is already in style, so `grizzly fmt --check` passes on all of them; formatting twice gives the same file.

**Acceptance Scenarios**:

1. **Given** the messy program of Chapter 2, **When** `grizzly fmt` runs, **Then** the file equals the program at the start of the chapter.
2. **Given** a file with comments, **When** it is formatted, **Then** every comment stays, on the line of the code it was on, and blank lines are kept (at most one in a row).
3. **Given** a file that does not parse, **When** `grizzly fmt` runs, **Then** it prints the parse errors, leaves the file unchanged and exits 1.
4. **Given** `--check` and a file out of style, **When** it runs, **Then** it names the file, changes nothing and exits 1; with every file in style it exits 0.
5. **Given** any program of the book or of `tests/`, **When** it is formatted, **Then** nothing changes.

---

### Edge Cases

- `@test` on a function with parameters, on a function that returns a value other than `void` or `void!E`, or on something that is not a function: E0217 (new), at the attribute.
- `@trap` without `@test`, or with a kind that does not exist: E0217.
- An attribute of a later stage (`@bench`, `@pure`, `@export` and the others of Appendix D): E0217, saying the attribute is not available yet.
- Two tests with the same name in one module: the existing E0102.
- A test named `main`, or a program whose only function is a test: `grizzly test` works without a `main`; `grizzly build` and `run` still need one.
- A test that never ends: the command has no time limit in this stage (stage 7 adds schedules; a limit can come then).
- `assert` with a condition that is not `bool`: E0204, as any condition.
- `fmt` on a line longer than any width: left as written (no automatic line breaking in this stage).
- `fmt` and a string or comment holding braces or semicolons: untouched.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The language MUST accept attributes, written `@name` or `@name(arguments)` on the line before a function; in this stage only `@test` and `@trap(kind)` are accepted, and every other attribute is E0217.
- **FR-002**: A `@test` function MUST have no parameters and return `void` or `void!E`; it is never part of `grizzly build`, `run` or `emit-c` output, and a function, struct or constant used only by tests is not either.
- **FR-003**: `assert(cond)` and `assert(cond, format, args...)` MUST be accepted in every function; a false condition stops the program with `assert failed at <file>:<line>: <condition as written>`, the formatted text on the next line when given, and exit code 101, like the `panic` trap.
- **FR-004**: `grizzly test <file | folder> [filter] [--list] [--release]` MUST build one test program, run each selected test in its own process, in parallel, and print one line per test, the failures with their messages, and a summary; it exits 0 when all pass (or there is none) and 1 when one fails or the program does not compile.
- **FR-005**: `@trap(kind)` MUST accept the trap kinds of Appendix C that the stage can produce (`overflow`, `bounds`, `convert`, `div`, `shift`, `contract`, `panic`); the test passes only when it stops with that trap.
- **FR-006**: On Linux and macOS the test program MUST be compiled with `-fsanitize=address,undefined`, and a sanitizer report fails the test.
- **FR-007**: `grizzly fmt <file | folder> [--check]` MUST rewrite each `.grz` file in the one style of the book, keep every comment and the author's line breaks (blank lines folded to one), refuse a file that does not parse, and be idempotent.
- **FR-008**: Every code block of the book and every program of `tests/` MUST already be in style; CI checks it with `grizzly fmt --check`.
- **FR-009**: The book changes first (ADR-0004): Chapter 20 states what stage 3 brings and E0217; Appendix C lists E0217; Chapter 2 and 34 keep describing `fmt` as built.
- **FR-010**: The compiler stays one crate with no dependencies and no `unsafe` (ADR-0002); test runs use only the standard library (`std::thread`, `std::process`).

### Key Entities

- **Test**: a function with `@test`, its full name `<module>.<function>`, its return type, its expected trap.
- **Test program**: the program built by `grizzly test`, whose entry point runs one test chosen by an argument.
- **Style**: the rules of `grizzly fmt`, defined by the code of the book.

## Success Criteria *(mandatory)*

- **SC-001**: The tests of a file of 50 tests run in under 5 seconds on Linux (build included), each in its own process.
- **SC-002**: `grizzly fmt --check` passes on every `.grz` file of `tests/` and on every code block extracted from the book, and formatting any of them twice changes nothing.
- **SC-003**: The executable of a program built with `grizzly build --release` is byte for byte the same with and without its tests.
- **SC-004**: Each new rule has a case in `pass/` and one in `fail/`, and the manual tests MT-RUN for `grizzly test` and `grizzly fmt` pass on Linux, macOS and Windows.

## Assumptions

- Packages (`grizzly.toml`, `tests/` folders, `grizzly test package`), `--fuzz`, `--schedules`, `--watch`, `@bench` and `grizzly bench` come with packages (stage 4 and later), tasks (stage 7) and measurement; the book's chapters 19 and 20 keep describing them.
- `fmt` keeps the author's line breaks; breaking long lines automatically is a later improvement (IMP-034).
- The editors call `grizzly fmt` on save later; the VS Code extension is unchanged here.
