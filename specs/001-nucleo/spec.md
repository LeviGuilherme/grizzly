# Feature Specification: Compiler core

**Feature Branch**: `001-nucleo`
**Created**: 2026-12-08
**Status**: Draft
**Input**: Stage 1 of the roadmap (`specs/roteiro.md`), with the language defined by the book in `docs/src/`: parser, primitive types, structs, fixed arrays, functions, modules and C emission with `#line`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Compile and run a program (Priority: P1)

A programmer writes a Grizzly file with functions, variables, expressions and control flow, compiles it and runs it. The result is what the source describes.

**Why this priority**: without this there is no language. It is the smallest slice that delivers value.

**Independent Test**: `tests/etapa-1/pass/p01` to `p04`, `p09`, `p11` and `p12`, and `trap/t04` to `t06` pass.

**Acceptance Scenarios**:

1. **Given** a file with `void main()` that calls `io.println("{}", 42)`, **When** it is compiled and run, **Then** the output is `42` and the process exits with code 0.
2. **Given** a program that uses a function declared further down the file, **When** it is compiled, **Then** it compiles without error.
3. **Given** the expression `a & 1 == 0`, **When** it is evaluated, **Then** it means `(a & 1) == 0`.
4. **Given** the expression `1 << bit + 1`, **When** it is compiled, **Then** `E0004`, because the mix requires parentheses.
5. **Given** a `u8` holding 107 and the calculation `3 * n + 1`, **When** it runs, **Then** trap `overflow` with exit code 101.
6. **Given** a `u8` holding 250 and the calculations `wrap(n + 10)` and `sat(n + 10)`, **When** they run, **Then** they are 4 and 255.

---

### User Story 2 - Clear errors for invalid programs (Priority: P1)

A programmer makes a mistake (an undeclared name, incompatible types, missing braces) and gets a message with the code, file, line and column of the Grizzly source. The C compiler is never called for an invalid program.

**Why this priority**: the language's promise is to refuse wrong programs at compile time.

**Independent Test**: every case in `tests/etapa-1/fail/` passes.

**Acceptance Scenarios**:

1. **Given** a program that uses an undeclared variable, **When** it is compiled, **Then** the compiler exits with code 1 and reports `E0101` on the line of the use.
2. **Given** a program with two independent errors, **When** it is compiled, **Then** both are reported in the same run.
3. **Given** `if (x = 1)`, **When** it is compiled, **Then** it is a syntax error.
4. **Given** `a < b == c`, **When** it is compiled, **Then** `E0004`, because comparisons do not chain.

---

### User Story 3 - Compound data: structs, arrays and conversions (Priority: P2)

A programmer defines structs, uses fixed-size arrays and converts between integer types. Out-of-bounds accesses and conversions that do not fit never corrupt memory: they are a compile error or a trap.

**Why this priority**: no useful program can be written without compound data, but it depends on US1.

**Independent Test**: `pass/p05` to `p07`, `trap/t01` to `t03` and `fail/f17` pass.

**Acceptance Scenarios**:

1. **Given** a struct passed to a function that modifies it, **When** the function returns, **Then** the original has not changed.
2. **Given** a constant index out of bounds, **When** it is compiled, **Then** `E0401`.
3. **Given** a variable index out of bounds, **When** it runs, **Then** trap `bounds` with exit code 101.
4. **Given** `Point p = { 1, 2 };`, **When** it is compiled, **Then** it is a syntax error, because fields are always given by name.

---

### User Story 4 - A program in several modules (Priority: P2)

A programmer splits the code into files, imports modules and controls visibility with `pub`.

**Why this priority**: needed for real programs and the basis of parallel compilation.

**Independent Test**: `pass/p08_modules/`, `pass/p10_hyphen_name/`, `fail/f13_private/`, `fail/f16` and `fail/f19_private_field/` pass.

**Acceptance Scenarios**:

1. **Given** `import geom.vec;`, **When** the program uses `vec.norm2(v)`, **Then** it compiles and runs.
2. **Given** a function without `pub` in another module, **When** it is called from outside, **Then** `E0302`.
3. **Given** a field without `pub` of a struct from another module, **When** it is read from outside, **Then** `E0303`.
4. **Given** the file `unit-square.grz`, **When** it is imported, **Then** the module is named `unit_square`.

---

### User Story 5 - Debug in the Grizzly source (Priority: P3)

A programmer sets a breakpoint on a line of the Grizzly source and the debugger stops there. The generated C is readable and compiles without warnings.

**Why this priority**: quality of use; it does not block the others.

**Independent Test**: every `pass/` case compiles with `-Wall -Wextra -Werror`; manual check with `gdb`.

**Acceptance Scenarios**:

1. **Given** a program compiled with debug information, **When** a breakpoint is set at `file.grz:10`, **Then** execution stops on that line.

---

### Edge Cases

- Circular imports between modules are allowed.
- Integer division by zero raises trap `div`, also inside `wrap` and `sat`.
- Subtracting below zero in an unsigned type raises trap `overflow`.
- A function called inside `wrap(...)` keeps the normal rules.
- A shift by a count greater than or equal to the width of the type raises trap `shift`.
- A variable declared and not used must not cause a warning in the C compiler.
- A `void` function does not need `return`.
- `main` takes no arguments and returns no value. A program that reaches its end exits with code 0.

## Clarifications

### Session 2026-12-08

Points that `docs/src/` did not settle. Decisions to confirm with the author:

- D1. Bitwise operators (`&`, `|`, `^`, `<<`, `>>`) bind tighter than comparisons.
- D2. Assignment is a statement, not an expression.
- D3. There is no `++` or `--`. Use `+= 1`.
- D4. Loops: `while (cond)`, `for (i in a..b)`, `for (i in a..b by k)` and `for (i in rev a..b)`. The range is half-open. `rev a..b` goes from `b - 1` down to `a`. There is no C-style `for (;;)`.
- D5. An integer literal takes the type the context requires. Without context, it is `i32`.
- D6. An array index is `usize`. Arrays have the field `.len`, of type `usize`.
- D7. `import a.b;` makes the module reachable by its last segment: `b.name`.
- D8. The fields of a `pub` struct are public.

### Session 2026-12-09

The book in `docs/src/` was written after this specification and now defines the language. Where the two differed, the book wins. What changed in this feature:

- D1 to D7 are confirmed by the book (Chapters 4 and 14).
- D8 was replaced: a field without `pub` is private to the struct's module, like any other item (Chapter 14).
- D9. Three operator mixes require parentheses: different bitwise operators with each other, a bitwise operator with an arithmetic one, and `&&` with `||` (Chapter 4).
- D10. The entry point is `void main()`, with no arguments and no return value (Chapter 1).
- D11. Output goes through the `std.io` module, with `io.print` and `io.println`, and `{}` or `{name}` in the format text (Chapters 1 and 3). The functions `print_i64` and `print_char` no longer exist.
- D12. The fields of a struct are always given by name. The form `{ a, b }` is only for arrays (Chapter 8).
- D13. A file name uses hyphens between words, and the module name uses an underscore in place of the hyphen (Chapter 2).
- D14. Messages follow the book's format: `error[E0000]: message`, then ` --> file:line:column`, the source excerpt and the `note:` and `help:` lines (Chapter 4).
- D15. `grizzly run` compiles and runs. `grizzly build` leaves the executable next to the file (Chapters 1 and 2).
- D16. Every numeric type has `T.min` and `T.max`, and the conversion `T.sat(expr)` (Chapter 4).
- D17. The size of an array is given by `.len()`, with parentheses, as in every collection. It replaces the `.len` field of D6 (Chapter 4).

### Session 2026-12-09, after the general review of the language

The author decided what was pending, and the general review of the book brought new rules. What changed in this feature:

- D18. Trap `overflow` is part of this feature: an integer calculation whose result does not fit its type stops the program (Chapters 3 and 4). Without it, stage 1 would generate calculations that overflow silently, which is what the language forbids.
- D19. The forms `wrap(expr)` and `sat(expr)` come with it, because they are the only written way out of the trap of D18 (Chapter 4). They reach only the operators written between the parentheses, not the functions called inside them.
- D20. `str` as a type stays in stage 2, with slices, because it is a slice underneath. Here text exists only as a format literal.
- D21. Comparisons do not chain: `a < b == c` requires parentheses (Chapter 4 and Appendix E). It is the fourth mix of D9.
- D22. The shape of the code follows the grammar of Appendix E, in `docs/grammar/grizzly.lark`, for the part this feature covers.
- D23. A folder without `grizzly.toml` is a simple program, with `main.grz` and the modules directly in it (Chapter 14). The `src` folder belongs to packages, which arrive with `grizzly.toml`.
- D24. `checked(expr)` is left to stage 3, because it returns an optional. The rotations `rotl` and `rotr` are left to stage 2.
- D25. The roadmap was rewritten in the book's order, in `specs/roteiro.md`. The stage numbers in this document follow the new roadmap.
- D26. A literal that does not fit the required type, such as `u8 n = 300;`, and a calculation made only of literals and constants whose result does not fit, such as `u8 a = 250 + 10;`, are compile error `E0214` (Chapter 4). Trap `overflow` is for calculations whose result is known only at run time. Inside `wrap(...)` and `sat(...)` the constant calculation is accepted and computed at compile time. The author confirmed this choice, and also the two below.

Points the book does not settle, which this feature decides in the most conservative way:

- The smallest value of a signed integer divided by -1 is trap `div`, also inside `wrap` and `sat`, like division by zero.
- Trap `overflow` applies to integer types. In `f32` and `f64` calculations follow the floating-point standard.

### Session 2026-12-10

- D27. Windows is a supported platform from this feature on, next to Linux and macOS. The C compiler is the one named by the `CC` environment variable, otherwise the first of `cc`, `clang` and `gcc` found on the `PATH`. On Windows the executable gets the `.exe` extension.
- D28. Specifications are written in English. The book stays written in Portuguese, with its translations.
- D29. Stage 1 is done when `hello-world` and `hailstone` run as the book shows (roadmap). The `hailstone` of Chapter 3 and the examples of Chapter 4 read numbers with `io.ask_u8`, `io.ask_u32` and `io.ask_usize`, so `std.io` gets `io.ask_<T>(prompt)` for every integer type `T` in this feature (FR-072).
- D30. Inside the braces of a format text goes the name of a local variable or a field path, such as `{item.name}`, and the compiler checks that it exists (Chapter 3). It extends FR-040 (FR-073).
- D31. The book does not say what `io.ask_<T>` does when the input ends before a valid number. The author decided: the program stops with `trap: input at file:line` and exit code 101, like the other traps (FR-074).

Decided during implementation, where this specification and the book were silent (to confirm with the author):

- D32. The C compiler is called with `-std=c11 -g -O0`. At `-O1`, and even at `-Og`, small functions are inlined and a breakpoint on their lines stops in the caller, which breaks SC-004. An optimized build is left to a later option. `GRIZZLY_CFLAGS` adds flags at the end, for the suite and for whoever needs them.
- D33. The `#line` in force is repeated before every C line that a Grizzly statement produces, and every function starts with the `#line` of its signature. C counts lines upwards after a `#line`, so without this a statement that takes several C lines would claim the lines of the statements below it (FR-051). The C `main` comes before any `#line`.
- D34. A Grizzly name that is a C keyword, a name the C headers of the runtime define, or that starts with `grz` or ends with `_t`, gets a `_` at the end in C (`int` becomes `int_`). A name that starts with `_` gets the prefix `grz_v`, because C reserves `_X` and `__x` (FR-052, FR-053).
- D35. Checked arithmetic uses the overflow builtins of GCC and Clang, which have no undefined behaviour; wrapping arithmetic is done in the unsigned type. The supported C compilers are therefore GCC and Clang (D27).
- D36. A missing `;` is reported at the end of the last token of the statement, as Chapter 1 shows.
- D37. The complete programs of Chapters 1 to 4 are acceptance cases (SC-008). A program that waits for input the book does not show, or that never ends, is only compiled (`tests/book/build/`).
- D38. Chapter 4 uses the integer methods `.bit()`, `.field()` and `.with_field()` in a piece of code. This specification does not have them; they were left out of this feature and are specified in `specs/002-bit-methods`.

## Requirements *(mandatory)*

### Functional Requirements

**Command line**

- **FR-001**: `grizzly build <file.grz | directory>` MUST generate C, call the C compiler and produce an executable next to the input. `-o <output>` chooses another place.
- **FR-063**: `grizzly run <input>` MUST compile and run the program, without leaving the executable behind.
- **FR-002**: `grizzly emit-c <input>` MUST write the generated C to standard output.
- **FR-003**: `grizzly check <input>` MUST check without generating C.
- **FR-004**: The exit code MUST be 0 on success and 1 when there is a compile error.
- **FR-005**: When the input is a directory, the entry point MUST be the `main.grz` directly in it.
- **FR-060**: `grz` MUST be an alias of `grizzly`, with the same commands and the same behaviour.
- **FR-071**: The C compiler MUST be chosen as D27 describes, and the compiler MUST work on Linux, macOS and Windows.

**Lexer**

- **FR-006**: Comments `//` and `/* */`.
- **FR-007**: Decimal, hexadecimal (`0x`) and binary (`0b`) integers, with `_` as a separator.
- **FR-008**: Character literals (`'a'`, `'\n'`, `'\0'`, `'\\'`, `'\''`) MUST have type `u8`.
- **FR-009**: `true` and `false`.
- **FR-010**: An invalid character or literal MUST raise `E0001`.

**Types**

- **FR-011**: Primitives `i8 i16 i32 i64 u8 u16 u32 u64 usize f32 f64 bool`, and `void` as a return type.
- **FR-012**: Fixed-size arrays `T[N]`, with `N` a positive integer constant.
- **FR-013**: Structs with fields of any type of this feature, including other structs and arrays.
- **FR-014**: An unknown type MUST raise `E0103`.

**Variables and constants**

- **FR-015**: `T x = expr;` and `auto x = expr;`. `auto` is only valid for local variables.
- **FR-016**: A local variable without an initializer MUST raise `E0209`.
- **FR-017**: `const T NAME = expr;` at module level or local. Assigning to a `const` MUST raise `E0208`.
- **FR-018**: An undeclared name MUST raise `E0101`. A duplicate name in the same scope MUST raise `E0102`.
- **FR-019**: `{}` initializes with zeros. Structs accept `{ .field = value }`, and a field not mentioned gets zero. Giving struct fields by position MUST raise `E0002`. Arrays accept `{ a, b, c }` with exactly `N` elements.

**Expressions**

- **FR-020**: Arithmetic `+ - * / %`, comparison `== != < <= > >=`, logic `&& || !`, bitwise `& | ^ ~ << >>`.
- **FR-021**: Precedence, from highest to lowest: unary `- ! ~`; `* / %`; `+ -`; bitwise `<< >> & ^ |`; comparisons; `&&`; `||`. Operators of the same level associate to the left.
- **FR-064**: Mixing without parentheses different bitwise operators with each other, a bitwise operator with an arithmetic one, or `&&` with `||` MUST raise `E0004`.
- **FR-066**: Two comparisons in a row without parentheses, such as `a < b == c`, MUST raise `E0004`.
- **FR-022**: Compound assignments `+= -= *= /= %= &= |= ^= <<= >>=`.
- **FR-023**: The operands of a binary operator MUST have the same type after implicit widening. Otherwise, `E0201`.
- **FR-024**: Implicit widening only when every value of the source fits the target.
- **FR-025**: Implicit narrowing MUST raise `E0202`.
- **FR-026**: Mixing a signed and an unsigned integer, when neither fits the other, MUST raise `E0203`.
- **FR-027**: `T(expr)` converts with a check. If the value does not fit, trap `convert`.
- **FR-028**: `T.wrap(expr)` converts by truncating. `T.sat(expr)` converts by stopping at the type's limit.
- **FR-065**: Every numeric type MUST offer the constants `T.min` and `T.max`.
- **FR-029**: Integer division by zero MUST raise trap `div`, also inside `wrap` and `sat`.
- **FR-067**: An integer addition, subtraction, multiplication or negation whose result does not fit the type MUST raise trap `overflow`. It applies to compound assignments and to signed and unsigned types.
- **FR-068**: `wrap(expr)` MUST make the arithmetic operators written between the parentheses wrap around. `sat(expr)` MUST clamp them to `T.min` and `T.max`. The effect does not reach the body of the functions called inside. The type of the expression follows the normal rules.
- **FR-070**: An integer literal that does not fit the required type, and an integer expression made only of literals and constants whose result does not fit the type, MUST raise `E0214` at compile time, except inside `wrap(...)` or `sat(...)`.
- **FR-069**: Inside `wrap(...)`, a shift by a count greater than or equal to the width of the type MUST give zero. Outside it, it is trap `shift`.

**Control flow**

- **FR-030**: `if`, `else if`, `else`, `while`, the three forms of `for` from D4, `break`, `continue`, `return`.
- **FR-031**: A body without braces MUST raise `E0003`.
- **FR-032**: A condition that is not `bool` MUST raise `E0204`.
- **FR-033**: The `for` variable has the common type of the bounds and cannot be assigned in the body. The `by` step MUST be a positive integer constant.

**Functions**

- **FR-034**: Definition `T name(T1 a, T2 b) { ... }`, in any order in the module.
- **FR-035**: Direct and mutual recursion.
- **FR-036**: A wrong number or type of arguments MUST raise `E0205`.
- **FR-037**: A non-`void` function that does not return on every path MUST raise `E0206`, on the line of the declaration.
- **FR-038**: Parameters are mutable local variables, copies of the arguments.
- **FR-039**: The program starts at `void main()`. A program that reaches its end exits with code 0.
- **FR-040**: The `std.io` module MUST offer `io.print(format, ...)` and `io.println(format, ...)`. The format is a text literal. Each `{}` is replaced by the next argument, and `{name}` by the value of the local variable `name`. In this feature the values are integers, written in decimal, and `bool`, written as `true` or `false`. A number of `{}` different from the number of arguments MUST raise `E0205`.

- **FR-072**: `std.io` MUST offer `io.ask_<T>(prompt)` for every integer type `T` of FR-011. It writes the prompt without a newline, reads a line from standard input and returns the number typed. If the line is not a decimal number that fits `T`, it asks again.
- **FR-073**: Inside a format text, `{path}` MAY name a field of a local variable at any depth (`{item.name}`). A name or field that does not exist MUST raise `E0101` or `E0207`.
- **FR-074**: When standard input ends before `io.ask_<T>` reads a valid number, the program MUST stop with trap `input`.

**Structs and arrays**

- **FR-041**: Field access with `.`, at any depth. A field that does not exist MUST raise `E0207`.
- **FR-042**: Assigning or passing a struct or array MUST copy the whole value.
- **FR-043**: A constant index out of bounds MUST raise `E0401`.
- **FR-044**: A variable index out of bounds MUST raise trap `bounds`.

**Modules**

- **FR-045**: Each file is a module. `import a.b;` loads `a/b.grz`, relative to the directory of the entry point. The module name is the file name with an underscore in place of the hyphen: `import unit_square;` loads `unit-square.grz`.
- **FR-046**: Only `pub` declarations are visible from outside. Access to a private symbol MUST raise `E0302`. A struct field without `pub` is private to the module, and access from outside MUST raise `E0303`.
- **FR-047**: A module not found MUST raise `E0301`.
- **FR-048**: Circular imports MUST be accepted.

**Generated C**

- **FR-049**: Valid C11, with no errors and no warnings under `cc -std=c11 -Wall -Wextra`.
- **FR-050**: One `.c` file per module, plus an internal header.
- **FR-051**: `#line` directives point each statement to the file and line of the Grizzly source.
- **FR-052**: Readable names: function `f` of module `geom.vec` becomes `geom_vec_f`. Local variables keep their name.
- **FR-053**: No undefined behaviour reachable from Grizzly code. The emitter MUST follow the emission profile of `docs/archive/verificacao.md`:
  - only fixed-width integer types, with explicit conversions in every operation;
  - signed arithmetic done in unsigned types;
  - overflow of addition, subtraction, multiplication and negation checked before the result is stored;
  - a zero divisor and the smallest value divided by -1 checked before the division;
  - the shift count checked, and the shifted value always unsigned;
  - every subexpression with a side effect in its own temporary variable;
  - reinterpretation of data only through `memcpy`;
  - range checked before converting floating point to integer;
  - every variable initialized at its declaration;
  - no variable-length arrays, `alloca`, `goto` or reserved identifiers.
- **FR-061**: Operands and arguments MUST be evaluated from left to right.
- **FR-062**: The smallest value of a signed integer divided by -1 MUST raise trap `div`, also inside `wrap` and `sat`.

**Diagnostics and traps**

- **FR-054**: The book's format: the line `error[E0000]: message`, the line ` --> file:line:column`, the source excerpt with the mark under the point of the error, and the `note:` and `help:` lines when there are any. Messages are in English.
- **FR-055**: Independent errors MUST be reported in a single run.
- **FR-056**: No accepted program causes an error in the C compiler.
- **FR-057**: A trap writes `trap: <kind> at file:line` to standard error and exits with code 101. Kinds: `bounds`, `convert`, `div`, `shift`, `overflow`, `input`.

**Structure for parallelism**

- **FR-058**: Four separate phases: reading per file, collecting signatures, checking bodies, emission.
- **FR-059**: Checking the body of a function receives only the program's signatures, in an immutable structure.

### Error codes

| Code | Meaning |
| --- | --- |
| E0001 | Invalid character or literal |
| E0002 | Syntax error |
| E0003 | Body without braces |
| E0004 | Operator mix that requires parentheses |
| E0101 | Undeclared name |
| E0102 | Duplicate name |
| E0103 | Unknown type |
| E0201 | Incompatible types |
| E0202 | Implicit narrowing |
| E0203 | Mix of signed and unsigned integers |
| E0204 | Non-boolean condition |
| E0205 | Wrong arguments in a call |
| E0206 | Missing `return` |
| E0207 | Field does not exist |
| E0208 | Assignment to a constant |
| E0209 | Variable without an initializer |
| E0214 | Constant value out of the type's range |
| E0301 | Module not found |
| E0302 | Private symbol |
| E0303 | Private field |
| E0401 | Constant index out of bounds |

### Key Entities

- **Module**: a `.grz` file, with public and private declarations.
- **Signature**: the type of a function, struct or constant, visible to other modules and functions.
- **Diagnostic**: code, position in the source and message.
- **Trap**: a run-time failure detected by the generated code.

### Out of scope

Slices, `str` as a type, `ref` and `const ref` references, single owner, methods, `rotl` and `rotr` (stage 2). `enum`, `switch`, `T?`, `T!E`, `checked`, contracts, ranged types, `@test` (stage 3). Generics, interfaces and collections (stage 4). Packages, `grizzly.toml` and the tools `lsp`, `fix`, `vendor` and `--watch` (stage 5). Closures, pools and `Drop` (stage 6). Tasks, channels and locks (stage 7). `unsafe`, `std.hardware`, `import c` and compile-time calculation (stage 8). Publishing, `bench` and networking (stage 9). The stages are in `specs/roteiro.md`. In this feature every value is copied on assignment and when passed as a parameter.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The 39 cases (and the new ones) of `tests/etapa-1/` pass with `cargo test`.
- **SC-006**: Every `pass/` and `trap/` case runs with no report when the generated C is compiled with `-fsanitize=address,undefined` (on Linux and macOS).
- **SC-002**: Every `pass/` case compiles with `-std=c11 -Wall -Wextra -Werror`.
- **SC-003**: No `fail/` case reaches the C compiler.
- **SC-004**: A `gdb` breakpoint on a line of the Grizzly source works.
- **SC-005**: `cargo clippy -- -D warnings` reports nothing.
- **SC-007**: The suite passes on Linux, macOS and Windows in CI.
- **SC-008**: The code blocks of Chapters 1 to 4 are extracted from the book into acceptance cases, and every one behaves as the book shows: `hello-world` and `hailstone` print the book's output line by line.
