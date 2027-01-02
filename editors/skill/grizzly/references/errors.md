# Appendix C: errors and traps

## Compiler error codes

Each error message has a code. The first two digits tell the family. `grizzly help` with the code shows a long explanation, with example and fix.

### E00: writing

| Code | What points | Chapter |
| --- | --- | --- |
| `E0001` | A character that is not part of the language, or a comment that does not end | 1 |
| `E0002` | A missing or unexpected symbol | 1 |
| `E0003` | The body of an `if`, `while` or `for` outside braces | 2 |
| `E0004` | A mixture of operators that calls for parentheses | 4 |
| `E0005` | Code inside code past the limit: 256 levels, or 10,000 operations in a row | 4 |

### E01: names

| Code | What points | Chapter |
| --- | --- | --- |
| `E0101` | A name that was not declared | 4 |
| `E0102` | A name that is already in use | 14 and 20 |
| `E0103` | A type that doesn't exist | 13 |

### E02: types and values

| Code | What points | Chapter |
| --- | --- | --- |
| `E0201` | A form the language does not accept in that place | 4 |
| `E0202` | A conversion that must be written, also from bytes to text | 4 and 6 |
| `E0203` | Signed and unsigned types on the same account | 4 |
| `E0204` | A condition that is not `bool` | 4 |
| `E0205` | A value of one type where another is expected | 4 |
| `E0206` | A function that does not return a value on every path, or one that should never return and does | 4 |
| `E0207` | A field that doesn't exist | 8 |
| `E0208` | An assignment to a constant, or to what a closure copied for itself | 4 and 22 |
| `E0209` | A variable with no initial value | 4 |
| `E0210` | A result that was not used | 7 |
| `E0211` | A text that does not fit into the type capacity | 16 |
| `E0212` | A `{}` for a type with no zero value, or that holds such a value | 8 and 22 |
| `E0213` | A case of `select` without the `else` of the closed channel | 25 |
| `E0214` | A value that does not meet a contract or range | 12 |
| `E0215` | A closure that carries more than its `Closure<F, N>` holds | 22 |
| `E0216` | `auto` instead of a size, in a public item or in a field | 22 |
| `E0217` | An attribute out of place, two fields with the same name in `@named`, a test with parameters or a result that a test does not have, or an `@export` without a name or on a function that is not `pub` | 20 |

### E03: modules and visibility

| Code | What points | Chapter |
| --- | --- | --- |
| `E0301` | A module that was not found | 14 |
| `E0302` | A private item from another module, or a private type in what is public | 13 |
| `E0303` | A private field from another module | 14 |
| `E0304` | A private fields struct created outside the module, without `Zero` | 14 |
| `E0305` | A module, or a part of it, that does not exist for the target, or that needs tasks in a library for C, or what the package of a chip does not have | 30 and 31 |
| `E0306` | A field or a value of `grizzly.toml` or of `grizzly.lock` that is not valid | 14, 30 and 34 |
| `E0307` | A dependency that cannot be used: its folder does not exist, it is not a library, it has another name, the packages depend on each other, or there is no way to download it | 14 |
| `E0308` | Version requests that no tag meets | 14 |
| `E0309` | Files of a dependency that do not match `grizzly.lock` | 14 |
| `E0310` | A package that asks for another version of Grizzly | 14 and 34 |

### E04: known positions in the compilation

| Code | What points | Chapter |
| --- | --- | --- |
| `E0401` | A constant position outside the array | 4 |
| `E0402` | A constant text cut in the middle of a letter | 6 |

### E05: owners, references and tasks

| Code | What points | Chapter |
| --- | --- | --- |
| `E0501` | A value changed while a reference to it is in use, or by two tasks | 5 and 25 |
| `E0502` | An argument that will be changed and was not passed with `&` | 5 |
| `E0503` | A value used after being moved | 6 |
| `E0504` | A reference that would outlive its value | 6 |
| `E0505` | A change by a read-only reference | 6 |
| `E0506` | A result that does not come from where the signature says | 18 |
| `E0507` | A public struct with references without `ref struct` | 14 |
| `E0508` | A reference saved without the signature saying | 18 |
| `E0509` | A field that points to another field in the same struct | 8 |
| `E0510` | A value of a `Linear` type that was not consumed | 24 |
| `E0511` | Locks taken in opposite orders, or the same lock taken twice | 26 |
| `E0512` | A stack that can neither be calculated nor grow, or that passes the declared size | 26 |
| `E0513` | A `spawn` in a supervised group | 26 |

### E06: enums, optionals and errors

| Code | What points | Chapter |
| --- | --- | --- |
| `E0601` | A `switch` that doesn't handle all cases | 9 |
| `E0602` | An option used without checking | 10 |
| `E0603` | A `case` that is never reached | 10 |
| `E0604` | An error that was not handled | 11 |
| `E0605` | A `try` in a function that cannot return that error | 12 |

### E07: molds and interfaces

| Code | What points | Chapter |
| --- | --- | --- |
| `E0701` | An operation that not every mold type accepts | 17 |
| `E0702` | A type that doesn't fit the mold | 18 |
| `E0703` | A value that does not meet `where` | 18 |
| `E0704` | A declared and unfulfilled interface | 18 |
| `E0705` | Two interfaces that request a function with the same name, or the same interface declared twice | 18 and 22 |
| `E0706` | A `extend` outside the interface module and the type module | 18 |
| `E0707` | A mold that asks for versions of yourself in over 64 levels | 18 |

### E08: `unsafe` and hardware

| Code | What points | Chapter |
| --- | --- | --- |
| `E0801` | An unsafe operation without the `unsafe` mark, a mark with nothing to mark, or a package that does not declare the ones it has | 29 |
| `E0802` | Fields of a register or of bits that overlap, or out of alignment, and a reference to one of them that cannot exist | 29 |
| `E0803` | A wait inside an interrupt handler, a `Critical`, `on_trap` or a function that C calls | 30 |
| `E0804` | A bit field whose type does not fit in width | 30 |
| `E0805` | What does not cross the border with C: a header with an error, something of it that has no form in Grizzly, an exported function with a type that C does not have, or a function that is not exported in place of one that C will call | 30 |

### E09: in compilation

| Code | What points | Chapter |
| --- | --- | --- |
| `E0901` | A function that cannot run on compilation | 32 |
| `E0902` | A constant whose calculation ends in a trap, or goes past the limit of steps | 32 |
| `E0903` | An `assert` outside functions that is false | 32 |
| `E0904` | A package option that doesn't exist | 32 |
| `E0905` | Something the package forbade itself with `forbid`, or a possible trap in a `@no_traps` function | 30 |

## Compiler warnings

A code that starts with `W` is a warning: it points at something worth fixing, but does not stop the build. With `--deny-warnings`, a warning makes the command end with an error, which suits continuous integration.

| Code | What points | Chapter |
| --- | --- | --- |
| `W0001` | A public item without documentation, with `grizzly check --docs` | 33 |

## Traps

A trap stops the program at the point where a defect was detected. On a computer, it writes the kind, the file and the line, and ends the program with exit code 101. On a microcontroller, it stops the chip (Chapters 29 and 30).

| Trap | When it happens | Chapter |
| --- | --- | --- |
| `overflow` | An account whose result does not fit the type | 4 |
| `bounds` | A position outside an array or slice | 4 |
| `utf8` | A text cut in the middle of a letter | 6 |
| `convert` | A conversion whose value does not fit the target type | 4 |
| `div` | An integer division by zero | 4 |
| `shift` | A bit offset greater than or equal to the size of the type | 4 |
| `handle` | The handle of a value that has already left the pool | 24 |
| `empty` | A place from which value was taken | 24 |
| `stack` | A task that went past the limit of its stack, or for which there was no memory | 26 |
| `deadlock` | Tasks waiting for each other | 26 |
| `poisoned` | A crash marked by the failure of another task | 26 |
| `contract` | A call that does not fulfil the contract of the function, a second handler for the same interrupt, or a null pointer where there cannot be one | 12 |
| `panic` | A request from the program itself | 12 |
| `assert` | A false `assert`. The message starts with `assert failed`, and not with `trap` | 12 |
| `io` | A write to a file that failed | 6 |
| `input` | The input that ended before the answer to an `io.ask` | 3 |
