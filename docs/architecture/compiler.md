---
title: Compiler
summary: Translates Grizzly source into C11 in four phases and calls the C compiler.
code: [src]
---

# Compiler

Translates Grizzly source into C11 in four phases and calls the C compiler.

## Responsibilities

Reads Grizzly source, reports every error with code, file, line and column, and emits C11 that compiles without warnings and has no reachable undefined behaviour. It does not optimise machine code: that is the C compiler's job. Stage 1 (`specs/001-nucleo`) built it; stage 2 (`specs/006-references-single-owner`) added slices, references, moves, methods and `std.fs`; stage 3 (`specs/009-cases-and-errors`) adds enums, `switch` with patterns, optionals, error unions with `try`, `checked`, `defer`, `panic`, contracts and types with a range.

## Structure

One Rust crate with two binaries, `grizzly` and its alias `grz`.

```mermaid
flowchart LR
    F[.grz files] --> R[Reading: lexer, parser]
    R --> S[Signatures: sigs]
    S --> B[Bodies: check]
    B --> O[Rules: borrow, bounds]
    O --> E[Emission: emit]
    E --> C[C compiler]
    C --> X[Executable]
```

| Module | Role |
| --- | --- |
| `driver` | Command line, runs the phases in order, finds and calls the C compiler |
| `span`, `diag` | Source positions and diagnostics |
| `lexer`, `parser`, `ast` | Phase 1: text to untyped tree, one file at a time; the lexer keeps comments on request, for `fmt` |
| `fmt` | `grizzly fmt`: prints a file that parses in the one style, from its tokens and comments, [ADR-0023](../adr/0023-tests-run-one-per-process-and-fmt-keeps-the-author-s-lines.md) |
| `modules` | Finds and loads imported modules, and the standard library written in Grizzly (`src/std/list.grz`, `text.grz`, `map.grz`, `mem.grz`), embedded with `include_str!` and loaded when a program imports `std.list`, `std.text`, `std.map` or `std.mem`; a struct the library declares twice, with another number of parameters, is renamed `Name#k` inside the compiler (`List#1`), and a type written with `k` arguments finds that form |
| `types`, `sigs` | Phase 2: types as small values and the immutable signature table, with the constant evaluator |
| `ifaces` | Phase 2: the interfaces of the library (`Eq`, `Ord`, `Hash`, `Show`, `Add`, `Sub`, `Mul`, `Copy`, `Zero`, `Linear`) and whether a type meets an interface: declared on its struct with its condition, given by an `extend`, derived from its fields, or a bound of a template parameter (Chapter 18) |
| `check`, `tast` | Phase 3: names and types per function, to a typed tree |
| `patterns` | Phase 3: whether a `switch` handles every value (`E0601`) and whether a `case` can be reached (`E0603`), by the usefulness algorithm over the typed patterns; the missing value is written as the book writes it (`Command.Level(_)`, `none`) |
| `borrow` | Phase 3, second part: single ownership and the rules of references over the typed tree (`E0501`, `E0503`, `E0504`, `E0509`), [ADR-0011](../adr/0011-ownership-and-references-checked-over-the-typed-tree.md) |
| `bounds` | Marks the positions proven in range, whose check is not emitted (FR-052 of `specs/006-references-single-owner`), and the `+`, `-` and `*` whose result always fits, from the intervals of types with a range and of contracts (R15 of `specs/009-cases-and-errors`) |
| `emit` | Phase 4: one C file per module and the internal header |
| `rt/grz_rt.h` | The [C runtime](runtime.md), embedded in the binary |

A module uses only modules of its own phase or of an earlier one (`span`, `diag` and `types` are the foundation every phase may use, and `driver` uses them all). `tests/architecture.rs` holds this phase table and fails on a module that breaks it or has no phase; a new module gets its phase there, with an ADR or an update of this page ([ADR-0013](../adr/0013-contributions-through-reviewed-pull-requests-and-the-protocol.md)).

## Behavior

- Commands: `build`, `run`, `emit-c`, `check`, `test` and `fmt`. Exit code 0 on success, 1 on a compile error, a failed test or a file out of style under `fmt --check`.
- Attributes are read before a function; `sigs` accepts `@test` and `@trap(kind)` (above `@test`) on a function with no parameters that returns `void` or `void!E`, and gives `E0217` to every other attribute and misuse. The tests are checked with the program; `build`, `run` and `emit-c` leave them out of the C, so the executable is the same with and without them. `grizzly test` needs no `main`: it emits a C `main` that runs the test named by its argument (a `void!E` test that fails writes `returned` and the error, and exits with 1) or lists the full names (`module.name`) with `--grz-list`, builds it with the sanitizers on Linux and macOS, and runs each selected test in its own process, as many at a time as the machine has threads; the results are written in the order the tests are written ([ADR-0023](../adr/0023-tests-run-one-per-process-and-fmt-keeps-the-author-s-lines.md)).
- The standard library written in Grizzly is checked and emitted like any module, with three attributes only it may write (`E0217` in a program): `@sequence(data, count)` on a struct makes `xs[i]`, `xs[a..b]`, `for` and the conversion to a slice work over the first `count` elements of the array `data`, checked against `count`; `@text` adds the conversion to `str`, literals checked against the capacity (`E0211`) and `==` with a `str`; `@walk(entries, count)` gives a `for` over the entries and nothing else. A list or text that is not a place, such as a call, is computed once when both its array and its count are read (`Shared` in the typed tree). Outside `std.text`, the bytes of a `Text` cannot be changed one by one (`E0505`). A `for` over a sequence keeps a hidden slice of it for the whole loop, so the collection is frozen while it is walked (`E0501`). A trap inside the library reports the line of the program that called it (`grz_site` in the [runtime](runtime.md)). `u32.parse(s)`, `T.parse_base(s, b)` and `bool.parse(s)` are calls of the functions of `std.text`, which the loader brings in when a module calls them; an integer result is narrowed to the type, a type with a range checks its ends (`Range` outside them), and a float is computed by the runtime from the checked text (`ParseNum` and `ParseRange` in the typed tree). `Text<auto>` and `List<T, auto>` take the size of the initial value of a local variable; anywhere else `auto` is `E0216`.
- The collections with an allocator (Chapter 16) are `pub ref struct`s of the library that hold a `const ref dyn mem.Allocator`, a field type any program may write (`ref dyn I` or `const ref dyn I`, made from `&place` or a place, as an argument is). Two more attributes only the library writes: `@cell` on a field, which its own module changes through a `const ref` and every other module only reads (the mark of `mem.Arena`; `E0505` elsewhere), and `@release(f)` on a struct, which makes it a resource whose `f` runs when its owner ends. The raw memory is a set of functions of `mem` that only the library calls (`Builtin` in the typed tree, `E0101` from a program): `pad`, `renew`, `discard`, `drop_each`, `clear_each`, `slide_down`, `slide_up` and `system_alloc`, `system_grow`, `system_free`, written in C by `emit` (the slides and `clear_each` move or zero a list's elements as a block, with `memmove` and `memset`). `borrow` treats a moved collection as taking its references along (`E0504` names the arena), the end of a collection whose elements own resources as a read of it (`E0501` on a `reset` before it), and keeps the references of an argument in a place lent for writing only when the place has room for one of their type, so `text.append(s)` keeps nothing of `s`. A view of the block of a `@release` struct borrows the struct, so growing waits for the view; a call through a `ref dyn` kept in a place lends that place as `Self`; a copy of a value holding a changing `ref dyn` or a `@cell` field reborrows the original for writing. `check` gives `E0302` to a program that calls `mem.heap`'s functions, directly, through a bound or through `dyn mem.Allocator`, and `emit` checks the blocks of an allocator the program writes (the table's `grz_std` is false), copying the elements itself instead of calling `grow`. `from(...)` after the parameters (Chapter 18) is read by the parser as a name, not a keyword, and resolved by `sigs` into `FromInfo` (parameter positions and field paths) once every struct has its fields; `borrow` checks the body against it (`E0506` at a `return`, `E0508` at a store into a `ref` parameter or through a `ref T[]` one) and uses it at a call to a function whose body it checks, while templates, `dyn` and builtins keep the cautious rule.
- A `ref` argument whose type can hold references keeps the references of the other arguments of the call: after `tools.push(tool)`, `tools` refers to what `tool` refers to, until `from(dest: origin)` (M6 of `specs/015-generics-and-collections`) says exactly what a function stores.
- An unused result (`E0210`) leaves the types right, so the rules of ownership still run and their errors come in the same report.
- `assert(cond, format, values...)` is emitted as an `if` on the condition, inside a block of its own for the names its patterns declare; the message is computed and written to standard error only when the condition is false.
- `grizzly fmt` decides the spaces between tokens, the indentation, the place of braces and one statement per line, keeps comments as written and the author's line breaks (blank lines folded to one), keeps a body or a value written on one line on one line, and refuses a file that does not parse. `tests/fmt_corpus.rs` holds every `.grz` of the suite and of the book in its four languages to the style.
- Errors do not stop a phase: the parser recovers at the next `;` or `}`, and checking marks a failed expression with an error type, so independent errors are reported in one run.
- Emission only reads the typed tree; no type decision happens there.
- The C compiler is the Clang installed with Grizzly (`<folder of grizzly>/../toolchain/bin/clang`, put there by the installers), the only one supported ([ADR-0021](../adr/0021-the-clang-of-the-installation-is-the-only-supported-c-compil.md)); `CC` comes before it and reaches any other compiler without support, with a warning, and `clang` on the `PATH` comes after it, for a Grizzly built from source. Neither `cc` nor `gcc` is looked for. On macOS the installed Clang gets Apple's SDK with `-isysroot` from `xcrun --show-sdk-path`, unless `SDKROOT` is set. `grizzly --version` names the C compiler and its version on a second line. It is called with `-std=c11 -g -O0`, so a debugger stops on every Grizzly line, or with `-std=c11 -O2` for `--release`, which keeps every check because the checks are in the generated C. The development build compiles one C file per module; the release build compiles a single unit, `grz_unit.c`, that defines `GRZ_SINGLE_UNIT` and includes every module, so the program's functions (marked `GRZ_FN`) become internal and the C compiler can inline across modules and drop what is never called; `GRIZZLY_CFLAGS` adds flags at the end. A failure of the C compiler is reported as a defect of the Grizzly compiler.
- Every function starts with the `#line` of its signature, and the `#line` in force is repeated before every C line, so the debugger and the traps always point to the Grizzly line.
- Operands and arguments are evaluated from left to right: every subexpression that has a side effect or can trap goes to its own temporary variable, in order.
- A `ref` parameter is a `T *restrict` in C and a `const ref` a `const T *`; a slice is a struct with a pointer and a length; a method is a C function named with the module prefix, the type and the method (`clock_Time_advance`). A module constant that is a struct, an array or a `str` is a `const` object in read-only memory.
- An enum without data is its tag, an integer of the representation it declares or the smallest one that holds its variants; an enum with data is a struct with the tag and a union of one struct per variant, and is compared and cleaned up by functions generated for it. An optional `T?` is a struct with a `some` flag and the value, except `str?` and the other slices, where a null pointer is `none`. A `switch` whose cases are variants becomes a C `switch` on the tag; any other becomes a chain of `if`, whose last branch has no condition because the `switch` handles every value.
- An error union `T!E` is a struct with an `is_err` flag and a union of the value and the error. A `try` is emitted where the other temporaries are: each error union inside it goes to a temporary followed by an `if` that cleans up the open blocks and returns the error, wrapped in the variant that carries it when the function's error type is another enum; `try ... else` leaves a `do { } while (0)` to its `else` instead ([ADR-0016](../adr/0016-an-error-union-is-a-c-struct-with-a-flag-and-a-union-and-its.md)). When `main` returns an error, the C `main` writes it and its path to standard error and exits with code 1. The development build is compiled with `-DGRZ_ERROR_PATH`.
- A resource (`fs.File`, or a struct or array holding one) is cleaned up at the end of every block of its owner and before `return`, `break` and `continue`; moving it out leaves zeros, which cleaning up ignores.
- In the release build with Clang, an `if` whose two sides only compute a value (each assigns the same local, or each returns, a pure integer or `bool` value) is a choice without a jump: both sides are computed, each checked operation sets its own flag, every flag is tested in one branch that is almost never taken, and inside it the flags of the side taken, so the first one set traps at its operation's line before the value is used (ADR-0021: with Clang 23 a test of the side first costs hailstone 1.23 times C instead of 1.0). The `if` is written twice, under `#if defined(__clang__) && defined(__OPTIMIZE__)` and `#else`, so the development build and a compiler reached through `CC` compile today's form ([ADR-0020](../adr/0020-a-pure-checked-choice-is-emitted-without-a-jump-for-clang.md)).
- A `defer` joins the same list as the cleanups of its block: at every exit of the block (its end, `return` after the returned value is computed, `break`, `continue` and the returns of `try`) the list is written in reverse order, so cleanups and deferred statements interleave as they were declared. `check` refuses a deferred statement that would leave the block (`return`, a `break` or `continue` of a loop outside it, a `try` without `else`) or that declares a name (`E0201`). A trap runs none of them.
- Inside `checked(...)`, every integer operation and conversion written there reports overflow through a flag instead of trapping, and the result is `none` if any of them did not fit; calls inside are not affected. `panic("text")` calls `grz_panic`, which does not return, and counts as a way out of a block for `else` blocks and for "returns on every path".
- A contract (`where` after the parameters) is typed before any body, with only the parameters in scope, and may use parameters, constants and operators; a call inside it is `E0201` until functions that run at compile time exist (Chapter 32). At a call whose arguments the contract uses are known at compile time, `check` evaluates it, and a false result is `E0214` at the argument. Otherwise the contract is a C function `<name>_where` with the same parameters, called after the arguments are evaluated and before the call: a false result is trap `contract` at the line of the call, where the defect is (R14 of `specs/009-cases-and-errors`).
- A type with a range (`type Percent = u8 in 0..101;`) is its base type in C. A value of it is used as its base type everywhere except where that same type is expected; a number enters it only as a constant inside the range (`E0214` outside, `E0202` for a value known only at run time) or through `Percent(x)`, which traps `convert` outside the range, or `Percent.sat(x)`, which stops at its ends. `{}` of a type that holds a range without zero, or a struct initializer that leaves such a field out, is `E0212`. `bounds` gives every value of the type its range and every parameter that is never assigned what its contract says (`p <= 100`, joined with `&&`); an operation whose result interval fits its type is emitted without the overflow check, and `a[i]` whose interval is inside the array without the bounds check.
- Grizzly names keep their name in C; a name that clashes with C (a keyword, a macro of the included headers, `_` at the start) is renamed as `specs/001-nucleo/spec.md` D34 says.

## Interfaces

- Called by: people and tools through the command line.
- Calls: the C compiler, as a child process. Embeds the [C runtime](runtime.md) in every generated program.

## Decisions

- [ADR-0001](../adr/0001-pipeline-architecture-for-the-compiler.md): four phases in the pipeline style.
- [ADR-0002](../adr/0002-compiler-written-in-rust-with-no-dependencies.md): Rust, no dependencies, hand-written parser.
- [ADR-0003](../adr/0003-emit-c11-and-rely-on-an-existing-c-compiler.md): emit C11 and call an existing C compiler.
- [ADR-0007](../adr/0007-clang-as-the-reference-c-compiler-gcc-still-supported.md): Clang as the reference C compiler, GCC still supported.
- [ADR-0021](../adr/0021-the-clang-of-the-installation-is-the-only-supported-c-compil.md): the Clang of the installation is the only supported C compiler.
- [ADR-0009](../adr/0009-installers-bring-clang-download-on-windows-system-compiler-elsewhere.md): the installers bring Clang; the driver looks in the installed toolchain.
- [ADR-0005](../adr/0005-linux-macos-and-windows-from-the-first-release.md): Linux, macOS and Windows.
- [ADR-0011](../adr/0011-ownership-and-references-checked-over-the-typed-tree.md): ownership and references checked by a phase over the typed tree.
- [ADR-0013](../adr/0013-contributions-through-reviewed-pull-requests-and-the-protocol.md): the phase order is checked by a test, and contributions go through reviewed pull requests.
- [ADR-0015](../adr/0015-opening-and-reading-a-file-return-an-fs-error-writing-still.md): opening and reading a file return an `fs.Error`.
- [ADR-0016](../adr/0016-an-error-union-is-a-c-struct-with-a-flag-and-a-union-and-its.md): the C layout of an error union, `try` without a lowering phase, and the error path.
- [ADR-0020](../adr/0020-a-pure-checked-choice-is-emitted-without-a-jump-for-clang.md): a pure checked choice is emitted without a jump for Clang.
- [ADR-0023](../adr/0023-tests-run-one-per-process-and-fmt-keeps-the-author-s-lines.md): tests run one per process, and `fmt` keeps the author's lines.
- [ADR-0024](../adr/0024-the-backing-type-of-an-enum-follows-its-name-as-in-c23.md): the backing type of an enum follows its name, as in C23.
- [ADR-0025](../adr/0025-templates-are-checked-once-at-their-definition-and-emitted-o.md): templates are checked once at their definition and emitted once per instance.
- [ADR-0026](../adr/0026-the-standard-library-is-written-in-grizzly-and-embedded-in-t.md): the standard library is written in Grizzly and embedded in the compiler.
- [ADR-0027](../adr/0027-a-collection-with-an-allocator-is-a-reference-to-it.md): a collection with an allocator is a reference to it.
