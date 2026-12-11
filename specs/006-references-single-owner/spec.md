# Feature Specification: References and single owner

**Feature Branch**: `feat/006-references-single-owner`

**Created**: 2026-12-11

**Status**: Draft

**Input**: Stage 2 of the roadmap (`specs/roteiro.md`), with the language defined by the book in `docs/src/`: Chapters 5 to 8 (`ch05-palavras`, `ch06-dono-unico`, `ch07-ring-buffer`, `ch08-structs`) and the rotations `rotl` and `rotr` of Chapter 4. Backlog items FEAT-008 (slices and `str`), FEAT-009 (`ref` and `const ref` with the two rules of references), FEAT-010 (single owner and move), FEAT-011 (methods and named arguments) and FEAT-012 (`rotl` and `rotr`). The programs `probe` and `ring-buffer` run as the book shows.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Work with text and slices (Priority: P1)

A programmer reads a line from the keyboard into a buffer they own, looks at parts of it without copying, and passes text to functions that only read it. This is the `probe` of Chapter 5.

**Why this priority**: every program after Chapter 5 handles text, and `str` is a slice underneath. Nothing else in this stage works without slices.

**Independent Test**: the `probe` of Chapter 5, in each of its versions, prints the book's output for the book's input, and the slice examples of Chapter 6 print what the book says.

**Acceptance Scenarios**:

1. **Given** `str text = "write 5 1"` and the book's `count_words`, **When** the program runs, **Then** it prints `3 palavras`.
2. **Given** `u8[256] buffer = {}` and `str line = io.read_line(&buffer)`, **When** the user types `read 4`, **Then** `line.len()` is 6 and `line` shows `read 4`.
3. **Given** `u32[5] primes = { 2, 3, 5, 7, 11 }` and `const u32[] middle = primes[1..4]`, **When** `middle.len()` and `middle[0]` are printed, **Then** the output is `3` and then `3`.
4. **Given** `u32[] part = &primes[1..4]` and `part[0] = 13`, **When** `primes[1]` is printed, **Then** it is `13`.
5. **Given** `for (p in primes)`, **When** it runs, **Then** it prints the five elements in order.
6. **Given** a slice index that is only known at run time and is past the end, **When** it runs, **Then** trap `bounds`.

---

### User Story 2 - Lend values with `ref` and `const ref` (Priority: P1)

A programmer lets a function change a variable of the caller with `ref`, marked with `&` at the call, and lets it read a large value without a copy with `const ref`. The compiler refuses a call that hides a change, and a change through a read-only reference.

**Why this priority**: it is how functions change the caller's data from Chapter 5 on, and the book uses it on almost every page after.

**Independent Test**: `tally` and `keep` of Chapter 5 work, and the "Não compila" examples of Chapters 5 and 6 about `&`, `ref` and `const ref` are refused with the book's code and line.

**Acceptance Scenarios**:

1. **Given** `tally(ref usize lines, ref usize words, str line)` called as `tally(&lines, &words, line)`, **When** it runs, **Then** `lines` and `words` of `main` change.
2. **Given** `io.read_line(buffer)` without `&`, **When** it is compiled, **Then** `E0502` with the help `write \`&buffer\``.
3. **Given** `count_words(&line)`, a read-only argument passed with `&`, **When** it is compiled, **Then** `E0502`.
4. **Given** `void erase(const ref u8[16] text) { text[0] = 0; }`, **When** it is compiled, **Then** `E0505` with the help to declare the parameter as `ref`.
5. **Given** `keep(&last, last[0..last_len])`, **When** it is compiled, **Then** `E0501`, because `last` is lent for writing and for reading in the same call.
6. **Given** `swap(&t.hour, &t.minute)`, **When** it is compiled, **Then** it compiles; **Given** `swap(&t.hour, &t.hour)`, **Then** `E0501`.

---

### User Story 3 - References never outlive or watch a changed origin (Priority: P1)

A programmer keeps a reference into a buffer and then changes the buffer, or returns a reference to a local variable. The compiler refuses the program and explains, with notes, where the reference came from and where it is used again. A reference that is no longer used does not block anything.

**Why this priority**: it is the central promise of the language (Chapter 6), and the error the `probe` meets in Chapter 5.

**Independent Test**: the `probe` with `last` of Chapter 5 is refused with the book's message, and the version with `keep` runs with the book's output; the examples of Chapter 6 about origins behave as the book says.

**Acceptance Scenarios**:

1. **Given** the `probe` where `last = line` crosses loop iterations and `io.read_line(&buffer)` rewrites the buffer, **When** it is compiled, **Then** `E0501` on the `&buffer` of `read_line`, with the notes `` `last` has been a reference to `buffer` since line 46`` and `` `last` is used again on line 44``.
2. **Given** `str line = io.read_line(&buffer); io.println("{}", line.len()); buffer[0] = 'x';`, **When** it is compiled, **Then** it compiles; with the last two lines swapped, **Then** `E0501`.
3. **Given** `str make_greeting()` returning `local[0..n]` of a local array, **When** it is compiled, **Then** `E0504`; **Given** `str make_greeting(ref u8[] space)` returning `space[0..n]`, **Then** it compiles.
4. **Given** `str first_word(str text)` and `first_word(line)`, **When** the buffer behind `line` is changed while the result is still used, **Then** `E0501`, because the result's origin is `line`, and through it the buffer.
5. **Given** an `Alarm` with a `str label` taken from `io.read_line(&buffer)`, **When** it is returned from the function that owns `buffer`, **Then** `E0504` with `` `wake.label` refers to `buffer` ``.
6. **Given** `p.current = p.buffer[0..4]` in a struct `Parser`, **When** it is compiled, **Then** `E0509` with the help to store the position and the length.

---

### User Story 4 - Resources have a single owner and are moved (Priority: P2)

A programmer passes a resource, such as an open file, to a function. The resource moves to the function and is cleaned up when its new owner ends, exactly once. Using the old variable afterwards is refused.

**Why this priority**: the book teaches it in Chapter 6 and everything from Chapter 24 depends on it, but in this stage the only resources come from the standard library.

**Independent Test**: the `report`/`finish` example of Chapter 6 is refused with `E0503` and the note of the move; plain data (numbers, arrays, structs made of them) is copied, as the examples of Chapters 6 and 8 print.

**Acceptance Scenarios**:

1. **Given** `u8[4] a = { 1, 2, 3, 4 }; u8[4] b = a; b[0] = 9;`, **When** `a[0]` and `b[0]` are printed, **Then** the output is `1 9`.
2. **Given** `report(fs.File log)` that calls `finish(log)` and then `fs.write(&log, ...)`, **When** it is compiled, **Then** `E0503` on the second use, with the note `` `log` was moved into `finish` on line 9``.
3. **Given** a moved variable that receives a new value, **When** it is used after that, **Then** it compiles.
4. **Given** a struct with a resource field, **When** it is assigned to another variable, **Then** it is moved, not copied.

---

### User Story 5 - Structs with methods, and named arguments (Priority: P2)

A programmer writes the functions of a type inside its struct and calls them with a dot, with the dot supplying the `&` of a `ref` first parameter. A function inside the struct that does not take the type is called on the type name. A caller can name arguments to make a call clear. This is the `ring-buffer` of Chapter 7 and the `Time` of Chapter 8.

**Why this priority**: it completes the practice programs of the stage, and the book uses methods in every later chapter.

**Independent Test**: the `ring-buffer` of Chapter 7, in each of its versions, prints the book's output, and the `Time` examples of Chapter 8 print what the book says.

**Acceptance Scenarios**:

1. **Given** the final `ring-buffer` of Chapter 7 and the input `8`, **When** it runs, **Then** it prints the book's eight lines and `2 bytes perdidos`.
2. **Given** `push(&ring, 10);` whose `bool` result is not used, **When** it is compiled, **Then** `E0210` for each such call, all in the same run, with the help `` write `_ = push(...)` to discard it on purpose``; with `_ = push(&ring, 10);` it compiles.
3. **Given** `Time now = { .hour = 23, .minute = 50 }; now.advance(25);`, **When** it runs, **Then** it prints `0:15`.
4. **Given** `Time.from_minutes(750)`, **When** it runs, **Then** it is 12:30.
5. **Given** `set_alarm(&clock, .hour = 7, .minutes = 30)` where the parameter is `minute`, **When** it is compiled, **Then** `E0205` with the help `` there is a parameter named `minute` ``; `set_alarm(&clock, .minute = 30, .hour = 7)` compiles and is the same call as `set_alarm(&clock, 7, 30)`.
6. **Given** `NOON.advance(5)` on a `const` struct, **When** it is compiled, **Then** `E0208`.
7. **Given** two structs that both have a method `show`, **When** `ring.show()` and `now.show()` are called, **Then** each calls its own.

---

### User Story 6 - Rotations (Priority: P3)

A programmer rotates the bits of an integer with `x.rotl(n)` and `x.rotr(n)`.

**Why this priority**: small, and used by later chapters; Chapter 4 already mentions it.

**Independent Test**: the `rotl` example of Chapter 4 prints what the book says.

**Acceptance Scenarios**:

1. **Given** `u8 x = 0b1000_0001`, **When** `x.rotl(1)` is computed, **Then** it is `0b0000_0011`.
2. **Given** any integer type and any count, **When** `rotl` or `rotr` runs, **Then** it never raises a trap.

### Edge Cases

- A reference created inside a loop body and not used after the iteration does not block the next iteration (the `line` of Chapter 5).
- A reference stored in a variable declared outside the loop and used in a later iteration blocks changes to its origin in between (the `last` of Chapter 5).
- A variable moved in only one branch of an `if` counts as moved after the `if`.
- A variable moved inside a loop body and not reassigned before the next iteration is refused with `E0503`.
- A text literal is a `str` with no origin to watch: it can be stored anywhere (Chapter 6 and 8).
- A slice of a slice keeps the origin of the first one.
- A returned reference of a function with several reference parameters takes all of them as origin, the most cautious case (Chapter 6).
- Copying a reference (`str other = word;`) does not copy the data and gives the copy the same origin.
- A `{}` value of a struct with a `str` field has an empty text.
- A struct made only of plain data and `str` fields is copied, and the copy keeps the origins.
- A `ref` method cannot be called on a variable while a reference to it is still in use (`E0501`).
- A free function cannot be called with a dot, and a method cannot be called by its bare name.

## Clarifications

### Session 2026-12-11

- Q: Does stage 2 ship a minimal `std.fs` with a working `fs.File`, or only the type? → A: A minimal working `std.fs` (FR-023), so that moves and the single cleanup are tested with a real resource.
- Q: Is the removal of bounds checks promised in Chapter 6 part of stage 2? → A: Yes, the three cases (FR-052), so the risk prototype measures the real cost.

## Requirements *(mandatory)*

### Functional Requirements

**Slices and `str` (FEAT-008)**

- **FR-001**: The type `T[]` MUST be a slice of `T`: a view of consecutive elements owned by something else, with a length. `const T[]` MUST allow only reading.
- **FR-002**: `a[i..j]` on an array or slice MUST produce a read-only slice of the elements from `i` up to before `j`. `&a[i..j]` MUST produce a slice that allows changing the elements.
- **FR-003**: A slice MUST have `.len()` and indexing with `[]`. A position or range past the end MUST be compile error `E0401` when the compiler knows the numbers, and trap `bounds` otherwise.
- **FR-004**: A parameter of slice type MUST be written `const T[]` or `ref T[]`. A parameter written only `T[]` MUST be refused. An argument that is an array MUST be accepted where a slice is expected, as a slice of all its elements.
- **FR-005**: `for (x in a)` MUST go through the elements of an array or slice in order.
- **FR-006**: `str` MUST be a read-only slice of bytes that hold UTF-8 text (`const u8[]`). A text literal MUST be a `str` that lives for the whole program. `io.print` and `io.println` MUST format a `str` with `{}`.
- **FR-007**: `std.io` MUST offer `io.read_line(ref u8[] buffer)`, which reads one line from standard input without the line break into the buffer and returns a `str` into it, and `io.ask_str(str prompt, ref u8[] buffer)`, which writes the prompt and then does the same. A line longer than the buffer is cut to the buffer's size.

**References (FEAT-009)**

- **FR-010**: A parameter `ref T` MUST be the caller's variable, lent for reading and writing. The argument MUST be written with `&`. A missing `&` MUST raise `E0502` with the help `` write `&name` ``, and a `&` on an argument whose parameter is not `ref` MUST raise `E0502`.
- **FR-011**: A parameter `const ref T` MUST be the caller's value, lent for reading, passed with no mark. A change through it MUST raise `E0505` with the help to declare the parameter as `ref`.
- **FR-012**: Within one call, a value lent for writing MUST NOT also be lent for reading or writing by another argument (`E0501`, with a note on the other argument). Different fields of the same struct are different places.
- **FR-013**: Slices, `str`, `const ref` and `ref` are references. The compiler MUST track the origin of every reference: the variable, or the field of a variable, whose data it views. The origin passes through assignments, slices of slices, struct fields and function results.
- **FR-014**: A reference MUST NOT outlive its origin. Returning a reference, or a struct that holds one, whose origin ends with the function MUST raise `E0504`.
- **FR-015**: While a reference will still be used, its origin MUST NOT be changed except through that reference: a change, or a lending for writing, MUST raise `E0501`. The block ends at the last use of the reference, not at the end of its scope, and a use in a later loop iteration counts. The message MUST point at the change and carry the notes `` `X` has been a reference to `Y` since line N`` and `` `X` is used again on line M`` when the reference is a named variable.
- **FR-016**: The origin of a reference returned by a function MUST be all the reference parameters of that function, decided from the signature alone.
- **FR-017**: A struct MAY hold references in its fields, and then follows the rules of references with an origin per field. No annotation is needed on the type.
- **FR-018**: A field of a struct MUST NOT refer to another field of the same struct variable (`E0509`, with the help to store the position and the length).
- **FR-019**: All the rules of references MUST be checked at compile time and add nothing to the program that runs.

**Single owner and move (FEAT-010)**

- **FR-020**: Plain data (numbers, `bool`, arrays and structs made only of plain data and references) MUST be copied on assignment and when passed by value.
- **FR-021**: A resource (a value that needs cleanup at the end of its life, or a struct or array that contains one) MUST be moved on assignment and when passed by value. Using a moved variable MUST raise `E0503` with the note `` `X` was moved into `f` on line N`` (or `` moved to `y` `` for an assignment). Assigning a new value to a moved variable MUST make it valid again.
- **FR-022**: A resource MUST be cleaned up exactly once, when its owner reaches the end of its scope, and never when it has been moved out.
- **FR-023**: The first resource of the language MUST be `fs.File`, from a minimal `std.fs` module: `fs.open(path)` to read, `fs.create(path)` to write, `fs.write(ref fs.File file, str text)`, `fs.read_line(ref fs.File file, ref u8[] buffer)`, and closing done only by the end of the owner. A file that cannot be opened MUST stop the program with trap `io` and exit code 101, since optionals and errors arrive only in stage 3.

**Methods, named arguments and results (FEAT-011)**

- **FR-030**: A function declared inside a struct, after the fields, whose first parameter is the struct's type (by value, `const ref` or `ref`, written with the type's name or `Self`), MUST be a method, called as `value.name(...)`. The value before the dot MUST be the first argument, and the dot MUST supply the `&` when the first parameter is `ref`. The other arguments keep their own rules.
- **FR-031**: A function declared inside a struct whose first parameter is not the struct's type MUST be called on the type: `Type.name(...)`.
- **FR-032**: A method MUST only be called with a dot, and a free function MUST NOT be called with a dot.
- **FR-033**: Two structs MAY have methods with the same name. Two free functions with the same name in one module MUST raise `E0102`.
- **FR-034**: Inside a struct, `Self` MUST name the struct's type.
- **FR-035**: A `ref` method called on a `const` value MUST raise `E0208`, and on a variable with a reference still in use MUST raise `E0501`.
- **FR-036**: A call MAY name arguments with `.name = value`, after the positional ones, in any order. An unknown name MUST raise `E0205` with the help naming the closest parameter, and a parameter given twice or not given MUST raise `E0205`. A struct literal MAY appear wherever the type is known, such as in `return`.
- **FR-037**: Calling a function that returns a value and not using the result MUST raise `E0210` with the help `` write `_ = name(...)` to discard it on purpose``. `_ = expr` MUST evaluate the expression and discard the result. A `void` function is exempt.
- **FR-038**: Two values of the same struct type MUST be comparable with `==` and `!=`, equal when all fields are equal. For a `str` field, equality compares the bytes.
- **FR-039**: A `const` array of structs at module level MUST be built at compile time, checked in full (the exact number of rows, the field names), and placed in read-only memory.

**Rotations (FEAT-012)**

- **FR-040**: Every integer type MUST have the methods `rotl(n)` and `rotr(n)`, which rotate the bits by `n` modulo the width of the type and never raise a trap.

**Emitted C**

- **FR-050**: A `ref` or `const ref` MUST become a C pointer and a slice a pointer with a length. A `ref` parameter MUST be declared `restrict`, since the rules guarantee it does not overlap another parameter (Chapter 6).
- **FR-051**: A method MUST become a C function named with the module prefix, the type and the method (`clock_Time_advance`), and a struct MUST have no hidden fields.
- **FR-052**: The bounds check MUST be removed in the three cases Chapter 6 promises: a `for (x in a)`, an index masked to the size of a power-of-two array (`data[i & 63]` on 64 elements), and an index already guarded by a condition such as `if (i < a.len())`. This is part of stage 2, so the risk prototype measures the cost the book promises.

**The book**

- **FR-060**: The code blocks and terminal outputs of Chapters 5 to 8 MUST be extracted into acceptance cases, like Chapters 1 to 4, and behave as the book shows.

### Error codes

Codes added or first used by this feature, with the book's meaning (Appendix C):

| Code | Meaning |
| --- | --- |
| E0210 | A result that was not used |
| E0501 | A value changed while a reference to it is in use |
| E0502 | An argument that will be changed and was not passed with `&`, or `&` where nothing changes |
| E0503 | A value used after it was moved |
| E0504 | A reference that would outlive the value |
| E0505 | A change through a read-only reference |
| E0509 | A field that points to another field of the same struct |

### Key Entities

- **Slice**: a view of consecutive elements of an array owned elsewhere: where it starts, its length, and whether it may change them.
- **Reference**: a slice, a `str`, a `const ref` or a `ref`. It has an origin.
- **Origin**: the variable or field whose data a reference views. It is tracked through assignments, fields, slices and calls.
- **Owner**: the variable that holds a value; the value ends with it.
- **Resource**: a value that needs cleanup and is therefore moved, never copied.
- **Method**: a function inside a struct whose first parameter is the struct, called with a dot.

### Out of scope

`ref struct` and the `E0507` rule for public structs with references (Chapter 14, stage 5). Saying which parameter a returned reference comes from (`E0506`, `E0508`, Chapter 18, stage 4). `Drop` and user-defined resources (Chapter 24, stage 6). Tasks and `E0501` between tasks (stage 7). `enum`, optionals and errors (stage 3). Range analysis beyond FR-052.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every case of the new stage suite `tests/etapa-2/` and every case of `tests/etapa-1/` passes.
- **SC-002**: `probe` and `ring-buffer`, in every version the book shows, print the book's output line by line for the book's input.
- **SC-003**: Every "Não compila" example of Chapters 5 to 8 is refused with the book's code, on the book's line and column, and no refused program reaches the C compiler.
- **SC-004**: Every `pass/` and `trap/` case runs with no report under the C compiler's address and undefined-behaviour detectors, on Linux and macOS.
- **SC-005**: Every `pass/` case compiles with `-std=c11 -Wall -Wextra -Werror`.
- **SC-006**: For a program that uses only references and methods, the emitted C contains no instruction for the rules of references: its size and its instructions are those of the same program written with pointers by hand.
- **SC-007**: The suite passes on Linux, macOS and Windows in CI.

## Assumptions

- The book is the definition of the language. Where this specification and the book differ, the book wins, as in stage 1.
- Error messages follow the format of stage 1 (D14 of `specs/001-nucleo`).
- The struct features of Chapter 8 that stage 1 already has (literals by name, `{}`, nested structs, arrays of structs, `E0207`, `E0208`, refusal of positional literals) are kept and only checked again by the new cases.
- `io.read_line` at the end of input returns an empty `str`, which ends the `probe` loop like an empty line.
- A `str` field of a struct that comes from a text literal has no origin and does not tie the struct to anything.
- The numbers of lines and columns in the book's messages are those of the complete program the book shows at that point, as in stage 1.
