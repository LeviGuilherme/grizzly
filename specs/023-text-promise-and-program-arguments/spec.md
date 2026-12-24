# Feature Specification: The promise of text, and the arguments of a program

**Feature Branch**: `levix/project-thread-ohu5wk`

**Created**: 2026-12-24

**Status**: Draft

**Input**: The first of the five plans of stage 6 of the roadmap (`specs/roteiro.md`), release v0.6.0. It takes the open bugs of the release first, and the feature that depends on one of them:

- **BUG-040**: a `str` can hold text that is not valid UTF-8, against what Chapter 6 promises.
- **BUG-028**: an empty literal is accepted for a struct or an array that holds a file.
- **BUG-030**: `grizzly` panics when the reader of its output closes the pipe.
- **BUG-041**: on Windows, a file whose path has an accent is not found.
- **BUG-042**: `grizzly` panics on an argument that is not valid UTF-8.
- **FEAT-101**: the command line arguments as a parameter of `main`.

The book in `docs/src/` stays the source of truth (ADR-0004): Chapters 6, 8, 16, 21 and 34 and Appendix F change first.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| A `str` is a `const u8[]` whose bytes form text in UTF-8 | Ch. 6 | `s[0..2]` of `"ação"` cuts a letter, and `str s = raw[0..2];` takes the bytes `ff fe`, both with no error and no trap. `io.read_line` and `fs.read_line` give the bytes they read, unchecked |
| A `Text` holds valid UTF-8 | Ch. 16 | It holds what the `str` it received held |
| A `{}` for a struct with a `fn` field or for a handle is `E0212` | Ch. 22, 24 | `fs.File f = {};` is `E0212`, but a struct with a file and `fs.File[2]` accept `{}` |
| `void!fs.Error main(const str[] args)`, where `args[0]` is the first argument | Ch. 21, 27 | `E0205`: `main` takes no parameter |
| `grizzly run hex-dump.grz sample.txt` and `grizzly run counter-server -- --port 8080` | Ch. 21, 34 | Both stop with `unexpected argument` |

Not in this plan:

- Walking the letters of a text (`runes`, FEAT-096), and the reading of a file by blocks that completes `hex-dump`: the second plan of the stage.
- The other functions of text (FEAT-093, FEAT-095, FEAT-097 to FEAT-100): the third plan.
- `process.executable()` (FEAT-102): v0.7.0.

## Clarifications

### Session 2026-12-23 (recorded in FEAT-101)

- Q: What is the parameter of `main`, and is the name of the program in it? → A (owner): `const str[] args`, without the name of the program; `void main()` stays valid.

### Session 2026-12-24

Proposed answers, waiting for the owner:

- Q: What does a `str` promise about its bytes? → Proposed: text meant as UTF-8, not checked (rules 1 to 4).
- Q: What is the name of the function that checks it? → Proposed: `s.is_utf8()`, on `str` and on `Text`, which gives `bool`.
- Q: Is an empty literal refused for a type that holds a file? → Proposed: yes, `E0212`, except where a type declares `Zero` (rule 5).
- Q: What does `grizzly run` hand to the program? → Proposed: what comes after the file or folder and is not an option of `grizzly`, and everything after `--` (rules 9 and 10).
- Q: What does `grizzly` do when the reader of its output goes away? → Proposed: it ends at once, in silence, with exit code 141 (rule 12).

## The rules

### Text

1. A `str` is a `const u8[]` that the program treats as text in UTF-8. The two are the same type, and the language does not check the bytes: not when a slice is made, not when a line is read, not when an argument arrives.
2. No text, valid or not, is a memory error. Every operation on a `str` is defined for any bytes: `len` counts them, `[i]` and `[a..b]` count positions in bytes, `==` compares them, and `io.print` writes them as they are.
3. `s.is_utf8()` says whether the whole text is valid UTF-8, as Unicode defines it: no cut sequence, no longer form than needed, no surrogate and nothing above U+10FFFF. The empty text is valid. A `Text` has it too.
4. A `Text` holds the bytes it received. Its bytes still change only through its functions (`E0505`), which keep its count and its unused bytes right.

### Empty values

5. `{}` is `E0212` for a struct or an array, at any depth, that holds a value with no zero value, such as a file. The same holds for a field left out of a literal. A struct that declares `Zero` promises that its zeroed value is valid, so the check stops at it: `Queue<fs.File, 4> q = {};` stays accepted. This is about files only for now; the ranged types that do not hold zero keep the rule of Chapter 12, which looks inside a `Zero` struct too.

### Arguments

6. `main` is `void main()`, `void!E main()`, `void main(const str[] args)` or `void!E main(const str[] args)`. The parameter may have any name. Any other form is `E0205`.
7. `args` holds what was typed after the name of the program, in order, and the name is not in it. Without arguments it is empty. The texts live until the program ends.
8. On Linux and macOS each argument is given with the bytes the system gave. On Windows it is turned from UTF-16 into UTF-8, and half of a pair with no other half becomes U+FFFD. The program starts the same either way (rule 1).
9. `grizzly run <file or folder> a b` hands `a` and `b` to the program. An option of `grizzly` keeps its meaning before `--`, wherever it is, and an unknown one is still a usage error.
10. Everything after the first `--` goes to the program untouched, another `--` and `--watch`, `--format` and `--release` included. With no file or folder named, only what follows `--` is for the program, since the first plain argument is the folder.
11. The other commands keep refusing arguments they do not know, and refuse `--`.

### The command

12. When what reads the standard output of `grizzly` closes it, `grizzly` ends in silence with exit code 141, the one a shell shows for a program stopped by a closed pipe. A closed standard error is ignored and the command goes on.
13. An argument that is not valid UTF-8 is handed to the program as it is. Where `grizzly` itself must read it, it is a usage error (exit code 2), not a panic.
14. On Windows, `fs.open` and `fs.create` read the path as UTF-8, whatever the code page of the system. A path that is not valid UTF-8 is `fs.Error.Other`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Give a program its arguments (Priority: P1)

A person writes a tool that takes the name of a file, runs it with `grizzly run tool.grz ação.txt`, builds it and runs the executable the same way, on the three systems.

**Why this priority**: every command-line program needs it, and the programs of Chapters 21, 27 and 33 start with it.

**Independent Test**: a program that prints its arguments, run by `grizzly run` and as an executable, on each system.

**Acceptance Scenarios**:

1. **Given** a program that prints `args.len()` and each argument, **When** it runs with `a "b c" ""`, **Then** it prints 3 and the three texts, the empty one included.
2. **Given** the same program, **When** it runs with nothing, **Then** it prints 0.
3. **Given** a file `ação.txt`, **When** a program opens `args[0]`, **Then** it reads the file on Linux, macOS and Windows.
4. **Given** `void!fs.Error main(const str[] args)`, **When** the file does not exist, **Then** it ends with `error: fs.Error.NotFound` and exit code 1.
5. **Given** `i32 main()`, `void main(str a)` or `void main(ref str[] args)`, **When** it is checked, **Then** `E0205`.
6. **Given** a package, **When** `grizzly run counter -- --port 8080` runs, **Then** the program receives `--port` and `8080`.

### User Story 2 - Know what a text promises (Priority: P1)

A person reads bytes that may not be text, from a file or an argument, and the book tells what a `str` guarantees and how to check it.

**Why this priority**: it is the blocking bug of the release, and the text functions of the next two plans rest on its answer.

**Independent Test**: the two programs of BUG-040 run with a defined result, and `is_utf8` answers for each.

**Acceptance Scenarios**:

1. **Given** `str s = "ação";`, **When** `s.is_utf8()` and `s[0..2].is_utf8()` are asked, **Then** true and false.
2. **Given** the bytes `ff fe` as a `str`, **When** they are printed, compared, copied into a `Text` and checked, **Then** nothing stops the program, and `is_utf8` is false.
3. **Given** every boundary of the encoding (`7f`, `80`, `c1`, `c2 80`, `e0 9f bf`, `e0 a0 80`, `ed 9f bf`, `ed a0 80`, `f0 8f bf bf`, `f0 90 80 80`, `f4 8f bf bf`, `f4 90 80 80`, `f5`), **Then** `is_utf8` agrees with the Unicode standard.

### User Story 3 - No file that was never opened (Priority: P2)

A person writes a struct with an `fs.File` and the compiler refuses to create it empty.

**Independent Test**: the `fail/` and `pass/` cases of rule 5.

**Acceptance Scenarios**:

1. **Given** `struct Log { fs.File f; u32 n; }`, **When** `Log l = {};`, `Log l = { .n = 1 };` or `fs.File[2] a = {};` is written, **Then** `E0212` on that line.
2. **Given** a struct that declares `Zero` and holds files, **When** it is created with `{}`, **Then** it compiles.
3. **Given** a `Log` as an optional field, **When** the outer struct is created with `{}`, **Then** it compiles, with `none`.

### User Story 4 - Use `grizzly` in a pipe (Priority: P3)

`grizzly --version | head -1` prints one line and nothing else.

**Independent Test**: the output of commands that write much, cut by a reader that stops after one line.

**Acceptance Scenarios**:

1. **Given** a reader that closes after the first line, **When** `--version`, `help`, `emit-c`, `check --traps`, `doc --list` or `test` writes to it, **Then** nothing is written to standard error, and the exit code is 141 when a write failed.

### Edge Cases

- `argc` of zero, which a system may give: `args` is empty.
- An argument of 100 KB, and 10,000 arguments: they arrive whole.
- `grizzly run` with `--watch` and arguments: each run receives them.
- `grizzly run -- a` outside a package: the usage error of a missing file.
- `grizzly test` on a program whose `main` has a parameter: the tests run, and `main` is not called.
- A path on Windows longer than the limit the runtime has today keeps its error.
- A program whose `main` takes no parameter generates the same C as before.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Chapters 6 and 16 state rules 1 to 4, and no other page of the book, the library's comments or the compiler's messages says that a text is always valid UTF-8.
- **FR-002**: `is_utf8` exists on `str` and `Text`, in the library and in the editor's completion.
- **FR-003**: The compiler follows rule 5 for `{}`, for a field left out, and for the starting value it suggests.
- **FR-004**: The compiler accepts the four forms of `main` and refuses the others (rule 6).
- **FR-005**: A program receives its arguments by rules 7 and 8 on the three systems, from `grizzly run` and from the shell.
- **FR-006**: `grizzly run` follows rules 9 to 11, for a file, a folder, a package and `--watch`.
- **FR-007**: `grizzly` follows rules 12 and 13 in every command.
- **FR-008**: `fs.open` and `fs.create` follow rule 14.
- **FR-009**: The first program of Chapter 21 that needs only the arguments is a case of the suite as soon as the reading by blocks exists (plan 2); until then a case of this plan covers `args`.

## Success Criteria *(mandatory)*

- **SC-001**: Each rule has its case, and each acceptance scenario runs in CI on the three systems, or on the ones it names.
- **SC-002**: The C of every program of `bench/` and of the suite whose `main` has no parameter is the same as in `dev`, except where a file is opened.
- **SC-003**: No case of the suite that passes today is changed, except one that creates an empty file inside a struct or an array, if there is one; it is listed in the pull request.
- **SC-004**: `cargo test` passes with the sanitizers, and the five bugs are closed with a regression case each.

## Assumptions

- Targets with no operating system arrive in stage 8. There `main` has no arguments to receive; the item of those targets decides the error.
- Rule 5 refuses programs that compile today. The version is below 1.0.0, and the release notes say it.
- The walk by letters of FEAT-096 will give U+FFFD for each byte that is not part of a valid letter, which follows from rule 1; the second plan writes it in the book.
