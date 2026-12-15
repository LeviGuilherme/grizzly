# Feature Specification: Risk prototype

**Feature Branch**: `feat/008-risk-prototype`

**Created**: 2026-12-13

**Status**: Draft

**Input**: The risk prototype of the implementation roadmap (`specs/roteiro.md`, "The risk prototype"), backlog item FEAT-013, release v0.3.0. Right after stage 2, a short, throwaway prototype answers four questions about promises of the book that only the finished compiler can prove, so that a blocker is found now and not in stage 6, 7 or 8. It delivers a short report with the four answers and the changes to the book they call for, decided by the author.

## Clarifications

### Session 2026-12-13

- Q: Is the prototype's code committed to the repository with the report, so the measurements can be reproduced, or does only the report reach `dev`? → A: The code is committed in `prototype/risk/`, outside the compiler crate, together with the report; it is removed in a later pull request once the author has decided the proposed changes.
- Q: For the Arduino Uno, is building and reading the sizes enough, or must the programs also run on a real board? → A: Building with AVR GCC and reading program and working memory against the chip's limits is enough; no board is needed.
- Q: Where are the changes to the book that the author approves carried out? → A: Each approved change becomes a backlog item in the release of the stage it affects; this plan delivers only the report.
- Q: On which systems is the cost of the checks measured? → A: On Linux only, on the machine where the prototype runs, reported as the Grizzly to C ratio with the measured noise.

## User Scenarios & Testing *(mandatory)*

The user of this feature is the author of the language, who decides whether the book keeps, softens or drops four promises before the stages that depend on them are planned.

### User Story 1 - Know what the always-on checks cost (Priority: P1)

The author reads, for each program of stages 1 and 2 and for a few loops chosen to stress the checks, how much slower and how much larger the Grizzly program is than the same program written by hand in C, with the checks on, and how much of that difference the range-based check elimination already removes.

**Why this priority**: the cost of the checks is the promise every reader meets first, and the technical specification leaves its target to this report (`TECH_SPEC.md`: "its target is set by that report"). It can be measured today, with the compiler of v0.2.0.

**Independent Test**: running the measurement again on the same machine gives the same table within the stated noise, and the table names the C compiler, its flags, the machine and the compiler commit.

**Acceptance Scenarios**:

1. **Given** `hailstone`, `probe` and `ring-buffer` and their hand-written C versions, **When** the measurement runs, **Then** the report shows, for each, run time and program size of both versions and the ratio between them.
2. **Given** a loop over an array whose index the compiler can prove in range and one it cannot, **When** both are measured, **Then** the report shows how many checks remain in the generated C of each and what each remaining check costs.
3. **Given** the numbers, **When** the author reads the report, **Then** it proposes a target for the cost of the checks that the technical specification can record.

---

### User Story 2 - Know whether the pools each function changes can be inferred (Priority: P1)

The author reads whether an analysis that sees the whole program can say, for every function, which pools it changes, without any annotation written by the programmer, including calls through `fn` values and interfaces, and in how much time on a program of realistic size.

**Why this priority**: Chapters 24 and 26 rest on it (the compiler "annotates the pools each function changes" and knows "which pools each task changes"). If it does not close, the rule must change before stage 6 is planned.

**Independent Test**: the analyzer, run on a set of small programs whose answer is known by hand, gives that answer for each, and the report lists the cases where it cannot.

**Acceptance Scenarios**:

1. **Given** direct calls between functions that add to and remove from module pools, **When** the analyzer runs, **Then** each function's set of changed pools is the one written by hand in the case.
2. **Given** a call through an `fn` value or an interface method, **When** the analyzer runs, **Then** the report says what set it gives (all the functions that can be there, an annotation such as `@pure`, or no answer) and whether that is the book's rule.
3. **Given** a generated program with thousands of functions, **When** the analyzer runs, **Then** the report gives its time and whether it grows in proportion to the program.

---

### User Story 3 - Know whether a program fits a small chip (Priority: P2)

The author reads how much program memory and working memory a blinking LED and a serial echo take on the Arduino Uno when written as the Grizzly compiler would emit them, with the checks and the trap reporting of a small target, next to the same programs written in C.

**Why this priority**: the vision promises that these two programs "fit the chip, with a size close to the same program in C" (`VISION.md`), and Chapter 30 says what a small target leaves out to make room. A bad answer changes Chapter 30 and stage 8, which are far away, so it ranks below the two analyses.

**Independent Test**: building both versions of both programs for the Arduino Uno gives sizes that the report shows next to the chip's limits (32 KB of program memory, 2 KB of working memory).

**Acceptance Scenarios**:

1. **Given** the blink and serial echo programs in C and in the form Grizzly would emit, **When** they are built for the Arduino Uno, **Then** the report shows program and working memory of each and the difference.
2. **Given** the small-target choices of Chapter 30 (traps that keep only a number and a line, constants in program memory, 16-bit `usize`), **When** they are applied, **Then** the report shows what each one saves.

---

### User Story 4 - Know whether the stack analysis closes (Priority: P2)

The author reads whether the same whole-program analysis can add up the stack a task may use, in which cases it cannot (recursion, calls through `fn` values and interfaces), and whether those cases are the ones Chapter 26 already sends to a growing stack or to error E0512.

**Why this priority**: Chapter 26 promises that "in most cases" the compiler adds up the stack of a task, and trap `stack` depends on it. It reuses the analyzer of story 2, so it comes after it.

**Independent Test**: on cases whose stack is known by hand, the analysis gives that size or says it cannot, and the reason it gives matches the case.

**Acceptance Scenarios**:

1. **Given** a call graph with no recursion and no indirect calls, **When** the analysis runs, **Then** it gives the largest stack of the task from the sizes of each function's frame.
2. **Given** direct or mutual recursion, **When** the analysis runs, **Then** it says the stack cannot be calculated and names the cycle.
3. **Given** a call through an `fn` value, **When** the analysis runs, **Then** the report says whether the candidates known to the whole program are enough to close it.

---

### User Story 5 - Decide the changes to the book (Priority: P1)

The author reads one short report with the four answers, each with its evidence and, when the answer is bad, the change it calls for in the book, the technical specification or the roadmap. The author decides each change.

**Why this priority**: the report is the deliverable of the prototype; the code is thrown away.

**Independent Test**: the report has one section per question, each ending with a verdict (the promise holds, holds with a change, or does not hold) and the proposed change, if any.

**Acceptance Scenarios**:

1. **Given** the four measurements, **When** the report is written, **Then** each question has a verdict, the evidence behind it and how to reproduce it.
2. **Given** a verdict that calls for a change, **When** the author decides, **Then** each approved change becomes a backlog item in the release of the stage it affects, and this plan changes nothing else.

### Edge Cases

- The C compiler optimizes a hand-written C loop away: the measurement must keep the result alive so both versions do the same work.
- Run time is too short to measure reliably: each program runs enough times, or on enough input, for the noise to be stated and smaller than the differences reported.
- A Grizzly feature the analyzer needs (pools, `fn` values, interfaces, tasks) does not exist in the compiler yet: the analyzer works on a small hand-built description of the program, not on Grizzly source, and the report says so.
- The Arduino Uno toolchain is not available on a machine: the size measurement says which toolchain version it used and where it ran.
- An answer is neither clearly good nor clearly bad: the verdict says "holds with a change" and names the change.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The prototype MUST answer the four questions of the roadmap: the cost of the always-on checks, the inference of the pools each function changes, the size of a program on the Arduino Uno, and whether the stack analysis closes.
- **FR-002**: The cost measurement MUST run on Linux, on one machine, and MUST compare each program of stages 1 and 2 that runs as the book shows (`hailstone`, `probe`, `ring-buffer`) with a hand-written C version doing the same work, in run time and program size, with the same C compiler and flags for both.
- **FR-003**: The cost measurement MUST count the checks left in the generated C and the checks removed by the range-based elimination, for at least one loop the compiler can prove in range and one it cannot.
- **FR-004**: The pool analysis MUST give, for every function of each test case, the set of pools it changes, with no annotation written in the case, and MUST cover direct calls, calls through `fn` values and calls through interface methods.
- **FR-005**: The pool and stack analyses MUST each be checked against cases whose answer is written by hand, and the report MUST list every case where they give no answer or a different one.
- **FR-006**: The stack analysis MUST give the largest stack of a task without recursion and indirect calls, and MUST name the reason it cannot when there is recursion or an indirect call it cannot resolve.
- **FR-007**: The size measurement MUST build a blinking LED and a serial echo for the Arduino Uno, in C and in the form the Grizzly compiler would emit, and report program and working memory of each against the chip's limits. Building and reading the sizes is enough; the programs are not run on a board.
- **FR-008**: The report MUST state, for each measurement, the machine, the operating system, the C compiler and its version and flags, and the commit of the Grizzly compiler used, so it can be reproduced.
- **FR-009**: The report MUST end each question with a verdict (holds, holds with a change, does not hold) and, for the last two, the change it proposes to the book, the technical specification or the roadmap.
- **FR-010**: The prototype MUST NOT change the compiler, the runtime, the book or the acceptance suite; it adds no rule to the language and no dependency to the compiler crate.
- **FR-011**: The prototype's code MUST be kept apart from the compiler, in `prototype/risk/`, outside the compiler crate and its build and tests, and committed with the report so every measurement can be reproduced. A later pull request removes it once the author has decided the proposed changes.
- **FR-013**: Each proposed change the author approves MUST become a backlog item assigned to the release of the stage it affects; this feature does not carry it out.
- **FR-012**: The report MUST be written in English, like every repository file, and MUST be short: one page per question at most.

### Key Entities

- **Question**: one of the four promises under test, with the chapters that make it, the measurement that answers it and the verdict.
- **Measurement**: a reproducible run with its inputs, environment and results table.
- **Test case** (for the analyses): a small program description with the answer written by hand.
- **Verdict**: holds, holds with a change, or does not hold, with the proposed change.
- **Report**: the deliverable, one section per question and the list of proposed changes for the author.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: All four questions have a verdict backed by numbers or by cases, and none is left open.
- **SC-002**: Every number in the report can be reproduced by following the report, and a second run on the same machine stays within the noise the report states.
- **SC-003**: The pool and stack analyses give the hand-written answer in every case they claim to answer, and every case they cannot answer is listed with its reason.
- **SC-004**: The report proposes a numeric target for the cost of the checks, expressed as a Grizzly to C ratio on the same machine, which the technical specification can record.
- **SC-005**: The compiler, the runtime, the book and the acceptance suite are unchanged by this feature, and the full test suite still passes.
- **SC-006**: The author can decide every proposed change from the report alone, without asking for more measurements.

## Assumptions

- The cost is measured with the compiler of v0.2.0 on Linux, with Clang as the reference C compiler. Both versions are compiled by the same C compiler with the same optimized flags: the Grizzly version from the C the compiler writes (`grizzly emit-c`), because `grizzly build` compiles without optimization so the debugger can step through the source.
- The hand-written C versions are written for this prototype, in the plainest idiomatic C, with no checks.
- The analyses do not parse Grizzly source: pools, `fn` values, interfaces and tasks do not exist in the compiler before stages 4 to 7, so each case is a small description of functions, calls, pool changes and frame sizes, written by hand.
- The "form the Grizzly compiler would emit" for the Arduino Uno is C written by hand following today's C emission and runtime, adapted to the small-target choices of Chapter 30; no target support is added to the compiler.
- The Arduino Uno build uses the standard AVR GCC toolchain, which the prototype installs only where it runs and does not add to the project's requirements.
- Trap `deadlock` is out of scope: it depends on the scheduler and is measured in stage 7, as the roadmap says.
- The report's language and format follow the other documents in `docs/`.
