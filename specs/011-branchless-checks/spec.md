# Feature Specification: Checked branches without a jump

**Feature Branch**: `feat/011-branchless-checks`

**Created**: 2026-12-14

**Status**: Draft

**Input**: Backlog item IMP-012 (release v0.3.0), as the owner redirected it on 2026-12-14 after measuring it. The item proposed keeping a failed check in a flag and testing it before the next visible effect. Measured by hand on `bench/programs/hailstone` with Clang 18, that alone makes the program slower (1.53 to between 1.65 and 2.05 times the time of C), because the C compiler turns the flag back into a jump. What removes the cost is writing a short `if`/`else` whose two sides only compute a value as a choice without a jump: both sides are computed, the checks of the side that was taken are tested once where the two sides meet, and the value is picked. Written that way by hand, hailstone went from 1.53 to 1.05 times the time of C. The trap still happens at the line of the operation that failed and before anything else the program does, so the language and the book do not change.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A checked choice as fast as C (Priority: P1)

A programmer writes a function like hailstone's `next`, where an `if` picks between two values and one of them can overflow. The release build runs it close to the speed of the same C, which picks the value without a jump.

**Why this priority**: it is the weakest row of the performance suite (1.53 times C) and the reason IMP-012 was pulled into v0.3.0.

**Independent Test**: `python3 bench/run.py --only hailstone` with Clang shows Grizzly at most 1.15 times the time of C.

**Acceptance Scenarios**:

1. **Given** `if (n % 2 == 0) { return n / 2; } return 3 * n + 1;`, **When** it is built with `--release` and Clang, **Then** the generated C computes both values, tests the overflow of `3 * n + 1` only when `n` is odd, and returns the chosen value without a jump on `n % 2`.
2. **Given** the same function, **When** `3 * n + 1` overflows for an odd `n`, **Then** the program stops with `trap: overflow at <file>:<line of 3 * n + 1>`, as today.
3. **Given** the same function, **When** `n` is even and `3 * n + 1` would overflow, **Then** nothing traps: a check on the side not taken never fires.

---

### User Story 2 - Nothing else changes (Priority: P1)

Every program behaves as before: the same output, the same traps at the same lines, the same errors. Programs whose branches do something visible, call a function or can trap in another way keep the code they have today.

**Why this priority**: a faster program that traps at a different line, or traps where it did not, breaks the language's promise.

**Independent Test**: the whole acceptance suite passes unchanged, in the development and release builds, with Clang and GCC.

**Acceptance Scenarios**:

1. **Given** a branch that prints, calls a function, writes outside a local variable, indexes, divides by a value that is not a constant other than zero, or shifts by a value that is not a constant, **When** it is compiled, **Then** it keeps the jump it has today.
2. **Given** the development build, **When** any program is compiled, **Then** the C compiler compiles the same code as today (the choice is only taken when the C compiler optimizes), so the debugger still stops on every line of both sides.
3. **Given** GCC as the C compiler, **When** a release program is built, **Then** it uses today's form, because GCC is slower with the choice (1.22 to 1.32 times C on hailstone).

### Edge Cases

- Both sides can overflow: only the checks of the side taken are tested; the trap names the first operation of that side that failed, in the order the side evaluates them.
- One side is a constant or a plain variable: it has no check; the choice is still made without a jump.
- A side of several operations (`3 * n + 1`): every operation keeps its own check and its own line.
- Signed types, and multiplication or addition by a constant of either sign.
- `wrap`, `sat` and `checked(...)` inside a side: they already do not trap, and stay as they are.
- A choice nested in another choice: only the innermost qualifies in this first version.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: In a release build, an `if`/`else` (or an `if` that returns, followed by a `return`) whose two sides are each a single assignment to the same local variable, or a single `return`, and whose condition and values are pure, MUST be emitted as a choice without a jump.
- **FR-002**: Pure means made only of locals, parameters, constants, comparisons, logical operators and integer `+`, `-`, `*`, unary `-`, `%` and `/` by a constant other than zero, and shifts by a constant smaller than the width: nothing that calls a function, prints, reads, writes outside a local variable, indexes or can trap in a way other than `overflow`.
- **FR-003**: The overflow checks of the side that was taken MUST be tested before the value is used, and a failure MUST be the trap `overflow` at the line of the first operation of that side that failed. A check of the side not taken MUST NOT trap.
- **FR-004**: A checked `+` or `*` with a constant operand MUST be tested as a comparison with the limit, so the C compiler can use the cheap instruction it uses in C.
- **FR-005**: The choice MUST be written for Clang only and only when it optimizes (`#if defined(__clang__) && defined(__OPTIMIZE__)` in the generated C), with today's form for every other case.
- **FR-006**: The development build MUST compile the same code as today.
- **FR-007**: No row of the performance suite may get slower, with Clang or GCC.
- **FR-008**: The language, the book and the error messages MUST NOT change.

### Key Entities

- **Pure choice**: a condition, two sides and the variable or return that receives the value.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: hailstone runs in at most 1.15 times the time of C with Clang (1.53 today).
- **SC-002**: No other row of the performance suite is slower, with Clang or GCC.
- **SC-003**: Every case of the acceptance suite passes unchanged in the development and release builds, with Clang and with GCC.

## Assumptions

- Clang is the reference C compiler (ADR-0003), so a gain measured only with Clang is worth having, provided GCC does not lose.
- The other half of the original idea, keeping a failure in a flag past a visible effect, gave no gain and is dropped; moving checks out of loops stays with the range analysis of stage 12 (FEAT-069).
- The measurements of the redirection were made by hand on the generated C of hailstone and are reproduced by the plan's first task.
