# Feature Specification: Counting bits

**Feature Branch**: `feat/032-counting-bits`

**Created**: 2026-12-27

**Status**: Approved

**Input**: The plan the owner approved on 2026-12-27 (`docs/plans/grizzly_counting_bits.md`), release v0.7.0:

- **FEAT-119**: every integer type counts its bits with `trailing_zeros`, `leading_zeros` and `count_ones`.
- **IMP-093**: the map with an allocator, taken up again with control bytes once the search can find a byte in one instruction.

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first.

## What the book promises and what exists today

Chapter 4 gives every integer type six bit methods: `bit`, `with_bit`, `field`, `with_field`, `rotl` and `rotr`. None finds where the first bit set is or how many are set. The prototype of the map with control bytes (branch `feat/032-map-control-bytes`) spent 17 of the 66 instructions of a search finding which byte of a group agreed, with tests and shifts, where Blood, Rust and Go use one instruction of the processor.

## Clarifications

### Session 2026-12-27 (confirmed by the owner with the approval of the plan)

- The three methods come first, as a change to the language of their own; the map is measured after them and goes on only if it is at or under today's map in every part.
- The acceptance case `p32_a_map_with_no_memory_to_grow` pins the sizes of today's blocks; whether it changes is the owner's to decide when the map is measured.

## The rules

1. Every integer type has `x.trailing_zeros()`: how many bits are off below the lowest bit that is on.
2. Every integer type has `x.leading_zeros()`: how many bits are off above the highest bit that is on.
3. Every integer type has `x.count_ones()`: how many bits are on.
4. The three take no argument and give a `u32`.
5. The three never fail. Of zero, `trailing_zeros` and `leading_zeros` give the width of the type and `count_ones` gives 0.
6. A signed value is counted by the bits it is stored with.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The first bit set (Priority: P1)

Someone who keeps a set of flags in an integer asks which is the lowest one set and walks the set from there, without a loop over every bit.

**Independent Test**: `tests/etapa-1/pass/p18_counting_bits.grz` prints the three counts for every width, for zero, for the top bit alone and for every bit set, and walks the bits of a mask.

### User Story 2 - A mistake is caught (Priority: P1)

Someone who calls a method on a value that is not an integer, gives it an argument or puts the result in a smaller type gets an error that names the line.

**Independent Test**: the three cases in `tests/etapa-1/fail/`.

### User Story 3 - The map with control bytes (Priority: P2)

A program that fills, searches and empties a map on the heap runs at or under the time of today's map, and nearer Blood's.

**Independent Test**: map_lookup and its parts (puts growing, puts with the room reserved, the whole program with the room reserved) on a hosted runner, beside Blood and Rust.

### Edge Cases

- Zero, in every width, `usize` included.
- The lowest value of a signed type, whose only bit is the top one.
- A value only known at run time.

## Requirements *(mandatory)*

- **FR-001**: Rules 1 to 6 are in the book, Chapter 4, with their translations.
- **FR-002**: The compiler accepts the three methods on every integer type and gives them the type `u32`.
- **FR-003**: The generated C becomes one instruction of the processor where it has one, with Clang and with GCC.
- **FR-004**: A case in `pass/` covers every width, and cases in `fail/` cover what is refused.
- **FR-005**: The editor completes the three methods and explains them.
- **FR-006**: The map with control bytes is merged only if it is at or under today's map in every part measured.

## Success Criteria *(mandatory)*

- **SC-001**: The case of rules 1 to 6 passes on Linux, macOS and Windows, with Clang and with GCC, under the sanitizers.
- **SC-002**: A program that uses none of the three methods gives the same C as before.
- **SC-003**: The search of the map with control bytes costs fewer instructions than the 66 of the prototype.

## Assumptions

- Clang and GCC are the C compilers Grizzly supports; both have the three builtins.
