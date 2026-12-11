# Feature Specification: Integer bit methods

**Feature Branch**: `feat/002-bit-methods`

**Created**: 2026-12-10

**Status**: Implemented

**Input**: Chapter 4 of the book, section "Bits pelo nome" (`docs/src/ch04-conceitos-comuns.md`): every integer type has the methods `bit`, `with_bit`, `field` and `with_field`. Backlog item FEAT-050, release v0.1.0. Builds on `specs/001-nucleo`.

## Clarifications

### Session 2026-12-10

The book (Chapter 4) defines the four methods, bit 0 as the least significant, and checking positions like an array index and values with the same rule. The author confirmed the points it does not settle:

- Q1. Positions and widths take any integer type; a negative one is out of range. → FR-003
- Q2. A `with_field` value known only at run time that does not fit is trap `convert`; a position out of range stays trap `bounds`. → FR-005
- Q3. A field of width 0 is out of range: `E0401` or trap `bounds`. → FR-004
- Q4. On signed types, `field` returns the raw bits without sign, and the `with_field` value must be within `0 .. 2^width - 1`. → FR-001, FR-005
- Q5. Inside `wrap(...)` and `sat(...)` the methods are still checked. → FR-004, FR-005
- Q6. A method that does not exist on an integer is `E0207`. → FR-008

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Read and change bits by name (Priority: P1)

A person reads or changes some bits of an integer without writing masks and shifts by hand.

**Why this priority**: It is the whole feature; Chapter 4 shows it, and Chapters 29, 30 and 32 build on it.

**Independent Test**: The Chapter 4 example compiles and gives `true`, `5` and `0b0010_0010`.

**Acceptance Scenarios**:

1. **Given** `u8 status = 0b0101_0010;`, **When** `status.bit(1)` runs, **Then** it is `true`.
2. **Given** the same `status`, **When** `status.field(4, 3)` runs, **Then** it is `5`, of type `u8`.
3. **Given** the same `status`, **When** `status = status.with_field(4, 3, 2);` runs, **Then** `status` is `0b0010_0010`.
4. **Given** `u8 x = 0;`, **When** `x.with_bit(3, true)` runs, **Then** it is `8`, and `x` is unchanged.

### User Story 2 - Positions and values are checked (Priority: P1)

A position the type does not have, or a value that does not fit the field, never silently produces a wrong number.

**Why this priority**: Checking is the reason the methods exist instead of masks.

**Independent Test**: Cases in `fail/` and `trap/` for each rule.

**Acceptance Scenarios**:

1. **Given** `u8 s` and `s.bit(8)` written in the program, **When** it is compiled, **Then** error `E0401`.
2. **Given** `u8 s`, a variable `i` that is 8 at run time and `s.bit(i)`, **When** it runs, **Then** trap `bounds`.
3. **Given** `s.field(6, 3)` on a `u8` (bits 6 to 8), **When** it is compiled, **Then** error `E0401`.
4. **Given** `s.with_field(4, 3, 9)`, **When** it is compiled, **Then** error `E0214`: 9 does not fit in three bits.
5. **Given** a value only known at run time that does not fit the field, **When** it runs, **Then** trap `convert`.

### Edge Cases

- A field of width 0 is error `E0401` when written, trap `bounds` at run time (Q3).
- A field as wide as the type, such as `x.field(0, 32)` on a `u32`: allowed, returns `x` (on a signed type too: its raw bits are `x` itself).
- Signed types: `field` returns the raw bits, without sign: `i8` -1 `.field(4, 4)` is 15. A `with_field` value must be within `0 .. 2^width - 1` (Q4).
- Inside `wrap(...)` and `sat(...)` the methods are still checked: those forms reach only operators (Q5).
- A negative position, such as `x.bit(-1)`: `E0401` when written, trap `bounds` at run time, like an array index.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Every integer type `T` MUST have the methods `bit(pos) -> bool`, `with_bit(pos, bool) -> T`, `field(start, width) -> T` and `with_field(start, width, value) -> T`. Bit 0 is the least significant.
- **FR-002**: The methods MUST NOT change the value they are called on; `with_bit` and `with_field` return a new value.
- **FR-003**: Positions and widths take any integer type, like an array index; a negative one is out of range (Q1).
- **FR-004**: A position outside the type (`pos >= bits of T`, a negative position, a field of width 0, or a field with `start + width > bits of T`) MUST be error `E0401` when it is a constant, and trap `bounds` when it is known only at run time.
- **FR-005**: A `with_field` value outside `0 .. 2^width - 1` MUST be error `E0214` when it is a constant, and trap `convert` when it is known only at run time (Q2). The value has the type `T`.
- **FR-006**: In the generated C, each method MUST become the mask and shift a person would write, through the runtime, with no undefined behaviour (emission profile of `specs/001-nucleo` FR-053).
- **FR-007**: Operands MUST be evaluated from left to right: the receiver, then the arguments in order.
- **FR-008**: A method that does not exist on an integer, such as `x.bits(1)`, MUST be error `E0207`, as for a field that does not exist (Q6), and a wrong number or type of arguments MUST be `E0205`.

### Key Entities

- **Method call on an integer**: receiver, method name and arguments; checked in phase 3 and emitted as a runtime call.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The Chapter 4 example of "Bits pelo nome" is extracted from the book and passes in the suite with the output it shows.
- **SC-002**: Every rule of FR-004 and FR-005 has a case in `fail/` and in `trap/`, all passing with warnings as errors and with the sanitizers.
- **SC-003**: The uses in Chapters 29, 30 and 32 parse and type-check once their other features exist (not tested in this feature).

## Assumptions

- The book defines the behaviour (ADR 0004). Where it is silent, the Clarifications decide it.
- `rotl` and `rotr` stay in FEAT-012 (stage 2), as D24 of `specs/001-nucleo` decided.
