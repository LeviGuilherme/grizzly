# Feature Specification: Performance against Rust

**Feature Branch**: `levix/project-thread-ohu5wk`

**Created**: 2026-12-24

**Status**: Approved

**Input**: The owner asked on 2026-12-24 for the performance plan of stage 6 to come before the text functions, because Rust was ahead of Grizzly in half of the programs of `bench/`. It is the third of the five plans of release v0.6.0, and joins:

- **BUG-057**: taking a key out of a `Map` costs the size of the map.
- **IMP-069**, **IMP-070**, **IMP-071**, **IMP-072**, **IMP-073**: the slot of a key, numbers without `snprintf`, the line of a library trap, one check for a whole sum, one loop for a chain.
- **IMP-036**, **IMP-037**, **IMP-053**, **IMP-063**, **IMP-066**, **IMP-068**: what the evaluations and the first two plans left for this one.
- **IMP-074**: keys chosen by an attacker do not make a `Map` slow, asked by the owner on 2026-12-24 while the plan was in his hands.
- **BUG-049**: a type that holds itself nested twice takes exponential time to refuse.

## Where Grizzly stands

Median of 7 runs of `bench/run.py`, `dev` after the second plan, Grizzly over Rust in its release mode, which has no overflow checks:

| Program | Ratio | Program | Ratio |
| --- | --- | --- | --- |
| `text_build` | 2.19 | `loop_proven` | 1.02 |
| `print_heavy` | 1.51 | `modules` | 1.00 |
| `letters` | 1.45 | `hailstone` | 0.93 |
| `map_lookup` | 1.44 | `generic_queue` | 0.88 |
| `list_ops` | 1.39 | `registry` | 0.87 |
| `iter_chain` | 1.37 | `startup` | 0.81 |
| `ring_buffer` | 1.19 | `loop_runtime` | 0.80 |
| `probe` | 1.11 | | |

## The rules

The language does not change: every program gives the same output, the same errors and the same traps, at the same line. The one exception is the number that `hash()` gives, by rule 5.

1. No check is removed unless the compiler proves that it cannot fail. A check may move, or be joined with others, only when the program cannot tell the difference.
2. An overflow check of a sum may wait for the end of its loop only when all of these hold: the variable is an unsigned local integer; the loop does nothing to it but add, and does not read it; and nothing else in the loop can trap, print, call code the compiler does not see, or go on without end. The trap is then the same, at the same line.
3. Taking a key out of a `Map` keeps the order of insertion of the other keys, as Chapter 16 says, and in the form with an allocator takes the same time in a small and in a large map, on average.
4. A trap inside the library still names the line of the program that called it, also from a closure, an interface and a value whose life ends.
5. The hash of every key depends on a secret number drawn from the system when the program starts, and nobody turns it on. In one run, equal values have equal hashes; from one run to another the number changes. The walk of a `Map` does not depend on it. A board with no source of random numbers uses a fixed one, and the book says so.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The same program, faster (Priority: P1)

A person builds an existing program with `grizzly build --release` and changes nothing.

**Acceptance Scenarios**:

1. **Given** the 15 programs of `bench/`, **Then** SC-001 and SC-002.
2. **Given** every case of the acceptance suite, **Then** the output, the errors and the lines of the traps do not change.

### User Story 2 - A map that empties (Priority: P1)

1. **Given** a map of 200,000 keys, **When** they are all taken out, one by one, **Then** SC-003.
2. **Given** `a`, `b`, `c` and `d`, **When** `b` is taken out and put again, **Then** the walk gives `a c d b`.
3. **Given** a `Map<4, K, V>` that is full, **When** a key leaves and another enters, again and again, **Then** it never reports that it is full.

### User Story 3 - A sum that overflows (Priority: P1)

1. **Given** a loop that adds the items of a slice to a `u64` or a `u32`, **When** the total does not fit, **Then** the trap is `overflow`, at the line of the sum.
2. **Given** the same loop with an index that may trap, a `print` or a call, **Then** what comes first in the program still comes first.

### User Story 4 - Keys that come from outside (Priority: P1)

1. **Given** 50,000 keys chosen to fall in the same slot of the map of today, texts and integers, **When** they are put in a map, **Then** it takes at most twice as long as with 50,000 common keys.
2. **Given** two runs of one program, **Then** the walk of its maps gives the same order.

### Edge Cases

- A sum that overflows at the first item, at the last one, and when `break`, `continue` or `return` leaves the loop.
- The sum of a signed integer, which can pass the limit and come back: it keeps its check at each turn.
- `skip` with more items than there are; `limit(0)`; a chain kept in a variable and used twice; a closure that traps in the middle of a chain.
- A map whose first keys are always the ones that leave, as a queue; a map with an owner as the key or the value.
- The smallest `i64`; zero; each power of ten and the number before it.

## Requirements *(mandatory)*

- **FR-001**: Rules 1 to 5.
- **FR-002**: Each optimization has cases that run the edges of the rule it follows, including the line of the trap.
- **FR-003**: `BUG-049`: the refusal of a type nested in itself takes time that grows with its depth.
- **FR-004**: The alignment of loops in the release build is decided by measures, and the decision is written (IMP-063).
- **FR-005**: Rule 5, in the book too: Chapters 16 and 18, with their translations.

## Success Criteria *(mandatory)*

- **SC-001**: No program of `bench/` takes more than 1.05 times the version in Rust, in its release mode, with the median of `bench/run.py` on Linux.
- **SC-002**: At least four of the eight programs behind Rust today are ahead of it.
- **SC-003**: Taking 200,000 keys out of a map takes at most 2.5 times as long as 100,000, and no longer than twice the `HashMap` of Rust.
- **SC-004**: No program takes more than 3% longer than in `dev`.
- **SC-005**: The executable of no program of `bench/` grows by more than 10%.

## Assumptions

- The system gives a random number at the start of the program on Linux, macOS and Windows.
- A program outside `bench/` may still be slower than the one in Rust. The measures say nothing of what is not in the suite.
