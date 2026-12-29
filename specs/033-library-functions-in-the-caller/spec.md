# Feature Specification: Library functions in the caller

**Feature Branch**: `feat/033-library-functions-in-the-caller`

**Created**: 2026-12-27

**Status**: Approved

**Input**: The plan the owner approved on 2026-12-27 (`docs/plans/grizzly_library_functions_in_the_caller.md`), release v0.7.0:

- **IMP-093**: the map with an allocator; its lookups are placed in the caller.
- **IMP-094**: the fast path of appending to a text, measured next with the same mark.

The language and the book do not change.

## What exists today

After the heap that keeps its memory (ADR-0059), map_lookup takes Grizzly 0.053 s on a hosted runner against 0.037 s for Blood. With the room reserved, the lookups of each round cost Grizzly about three times what they cost Blood: `get` is a call the C compiler does not place in its caller. The map with control bytes was measured again with `trailing_zeros` and stopped (IMP-093): faster growing, slower with the room reserved.

## Clarifications

### Session 2026-12-27 (confirmed by the owner with the approval of the plan)

- The control bytes stop; the lookup of today's map goes into its caller.
- The mark is the library's alone and is not part of the language.
- The texts follow with the same mark, in a pull request of their own.

## The rules

1. A function of the standard library marked `@inline` is placed by the C compiler in every caller, in the build of a release, with Clang and GCC.
2. In the development build the mark does nothing.
3. In a program, `@inline` is not an attribute (`E0217`), on a function and on a method.
4. A function stays marked only where the suite measures a gain and no program grows by more than a few percent.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A lookup costs its instructions (Priority: P1)

A program that looks keys up in a map on the heap runs faster with no change to its source.

**Independent Test**: map_lookup on a hosted runner, beside Blood and Rust, before and after; the output of every program of the suite is unchanged.

### User Story 2 - The mark is not the program's (Priority: P1)

Someone who writes `@inline` in a program gets the error of an unknown attribute, with the line.

**Independent Test**: `tests/etapa-6/fail/f100_inline_is_the_library_s_mark.grz`.

### Edge Cases

- A marked function called through its form that takes the line of the caller (`_at`).
- The development build and the debugger: the marked functions stay whole.
- GCC, which gains less than Clang.

## Requirements *(mandatory)*

- **FR-001**: The library's `@inline` reaches the generated C as `GRZ_INLINE` (rule 1), on both forms of a function.
- **FR-002**: `GRZ_INLINE` is empty in the development build and with other C compilers (rule 2).
- **FR-003**: `@inline` in a program is `E0217`, on a function and on a method (rule 3).
- **FR-004**: The lookups of the map with an allocator are marked.
- **FR-005**: The whole suite is measured on a hosted runner beside Blood and Rust, with the size of each executable (rule 4).

## Success Criteria *(mandatory)*

- **SC-001**: map_lookup is faster than before on a hosted runner, and no other program is slower beyond the noise of the runner.
- **SC-002**: No executable of the suite grows by more than 5%.
- **SC-003**: The acceptance suite passes on Linux, macOS and Windows, with Clang and GCC, under the sanitizers.

## Assumptions

- Clang and GCC are the C compilers Grizzly supports; both have the instruction.
