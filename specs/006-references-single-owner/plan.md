# Implementation Plan: References and single owner

**Branch**: `feat/006-references-single-owner` | **Date**: 2026-12-11 | **Spec**: `specs/006-references-single-owner/spec.md`

## Summary

Stage 2 of the roadmap. The compiler learns slices and `str`, `ref` and `const ref`, the two rules of references, single owner and move with a first resource (`fs.File`), methods, named arguments, `E0210`, `rotl` and `rotr`, and removes the bounds checks Chapter 6 promises. The rules of references and ownership are checked by a new phase over the typed tree, so `check` keeps deciding names and types and `emit` keeps only translating. `probe` (Chapter 5) and `ring-buffer` (Chapter 7) run as the book shows.

## Technical Context

**Language/Version**: stable Rust (2021 edition), no `unsafe`
**Primary Dependencies**: none (ADR-0002)
**Storage**: N/A
**Testing**: `cargo test`: unit tests per module, `tests/etapa-1/`, the new `tests/etapa-2/` and the cases extracted from Chapters 1 to 8 into `tests/book/`
**Target Platform**: Linux, macOS and Windows, Clang as the reference C compiler, GCC supported (ADR-0007)
**Project Type**: compiler, a single crate
**Performance Goals**: the rules of references cost nothing at run time (SC-006); bounds checks removed in the three cases of FR-052
**Constraints**: generated C with no warnings under `-Wall -Wextra -Werror`; no report under the address and undefined-behaviour sanitizers
**Scale/Scope**: test programs of up to a few hundred lines; the analysis is per function and linear in its size times the number of loans

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | One new module per concern: `borrow` (references and moves) and `bounds` (check elimination); each takes the typed tree and returns diagnostics or a rewritten tree; no I/O in either, so they are unit-tested on small trees |
| II. Simplicity First | No lifetimes, no regions solver: origins are sets of places and loans live while a variable that holds them is live. Nothing from later stages (`ref struct`, `E0506`, `E0508`, `Drop`) |
| III. Architecture Style: pipeline | Two phases added between `check` and `emit`, each with one input type and one output type; the driver runs them in order |
| IV. Development Cycle | `tests/etapa-2/` and the book cases are written before each piece; decisions the book does not settle go to the Clarifications of `spec.md` |
| Product requirements (TECH_SPEC) | Located traps, diagnostics in the book's format, emitted C with no hidden fields, CI on the three platforms |
| Architecture decisions | Follows ADR-0001 to ADR-0010; adds ADR-0011 (below) |

Re-checked after the design below: no violation.

## Project Structure

### Documentation (this feature)

```text
specs/006-references-single-owner/
├── spec.md
├── plan.md            # this file
├── tasks.md           # from /speckit-tasks
└── checklists/requirements.md
```

The research decisions, the data model and the contracts are short enough to live in this plan, as in the earlier features.

### Source Code (repository root)

```text
src/
├── lexer.rs        # `..` already exists; `_` as a discard target
├── ast.rs          # slice types, param modes, methods in structs, named args, `_ =`, `for (x in e)`
├── parser.rs       # the new forms above
├── types.rs        # Ty::Slice, Ty::Str, Ty::File; `is_resource`, `holds_reference`
├── sigs.rs         # param modes, methods and type functions per struct, `Self`, std.fs signatures
├── check.rs        # names and types of the new forms, `&` marks (E0502), E0505, E0205, E0210, E0509 syntax-level part
├── tast.rs         # Slice, Borrow, MethodCall lowered to Call, Discard, ForEach, IndexKind
├── borrow.rs       # NEW: origins, loans, liveness, moves (E0501, E0503, E0504, E0509), drop points
├── bounds.rs       # NEW: removes bounds checks in the three proven cases
├── emit.rs         # slices, pointers with `restrict`, method names, drops, std.fs calls
└── rt/grz_rt.h     # slice helpers, checked slice index and range, read_line, ask_str, fs, rotl/rotr
tests/
├── etapa-2/{pass,trap,fail}/
└── book/            # regenerated with Chapters 5 to 8
docs/tools/extract_cases.py   # CHAPTERS gains ch05 to ch08
```

**Structure Decision**: the single crate of stage 1, with two new phases.

## Compiler phases

```text
AST ─(2) sigs─▶ signatures ─(3) check─▶ typed tree ─(3b) borrow─▶ diagnostics + drop points
                                                    └─(3c) bounds─▶ typed tree with proven indexes ─(4) emit─▶ C
```

`borrow` runs only when `check` reported no error, so it never sees error types. A program with a `borrow` error does not reach `bounds` or `emit`.

## Design decisions (research)

**R1. Types.** `Ty::Slice { elem, mutable }` for `T[]` and `const T[]`; `Ty::Str` is its own variant that behaves as `const u8[]` everywhere except formatting and equality, so the UTF-8 promise has a home. `Ty::File` is the first resource. A parameter carries a mode, `Value`, `ConstRef` or `Ref`, outside the type, because `ref` is a way of passing, not a type a variable can have. *Alternatives*: a `Ty::Ref` type, which would allow `ref` locals the book does not have.

**R2. Places and origins.** A place is a local plus a field path (`t.hour`), with array elements and slices collapsing to their array. An origin is a set of places, or `static` for text literals. A reference value gets its origin when it is created: `a[i..j]` and `&a[i..j]` from `a` (or from `a`'s origin when `a` is itself a slice), a call result from the origins of the arguments passed to reference parameters (FR-016), a struct value from the union of its reference fields. Two places overlap when one is a prefix of the other; `t.hour` and `t.minute` do not.

**R3. Loans and liveness (the second rule).** Each variable whose type holds a reference carries its origin. A backward liveness pass over the function body, which treats `while` and `for` as loops so that a use in a later iteration keeps a variable live, gives the points where each variable is still going to be used. At a write to a place `P`, or a `&P` argument, any live variable other than the one written whose origin overlaps `P` makes it `E0501`, with the notes of FR-015 taken from where the variable got that origin and its next use. Within a call, arguments are checked against each other for FR-012. *Alternatives*: lexical scopes, which would refuse the book's `buffer[0] = 'x'` example; a full region solver as in Rust, far more than the book's rules need.

**R4. Outliving (the first rule).** At `return`, the origin of the returned value may contain only places rooted in reference parameters, or `static`. Anything rooted in a local or a value parameter is `E0504`, naming the place (`` `wake.label` refers to `buffer` ``).

**R5. Self-reference.** Assigning to a field of `v` a value whose origin contains a place rooted in `v` is `E0509`.

**R6. Moves and drops.** A forward pass tracks, per resource variable, whether it is moved on all paths, some paths or none. A use when moved on some path is `E0503`, with the note of the move. At the end of a scope, a resource not moved on any path is dropped; one moved on some paths only gets a drop flag (a `bool` in C, set when moved). `borrow` returns the drop points; `emit` writes them in reverse order of declaration, before every `return`, `break` and `continue` that leaves the scope. *Alternatives*: refusing conditional moves, which the book does not ask for.

**R7. Methods.** A function inside a struct is a method when its first parameter's type is the struct (or `Self`), otherwise a type function. `check` lowers `v.m(a)` to a plain call with `v` as the first argument and an implicit `&` when the first parameter is `ref`, so `borrow` and `emit` see ordinary calls. The C name is `<module>_<Type>_<name>`.

**R8. Named arguments.** The parser keeps `.name = expr` arguments; `check` places them by name after the positional ones and reports `E0205` for an unknown name (with the closest parameter by edit distance), a duplicate or a missing one. Evaluation stays left to right as written.

**R9. Unused results.** `check` reports `E0210` for an expression statement whose type is not `void`. `_ = expr` is a statement that evaluates and discards.

**R10. Bounds elimination.** `bounds` marks an index as proven in three cases: the element variable of `for (x in a)` (emitted as a pointer walk, no index at all); `a[e & M]` where `a` is an array of length `M + 1`, a power of two; and `a[i]` inside the `then` block of `if (i < a.len())` (also `if (i >= a.len()) { return/break/continue }` before it), when neither `i` nor `a` is assigned between the condition and the index. Anything else stays checked. *Alternatives*: a general range analysis, left to a later stage.

**R11. `std.fs` for stage 2.** `fs.open`, `fs.create`, `fs.write`, `fs.read_line`, closing only by drop. A failure is trap `io`. Stage 3 changes `fs.open` and `fs.create` to return `fs.File!fs.Error`, as Chapters 12 and 21 show; that change is expected and noted in the roadmap of the stage.

**R12. Emitted C.** A slice is `struct { T *ptr; size_t len; }`, one typedef per element type; `str` is the `u8` slice. `ref T` is `T *restrict`, `const ref T` is `const T *`. A text literal is a `static const` array and a slice over it. Struct equality compares field by field (never `memcmp`, because of padding). `rotl` and `rotr` are runtime functions with the count reduced modulo the width, written without undefined shifts.

## Contracts

The user-facing contract of a compiler is the language and its messages:

- **Diagnostics**: the codes of the spec's table, in the book's format (D14 of stage 1), with the exact `note:` and `help:` lines the book shows for `E0210`, `E0501`, `E0502`, `E0503`, `E0504`, `E0505`, `E0509` and `E0205`.
- **Standard library added**: `io.read_line(ref u8[] buffer) -> str`, `io.ask_str(str prompt, ref u8[] buffer) -> str`, `fs.open(str path) -> fs.File`, `fs.create(str path) -> fs.File`, `fs.write(ref fs.File file, str text)`, `fs.read_line(ref fs.File file, ref u8[] buffer) -> str`, and the integer methods `rotl(n)` and `rotr(n)`.
- **Traps added**: `io` (a file that cannot be opened or written).

## Validation (quickstart)

1. `cargo test` runs `tests/etapa-1/`, `tests/etapa-2/` and `tests/book/`.
2. `python3 docs/tools/extract_cases.py --check` reports the book cases of Chapters 1 to 8 up to date.
3. `grizzly run probe.grz` with the book's input prints the book's output, for each version of Chapter 5; `grizzly run ring-buffer.grz` with `8` prints the eight lines and `2 bytes perdidos`.
4. The C of `ring-buffer` contains no `grz_check_index` call inside `show`'s `for` loop body other than for `ring.data[at]`, and none for `for (b in ring.data)`.

## Complexity Tracking

None: no constitution violation.

## Dev Cycle Protocol

### Backlog items and release

FEAT-008, FEAT-009, FEAT-010, FEAT-011 and FEAT-012, in release `v0.2.0` (References and single owner). FEAT-013 (risk prototype), FEAT-054 (`--target`) and FEAT-058 (debugger) belong to the same release and get their own plans after this one.

### Tests (quality-assurance)

- `tests/etapa-2/`: `pass/` cases per requirement (slices, `str`, `ref`, `const ref`, moves and drops with `fs.File` writing a temporary file, methods, type functions, `Self`, named arguments, `_ =`, struct equality, constant tables, `rotl`, `rotr`); `trap/` cases (slice bounds, slice range, `io`); `fail/` cases for every code of the spec, including the edge cases (conditional move, move in a loop, use in a later iteration, slice of slice, several reference parameters).
- `tests/book/`: Chapters 5 to 8 extracted; `probe` and `ring-buffer` with `// stdin:` input.
- A test that every drop happens once: a `fs.File` moved through two functions writes exactly the expected lines.
- Unit tests in `borrow.rs` (overlap of places, liveness across loops, origins through calls) and `bounds.rs` (the three cases and near misses).
- Manual suite: no new test; MT-EDIT-001 and the debugger test still apply. The new code adds nothing that cannot be automated.
- Acceptance criteria: SC-001 to SC-007.

### Documentation (architecture-docs, user-docs)

- Edit in place `docs/architecture/compiler.md` (the two new phases, places, origins, loans, drops), `runtime.md` (slices, `std.fs`, trap `io`, rotations) and `acceptance.md` (stage 2 and the extracted chapters).
- New ADR-0011: "References and moves are checked by a phase over the typed tree, with loans that live while a variable holding them is live", with the alternatives of R3 and R6.
- README: the features list says what stage 2 adds. The book needs no change unless an example disagrees with the rules; any such difference goes to the author first (roadmap rule).

### CI, release and observability (devops-release)

No workflow change: the suite already runs on the three platforms with sanitizers, and the extractor check picks up the new chapters. Version `0.2.0` (minor, a roadmap stage, ADR-0006), bumped on `dev` when the stage is complete, in the files of `devops.version_files`. Diagnostics are the compiler's own messages; no telemetry.

### Security, migration and rollback

No secrets, no stored data, no network. `std.fs` touches only the paths the program names. Programs of stage 1 keep compiling (SC-001). Rollback is reverting the merge on `dev`.

## Execution steps and milestones

1. **M1 Slices and `str`**: types, slicing, `.len()`, indexing, `for (x in a)`, `str` literals and formatting, `io.read_line`, `io.ask_str`; book Chapter 5 up to the first `read_line`.
2. **M2 `ref` and `const ref`**: param modes, `&` marks, `E0502`, `E0505`, `restrict`; `tally` and `keep`.
3. **M3 The two rules**: `borrow.rs` with places, origins, liveness and loans; `E0501`, `E0504`, `E0509`; the whole of Chapters 5 and 6 except moves.
4. **M4 Single owner**: `fs.File`, moves, drop points and flags, `E0503`.
5. **M5 Structs and methods**: methods, type functions, `Self`, named arguments, `E0210`, `_ =`, struct equality, constant tables; Chapters 7 and 8; `ring-buffer`.
6. **M6 Bounds and rotations**: `bounds.rs`, `rotl`, `rotr`.
7. **M7 Book and docs**: extractor for Chapters 5 to 8, every book case passing, architecture pages, ADR-0011, README.
