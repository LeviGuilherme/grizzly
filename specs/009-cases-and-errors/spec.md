# Feature Specification: Cases and errors

**Feature Branch**: `feat/009-cases-and-errors`

**Created**: 2026-12-13

**Status**: Draft

**Input**: The language part of stage 3 of the roadmap (`specs/roteiro.md`), release v0.3.0, with the language defined by the book in `docs/src/`: Chapters 9 to 12 (`ch09-command-parser`, `ch10-enums`, `ch11-config-reader`, `ch12-erros`). Backlog items FEAT-014 (enums with data and exhaustive `switch`), FEAT-015 (optionals and error unions with `try`), FEAT-016 (`defer`, `checked` and `panic`) and FEAT-017 (contracts with `where` and ranged types). The programs `command-parser` and `config-reader` run as the book shows. `@test`, `grizzly test` and `grizzly fmt` are the third plan of the stage, not this one.

## Clarifications

### Session 2026-12-13

- Q: Do the functions of `std.fs` now return `T!fs.Error`, as Chapter 12 shows, or keep trap `io` in this stage? → A: Follow the book: they return `T!fs.Error` now; the stage 2 cases that open files change to handle the error, and an ADR records the change of a rule an earlier release shipped. Planning found that Chapter 6 calls `fs.write` without handling a result, so following the book means `fs.open`, `fs.create` and `fs.read_line` return errors and `fs.write` keeps trap `io` (to be confirmed at plan approval).
- Q: Does the trap handler `on_trap` with `std.trap` arrive in this stage or in stage 8 with the microcontroller targets? → A: Stage 8; a backlog item for v0.8.0 records it, and its examples in Chapter 12 are not cases here.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Model a closed set of cases (Priority: P1)

A programmer describes a value that is exactly one of several possibilities with an `enum`, some of them carrying data, and handles every possibility with a `switch` the compiler checks for completeness. This is the `command-parser` of Chapter 9.

**Why this priority**: enums and `switch` carry the rest of the stage: optionals and errors are examined with the same patterns, and both programs of the stage are built on them.

**Independent Test**: every version of the `command-parser` of Chapter 9 prints the book's output for the book's input, and the "Não compila" examples of Chapters 9 and 10 are refused with the book's code and line.

**Acceptance Scenarios**:

1. **Given** `enum Command { On, Off, Status }` and a `switch` over it with the three cases, **When** the program runs, **Then** each command runs exactly its case, with no fall-through and no `break`.
2. **Given** the same `switch` after `Toggle` is added to the enum, **When** it is compiled, **Then** `E0601` on the `switch`, naming the missing variant.
3. **Given** `enum Event { Tick, Key(u8 code), Move(i16 dx, i16 dy) }`, **When** `case Event.Move(dx, dy)` matches, **Then** `dx` and `dy` hold the variant's data, only inside that case.
4. **Given** `case Command.Level(0)` after `case Command.Level(percent)`, **When** it is compiled, **Then** `E0603` on the second case.
5. **Given** a `switch` over a `str` or an integer with `case "on":`, `case 200:` and `default`, **When** it runs, **Then** the matching case runs; without `default`, `E0601`.
6. **Given** `if (event is Event.Key(code) && code >= '0')`, **When** it runs, **Then** `code` is usable in the rest of the condition and in the block.
7. **Given** `enum Baud : u32 { Slow = 9600, Fast = 115200 }`, **When** `u32(Baud.Fast)` and `Baud.from(9600)` run, **Then** they give 115200 and a `Baud?` holding `Baud.Slow`; `Baud.from(7)` gives `none`.
8. **Given** an enum with methods after its variants, **When** `cmd.name()` and `Command.parse(line)` are called, **Then** they work as struct methods do (Chapter 8).

---

### User Story 2 - Say that a value may be missing (Priority: P1)

A programmer returns `T?` from a function that may have nothing to give, and the compiler refuses every use of the value before it is checked with `is some`, `else` or `switch`.

**Why this priority**: it replaces C's null pointers and magic values, and the `command-parser` needs it to say a line was not understood.

**Independent Test**: the optional examples of Chapter 10 compile, run and are refused as the book says, including the `Ring.pop` that returns `u8?`.

**Acceptance Scenarios**:

1. **Given** `u8? level = parse_percent("40"); u8 half = level / 2;`, **When** it is compiled, **Then** `E0602` on `level`.
2. **Given** `while (ring.pop() is some value)`, **When** it runs, **Then** it prints every element and stops when the ring is empty.
3. **Given** `u8 level = parse_percent(text) else 50;`, **When** `text` is not a number, **Then** `level` is 50.
4. **Given** an `else` block that does not leave with `return`, `break` or `continue`, **When** it is compiled, **Then** it is refused.
5. **Given** `struct Alarm { Time at; Time? snooze; }` created with `{}`, **When** `snooze == none` is tested, **Then** it is true.
6. **Given** a `str?`, **When** the size of the type is taken in the generated C, **Then** it is the size of a `str` (the null address stands for `none`).

---

### User Story 3 - Return errors and pass them on (Priority: P1)

A programmer declares the ways a function can fail as an `enum`, returns `T!E`, passes errors on with `try`, resolves them in place with `try ... else`, and examines them with `is err` and `switch`. This is the `config-reader` of Chapter 11.

**Why this priority**: it is the stage's second program and the language's answer to C's ignorable return codes.

**Independent Test**: every version of the `config-reader` of Chapter 11 prints the book's output for the book's input, and the "Não compila" examples of Chapters 11 and 12 are refused with the book's code and line.

**Acceptance Scenarios**:

1. **Given** the complete `config-reader`, **When** it reads the book's six lines, **Then** it prints the book's output, and no line with an error changes `settings`.
2. **Given** `settings.baud = parse_number(value);` without `try`, **When** it is compiled, **Then** `E0604` on the call.
3. **Given** `try` in a `void main()`, **When** it is compiled, **Then** `E0605` with the help to declare `void!ConfigError main()`.
4. **Given** `enum ConfigError { ..., File(fs.Error cause) }` and `try fs.open(path)` in a function returning `void!ConfigError`, **When** the file is missing, **Then** the error returned is `ConfigError.File(fs.Error.NotFound)`; without such a variant, the `try` does not compile.
5. **Given** `void!ConfigError main()` and an error that reaches its end, **When** the program runs, **Then** it writes `error: ConfigError.File(fs.Error.NotFound)` and one `at <file>:<line> in <function>` line per `try` it passed through, to standard error, and exits with code 1.
6. **Given** `apply_line(&settings, line);` with its result ignored, **When** it is compiled, **Then** `E0210`.
7. **Given** `switch` with `case ok baud`, `case err ConfigError.TooBig` and `case err _`, **When** it runs, **Then** the most specific matching case runs.

---

### User Story 4 - Clean up, catch overflow as a value, and stop on a defect (Priority: P2)

A programmer schedules cleanup with `defer`, turns an arithmetic overflow into an optional with `checked`, and stops the program with `panic` when something that should never happen does.

**Why this priority**: they complete the error model of Chapter 12; `checked` is in the `config-reader`.

**Independent Test**: the `defer`, `checked` and `panic` examples of Chapters 11 and 12 behave as the book shows.

**Acceptance Scenarios**:

1. **Given** `wave.busy = true; defer wave.busy = false;` and two `try` that may leave early, **When** either leaves, **Then** `busy` is `false` again.
2. **Given** several `defer` in one block, **When** the block ends, **Then** they run in reverse order; a trap runs none of them.
3. **Given** `checked(value * 10 + digit) else { return ConfigError.TooBig; }`, **When** the result does not fit, **Then** the function returns `TooBig` and no trap happens.
4. **Given** `panic("digit_value: not a digit")`, **When** it runs, **Then** the program writes `trap: panic at <file>:<line>: digit_value: not a digit` and exits with code 101.
5. **Given** `try parse_number("115200") else { panic("..."); }`, **When** it is compiled, **Then** the result is a `u32`.

---

### User Story 5 - Write what a function requires and what a type holds (Priority: P2)

A programmer writes a contract with `where` on a function and declares ranged types such as `type Percent = u8 in 0..101;`. Calls the compiler can see are checked when compiling; the others are checked when the function is entered. Inside, the compiler relies on the range to remove checks.

**Why this priority**: it closes Chapter 12 and feeds the check elimination measured by the risk prototype.

**Independent Test**: the contract and range examples of Chapter 12 are accepted, refused or trap as the book says.

**Acceptance Scenarios**:

1. **Given** `u8 double(u8 percent) where percent <= 100` called as `double(150)`, **When** it is compiled, **Then** `E0214` on the argument, with a note pointing at the contract.
2. **Given** the same call with a value known only at run time that breaks the contract, **When** it runs, **Then** trap `contract`, reported at the line of the call.
3. **Given** `percent * 2` inside `double`, **When** the C is generated, **Then** no overflow check remains for it.
4. **Given** `type Percent = u8 in 0..101;` and `Percent done = 150;`, **When** it is compiled, **Then** `E0214`.
5. **Given** `Percent(x)` with `x` out of range at run time, **When** it runs, **Then** trap `convert`; `Percent.sat(x)` stops at the edge of the range.
6. **Given** `type Slot = usize in 0..8;` and `table[slot]` on a `u32[8]`, **When** the C is generated, **Then** no bounds check remains for it.
7. **Given** a ranged type that does not include zero, **When** a variable of it is declared with `{}`, **Then** it is refused, as Chapter 8 says.

### Edge Cases

- A `switch` over an enum with a `default` that hides a new variant: it compiles, as the book allows; the book's advice is not enforced.
- Patterns nested inside `ok`, `err` and `some` (`case err ConfigError.TooBig`).
- `try` over a chain where several calls may fail (`try fs.open(path).read_line(&buffer)`): the first failure returns.
- An enum whose variants carry other enums, optionals or values that own resources (an `fs.File`): it is moved, not copied, and its owned data is dropped once, by whichever case holds it.
- An optional of an optional, or an optional of an error union: [assumed refused unless the book shows it; see Assumptions].
- A `defer` inside a loop runs at the end of each iteration's block.
- A `return` value computed before the `defer` statements of the block run.
- `checked` around an expression with no arithmetic that can overflow.
- A contract whose condition calls a function that cannot run at compile time.
- `T!E` where `E` is not an enum: allowed only if the book allows it.

## Requirements *(mandatory)*

### Functional Requirements

**Enums and `switch` (FEAT-014)**

- **FR-001**: `enum` MUST declare a type with named variants; values are written `Type.Variant`; `{}` gives the first variant; an enum is not a number and refuses arithmetic.
- **FR-002**: An enum MAY declare an integer type and a value per variant (`enum Baud : u32`); `u32(Baud.Fast)` MUST convert without failing, and `Baud.from(n)` MUST return `Baud?`.
- **FR-003**: A variant MAY carry data declared like parameters; a value is written `Type.Variant(args)`; the data is reachable only through a pattern.
- **FR-004**: An enum is copied when all its data is copied, and moved otherwise, under the rules of Chapter 6.
- **FR-005**: An enum MAY have methods after its variants, with the rules of Chapter 8.
- **FR-006**: `switch` MUST run exactly one case, never fall through, accept a single statement after `:` or a block, and accept several patterns in one `case` separated by commas.
- **FR-007**: A `switch` MUST handle every value: every variant of an enum, `some` and `none` of an optional, `ok` and `err` of an error union, or a `default` for integers and text; otherwise `E0601`.
- **FR-008**: Patterns MUST support variant names with bindings, fixed values, `_`, `some`, `none`, `ok` and `err`, nested; cases are tried in order; a case that an earlier one already covers is `E0603`.
- **FR-009**: `x is <pattern>` MUST be a `bool` condition whose bindings are usable in the rest of the condition (after `&&`) and in the block it guards.
- **FR-010**: An enum without data MUST be emitted as a small integer, and one with data as a tag followed by a union, as the book's "No C gerado" shows.

**Optionals and error unions (FEAT-015)**

- **FR-011**: `T?` MUST hold a `T` or `none`; a `T` is accepted where a `T?` is expected; using a `T?` as a `T` is `E0602`; `{}` of an optional is `none`; `x == none` tests for absence.
- **FR-012**: `opt else value` and `opt else { ... }` MUST give a `T`; the block MUST leave with `return`, `break` or `continue` (or `panic`).
- **FR-013**: An optional of a reference type (`str?`, slices) MUST use the null address for `none` and take no extra space.
- **FR-014**: `T!E` and `void!E` MUST hold a value or an error; a `T` or an `E` is accepted in `return`; using a `T!E` as a `T`, or dropping it, is `E0604` (or `E0210` for an ignored call result, as in Chapter 7).
- **FR-015**: `try e` MUST give the value or return the error from the current function; it applies to the whole expression after it; in a function that cannot return that error it is `E0605`.
- **FR-016**: When the current function's error enum has exactly one variant carrying the received error type, `try` MUST wrap the error in it; otherwise the `try` MUST be refused.
- **FR-017**: `try e else value` and `try e else { ... }` MUST resolve the error in place, with the block rules of FR-012.
- **FR-018**: `main` MAY return `void!E`; an error that reaches its end MUST be written to standard error as `error: <value>` followed by one `at <file>:<line> in <function>` line per `try` it passed through, and the program MUST exit with code 1.
- **FR-019**: `fs.open` and `fs.create` MUST return `fs.File!fs.Error` and `fs.read_line` MUST return `str!fs.Error`, as Chapter 12 shows, instead of trap `io`; `fs.Error` is an enum of the standard library with `NotFound` among its variants; `fs.write` keeps trap `io`, as Chapter 6 calls it without handling a result. The stage 2 cases that call the changed functions MUST change to handle the error, under an ADR that records the change.

**`defer`, `checked` and `panic` (FEAT-016)**

- **FR-020**: `defer <statement>` MUST run the statement at the end of the enclosing block, on every exit (end, `return`, `break`, `continue`, `try`), in reverse order of writing; a trap MUST run none.
- **FR-021**: `checked(e)` MUST evaluate integer arithmetic in `e` without trap `overflow` and give `T?`, `none` when any operation does not fit.
- **FR-022**: `panic("text")` MUST stop the program with trap `panic`, writing `trap: panic at <file>:<line>: <text>` and exit code 101; it ends a block for the rules of FR-012 and the "returns on every path" check.
- **FR-023**: The trap handler `on_trap` and `std.trap` are NOT part of this stage; they arrive in stage 8 with the microcontroller targets, and the Chapter 12 examples that use them are not extracted as cases until then.

**Contracts and ranged types (FEAT-017)**

- **FR-024**: A function MAY declare `where <condition>` after its parameters, over parameters, constants and functions that can run at compile time, joined with `&&`.
- **FR-025**: A call whose arguments the compiler knows and that breaks a contract MUST be `E0214` with a note at the contract; otherwise the contract MUST be checked when the function is entered, and a failure is trap `contract` reported at the line of the call.
- **FR-026**: Inside the function the compiler MUST use the contract's ranges to remove overflow and bounds checks.
- **FR-027**: `type Name = <integer type> in <lo>..<hi>;` MUST declare a ranged type: a constant out of range is `E0214`; `Name(x)` converts with trap `convert`; `Name.sat(x)` saturates at the range; a value converts to the base type without writing; arithmetic is done in the base type.
- **FR-028**: A ranged type used as an index whose range fits the array MUST remove the bounds check; a ranged type without zero MUST refuse `{}`.

**The book and the suite**

- **FR-029**: `docs/tools/extract_cases.py` MUST extract Chapters 9 to 12, and every extracted case MUST pass, in Portuguese and in the three translations.
- **FR-030**: Every new rule MUST have a case in `tests/etapa-3/pass/` and one in `tests/etapa-3/fail/` (or `trap/`), checking the code and line of an error, never its text.
- **FR-031**: The `command-parser` and `config-reader` MUST run as the book shows, line by line, also with the C compiler's memory detectors on.
- **FR-032**: Appendix C and Appendix E (grammar) MUST list what this stage adds; the grammar checker MUST parse every block of Chapters 9 to 12.

### Key Entities

- **Enum type**: name, optional integer representation, variants (name, data fields, optional fixed value), methods.
- **Optional type** `T?` and **error union** `T!E`: a value of `T` or `none`, a value of `T` or an error of `E`.
- **Pattern**: variant with sub-patterns, fixed value, binding, `_`, `some`, `none`, `ok`, `err`.
- **Contract**: condition attached to a function; **ranged type**: base integer type and range.
- **Error path**: the list of `try` locations an error passed through on its way to `main`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every version of the `command-parser` and the `config-reader` in Chapters 9 and 11 prints the book's output, line by line, for the book's input.
- **SC-002**: Every code block of Chapters 9 to 12 is accepted, refused with the book's code and line, or stops with the book's trap, in all four languages of the book.
- **SC-003**: Every new rule has a passing and a failing case in `tests/etapa-3/`, and the whole suite passes with warnings as errors and with the memory detectors on, on Linux, macOS and Windows.
- **SC-004**: The C generated for an enum with data and for a `try` is what the book's "No C gerado" sections describe: a tag and a union, an `if` and a `return`.
- **SC-005**: A contract or a ranged type removes at least the overflow and bounds checks the book's examples promise (`percent * 2`, `table[slot]`), visible in the generated C.

## Assumptions

- The language is what the book says (ADR-0004). Where the book is silent, the plan picks the narrowest reading and records it; a gap that changes the language goes to the author before the code.
- `grizzly check --traps` belongs to stage 8 (FEAT-044), as the roadmap says; Chapter 12's console output for it is not a case here.
- The error path of FR-018 is written by the development build. If the optimized build (`--release`, backlog IMP-009) arrives in this release, it writes only the first line, as Chapter 12 says; the path costs nothing there.
- Optionals of optionals and optionals of error unions are refused until the book shows them.
- `T!E` requires `E` to be an enum, as every example of the book declares one.
- The improvement IMP-004 (the trap marked as a cold path) and the adjustment ADJ-001 (the cost target in `TECH_SPEC.md`) are in v0.3.0 too, but are delivered on their own, not in this plan.
