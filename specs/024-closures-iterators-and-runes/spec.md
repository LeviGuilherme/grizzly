# Feature Specification: Closures, iterators and runes

**Feature Branch**: `levix/project-thread-ohu5wk`

**Created**: 2026-12-24

**Status**: Approved

**Input**: The second of the five plans of stage 6 of the roadmap (`specs/roteiro.md`), release v0.6.0:

- **FEAT-031**: `fn` types, closures and `Closure<F, N>`.
- **FEAT-032**: iterators, with the formats and the reading by blocks that complete `hex-dump` (FR-009 of `specs/023-text-promise-and-program-arguments`).
- **FEAT-096**: walk a text letter by letter, with the type `rune`.

The book in `docs/src/` stays the source of truth (ADR-0004). Chapters 21 and 22 already describe most of this plan; the rules below fill what they leave open, and the book changes first.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| `bool fn(u8)` as the type of a variable, a parameter and a field; the name of a function as a value | Ch. 21, 22 | `E0002`: the parser does not know the type |
| `b => b == newline`, which captures by borrowing; `[n] x => x + n` in a `Closure<F, N>` | Ch. 21, 22 | `E0002` |
| `usize count<F: bool fn(u8)>(...)`, one version per function given | Ch. 22 | `E0002` |
| `interface Iterator<T>`, with parameters | Ch. 21, 22 | `E0002`: an interface has no parameters |
| Methods with a body inside an interface | Ch. 18, 22 | `E0217`, "not in this stage" |
| `for` over any type that is an `Iterator<T>` | Ch. 21, 22 | Ranges, arrays, slices and lists only |
| `filter`, `map`, `limit`, `skip`, `any`, `all`, `find`, `count`, `iter()` and `List.add_all` | Ch. 22, 24 | Do not exist |
| `from(it.rest)` | Ch. 18, 22 | Works |
| `file.read(&block)` | Ch. 21 | `fs.File` has no `read` |
| `{b:x}`, `{b:02x}`, `{offset:08x}`, `{b:c}` | Ch. 21 | `E0205`: only a name goes inside the braces |
| Walking the letters of a text | Nowhere | `for (c in s)` gives bytes, and `'ã'` is `E0001` |

Not in this plan:

- `s.words()`, `s.split(sep)` and `s.lines()` (IMP-033), and what a letter is (FEAT-100): the third plan, with the other functions of text. They use the iterators of this one.
- Pools, `Drop`, `Linear`, `@pure` and `@changes` on a `fn` type (ADJ-002): the fourth plan.
- `from(...)` written in a `fn` type: rule 6 is safe without it, and it can be added later without breaking a program.

## Clarifications

### Session 2026-12-22 (recorded in FEAT-096)

- Q: What are the names of the type of a letter and of the walk? → A (owner): `rune`, 32 bits, and `s.runes()`.

### Session 2026-12-24 (confirmed by the owner with the approval of the plan)

- Q: Is a `Closure<F, N>` copied, and does it change what it carries? → A: it is moved, never copied, and what it carries is only read (rules 10 and 11).
- Q: What does `{b:c}` write for a byte from 128 up, which is not a letter by itself? → A: `�`, without a trap (rule 27).
- Q: How is a letter written, made from a number and added to a text? → A: `'ã'`, `rune.from(n)`, which gives `rune?`, and `t.push(r)` (rules 20 to 24).

## The rules

### Functions as values

1. `R fn(A, B)` is a type, with the modes `ref` and `const ref` of a parameter, and `R!E` as a result. It is accepted for a variable, a parameter, a field, the element of an array, a slice or a list, and the argument of a template. As it may hold a closure, a struct with a `fn` field is a struct with references: a public one is declared `pub ref struct` (`E0507`, Chapter 14).
2. The name of a function without parentheses is a value of that type, also with its module (`crc.update`) and with its type (`Time.advance`). The parameters, their modes and the result must be equal; otherwise it is `E0205`. The name of a template is accepted when the expected type decides its parameters.
3. A function with a contract (`where`), or with `from(a: b)`, which stores one parameter in another, is not a value of a `fn` type, which promises neither: `E0205`. A closure that calls it is.
4. A `fn` value is called as a function, by a variable, a field or an element. It is never null, has no zero value (`E0212`), and is not compared, ordered or printed (`E0201`).
5. A constant table may hold functions and closures that capture nothing.
6. The result of a call through a `fn` value, when it is a reference, may come from any reference the call received, or from what the closure captured. The call counts as a use of the closure, and never as a change of what holds it. What makes this safe is refused where the closure is written: one that changes a captured variable does not return a reference to it (`E0501`), and none stores in a captured variable a reference from its parameters or from another capture (`E0508`). Only when a parameter of the type may itself hold a function or a `dyn`, through which the call could reach the closure again, does the call count as a change.

### Closures

7. The four written forms are those of Chapter 22. A closure is accepted only where a `fn` type, a template parameter bound by one, or a `Closure` is expected; elsewhere, `E0201`. The types of its parameters come from there. A closure of another shape is `E0205`, at the closure.
8. A variable of the function, a parameter or `Self` used in the body is captured by borrowing: for reading, or for writing if the body changes it. The rules of references hold for the closure as for any reference: `E0501` while it is in use, `E0504` when it leaves the block it was written in. A captured variable cannot be moved out by the closure (`E0503`).
9. A closure that writes to what it captured is moved when it is assigned, and lent when it is given as an argument. One that only reads, or captures nothing, is copied. `return` and `try` inside a closure belong to the closure; `break` and `continue` do not reach a loop outside it (`E0201`).
10. `[a, b] x => ...` copies `a` and `b` into the closure, or moves them when their type is not copied. The names in the brackets are only read in the body: changing one is `E0208`. A variable that is not in the brackets is `E0504`. A reference goes in the brackets only when it lasts for the whole program.
11. `Closure<F, N>` of `std.closure` holds a function of type `F` and up to `N` bytes. It is accepted where an `F` is expected, by borrowing. It is moved, never copied, and what it carries is cleaned up when it ends. What does not fit is `E0215`. `auto` in the place of `N` is accepted in a local variable with a value and in the result of a function that is not `pub`; elsewhere, `E0216`.
12. No closure asks for memory.

### Templates and interfaces

13. A template parameter may be bound by a `fn` type (`F: bool fn(u8)`). Each function or closure given makes one version, with a direct call. The parameters of the template that appear in the bound are deduced from what is given, the result of a closure included.
14. A method may have template parameters of its own, after its name.
15. An interface may have parameters (`interface Iterator<T>`), given wherever it is named: `struct Chunks : Iterator<const u8[]>`, `I: Iterator<T>`, `dyn Iterator<u64>`, `extend`. A type declares each interface once: a second one with other arguments is `E0705`. `T` is deduced from what the type declares.
16. A function with a body in an interface is given to every type that is that interface. It uses only what the interface asks for. A type that writes a function with the same name and signature uses its own; with another signature it is `E0704`. Through `dyn`, only the functions that receive `Self` by reference and have no parameters of their own are called.

### Iterators

17. `Iterator<T>` comes with the language, with `next` and the eight methods of Chapter 22: `count`, `any`, `all`, `find`, `filter`, `map`, `limit` and `skip`. The last four give an iterator and run nothing.
18. `for (x in it)` takes the iterator once, copied or moved as in an assignment, and calls `next` until `none`. `break`, `continue`, `return` and `defer` behave as in the other loops. An item that is a reference lasts until the next turn, or as `from(it.field)` says. `rev` with an iterator is `E0201`.
19. `iter()` on an array, a slice, a `str` (its bytes) and a `List` gives an iterator of copies of the elements; a type that is not copied is `E0701`. `list.add_all(it)` adds each value and stops with the error of `add` at the first that does not fit; those before it stay.

### Runes

20. `rune` is a basic type of 32 bits that holds a letter: a code point of Unicode, never a surrogate and never above U+10FFFF. Its zero value is U+0000. It is `Copy`, `Eq`, `Ord` and `Hash`, in the order of the numbers, and does no arithmetic.
21. `'ã'` is a `rune`. A literal of ASCII, such as `'a'`, keeps being a number of the type expected there, now also a `rune`. A literal with more than one code point stays `E0001`.
22. `u32(r)` gives its number. `rune.from(n)` gives `rune?`, `none` for a number that is not a letter. A conversion written as `rune(n)` is `E0202`, with this function in its help.
23. `s.runes()` on `str` and `Text` gives an iterator of the letters, in order, with no error and no memory: a `str` is always valid. A letter written with several code points, such as `e` and a combining accent, counts as several.
24. `r.len()` gives the bytes the letter takes in UTF-8, from 1 to 4, so a program can keep the position. `t.push(r)` on both forms of `Text` adds the letter, with the errors of `append`. `{r}` writes the letter.

### Files and formats

25. `file.read(&block)` gives `usize!fs.Error`: it reads up to the size of the block and gives how many bytes came, 0 only at the end of the file or for an empty block. `fs.read_line` and `read` may be mixed on one file.
26. After the name in braces, `:` opens a format: `x`, hexadecimal in lower case, of any unsigned integer and of a `rune`; `0Nx`, with at least `N` digits, from 1 to 64, completed with zeros; and `c`, a letter, of a `u8` and of a `rune`. Another format, or one the type does not take, is `E0205`. A signed integer is converted first. `{}` takes a format too: `{:02x}`.
27. `{b:c}` of a byte from 128 up writes `�`, so that what is written is always text (ADR-0037).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Give a function to a function (Priority: P1)

A person counts the bytes that pass a test, with a function that exists and with one written in place that uses a variable next to it.

**Why this priority**: every other story rests on it.

**Independent Test**: the programs of Chapters 21 and 22 that use `fn` and closures.

**Acceptance Scenarios**:

1. **Given** `usize count(const u8[] bytes, bool fn(u8) test)`, **When** it is called with `printable` and with `b => b == newline`, **Then** both counts are right.
2. **Given** a closure that adds to `sum`, **When** `sum` changes before its last use, **Then** `E0501`; after it, the program compiles.
3. **Given** `return x => x + n;`, **Then** `E0504`; **given** `return [n] x => x + n;` in a `Closure<u32 fn(u32), auto>`, **Then** `add5(10)` gives 15.
4. **Given** two closures that write to the same variable, both in use, **Then** `E0501`.
5. **Given** `[file] () => ...` with an open file, **When** the `Closure` ends, **Then** the file is closed once.
6. **Given** a closure given to `apply(&total, x => { total += x; })`, **Then** `E0501`: the same variable is lent twice for writing.

### User Story 2 - Walk anything with `for` (Priority: P1)

A person writes a type with `next`, walks it with `for`, and chains `filter` and `limit` on it.

**Independent Test**: `Chunks` and `Hailstone` of the book, with the results the book prints.

**Acceptance Scenarios**:

1. **Given** `Hailstone.start(6)`, **Then** the loop writes `6 3 10 5 16 8 4 2 1`, and `Hailstone.start(27).count()` is 112.
2. **Given** the chain of Chapter 22, **Then** it writes `27 41 31 47`, and `next` is called no more after the fourth odd number.
3. **Given** two items of an iterator that lends its own buffer, both in use, **Then** `E0501`; with `from(it.rest)`, it compiles.
4. **Given** a chain with a closure that captures a variable, **When** the chain is returned, **Then** `E0504`.
5. **Given** a list of capacity 2 and `add_all` with three values, **Then** the error of `add`, with two values in the list.

### User Story 3 - Read a text in any language, letter by letter (Priority: P1)

A person counts the letters of a text in Portuguese, Arabic, Chinese and with emoji, and writes it back without its accented letters.

**Acceptance Scenarios**:

1. **Given** `"ação"`, **Then** `runes().count()` is 4 and `len()` is 6.
2. **Given** any text, **When** each letter of `runes()` is added with `push`, **Then** the result is the same text, and the sum of `r.len()` is its size.
3. **Given** the numbers `d7ff`, `d800`, `dfff`, `e000`, `10ffff` and `110000`, **Then** `rune.from` agrees with the Unicode standard.
4. **Given** `r == 'ã'` and `r >= '0' && r <= '9'`, **Then** both compile, and `u8 c = 'ã';` is `E0201`.

### User Story 4 - The hex-dump of the book (Priority: P1)

A person follows Chapter 21 from the first program to the last and gets what each page shows.

**Acceptance Scenarios**:

1. **Given** `sample.txt` of the chapter, **When** each complete program runs, **Then** the output is the one of the book, on the three systems.
2. **Given** a file of 0, 1, 16, 4096 and 4097 bytes, **Then** the dump has every byte once.
3. **Given** a directory or a file without permission, **Then** an `fs.Error`, not a trap.

### Edge Cases

- A closure inside a closure, and one that captures a variable captured by the one outside.
- A closure given to a function that calls itself with it.
- A closure in a loop that captures the loop variable: it does not leave the turn.
- A struct with a `fn` field that holds a closure: it does not outlive what the closure captured.
- An iterator changed while it is walked: `for` holds its own.
- `limit(0)`, `skip` past the end, and `next` after `none`, which the methods never call again.
- An iterator of resources: each item is cleaned up at the end of its turn, also with `break`.
- A closure with no result where one is expected, and the other way.

## Requirements *(mandatory)*

- **FR-001**: Rules 1 to 27 are written in the book: Chapters 6 and 16 (the letters), 18 (methods with a body, interfaces with parameters), 21 and 22, and Appendices A, B, C, D and F, with their translations.
- **FR-002**: `fn` types and closures follow rules 1 to 9, and `Closure<F, N>` rules 10 to 12.
- **FR-003**: Templates and interfaces follow rules 13 to 16, for the program as for the library.
- **FR-004**: Iterators follow rules 17 to 19. The methods are written in Grizzly, in the library (ADR-0026).
- **FR-005**: `rune` follows rules 20 to 24.
- **FR-006**: Files and formats follow rules 25 to 27.
- **FR-007**: Each rule has a case in `pass/` and one in `fail/` where it refuses something. The programs of Chapters 21 and 22 are cases of the book.
- **FR-008**: The tools know the new forms: `fmt`, the language server (names, completion, hover), `doc`, `help`, the debugger's formatters (a `rune` as a letter), the editors' colors and the grammar of Appendix E.

## Success Criteria *(mandatory)*

- **SC-001**: `hex-dump` and every program of Chapter 22 run as the book shows, on the three systems.
- **SC-002**: The chain of `filter` and `limit` compiles, in the release build, to a loop with no call through an address, and takes at most 3% longer than the loop written by hand.
- **SC-003**: No program of `bench/` takes more than 3% longer than in `dev`, measured with the loops aligned in both (IMP-063).
- **SC-004**: `cargo test` passes with the sanitizers. No case of a closure, of any kind, reads a variable that ended.
- **SC-005**: Walking a text of 100 MB with `runes()` takes at most 10% longer than `chars()` of Rust, for ASCII and for Portuguese and Chinese; the weak points go to the fifth plan.

## Assumptions

- The first plan is in `dev`: a `str` is always valid UTF-8, and `main` receives its arguments.
- A chain that holds a closure has a type with no name, so it is used where it is written, or by a template. A program that needs to keep one uses `Closure` or writes a struct.
