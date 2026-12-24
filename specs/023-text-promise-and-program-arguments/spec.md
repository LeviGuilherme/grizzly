# Feature Specification: The promise of text, and the arguments of a program

**Feature Branch**: `levix/project-thread-ohu5wk`

**Created**: 2026-12-24

**Status**: Approved

**Input**: The first of the five plans of stage 6 of the roadmap (`specs/roteiro.md`), release v0.6.0. It takes the open bugs of the release first, and the feature that depends on one of them:

- **BUG-040**: a `str` can hold text that is not valid UTF-8, against what Chapter 6 promises.
- **BUG-028**: an empty literal is accepted for a struct or an array that holds a file.
- **BUG-030**: `grizzly` panics when the reader of its output closes the pipe.
- **BUG-041**: on Windows, a file whose path has an accent is not found.
- **BUG-042**: `grizzly` panics on an argument that is not valid UTF-8.
- **FEAT-101**: the command line arguments as a parameter of `main`.

The book in `docs/src/` stays the source of truth (ADR-0004): Chapters 5, 6, 8, 12, 16, 20, 21 and 34 and Appendices B, C and F change first.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| A `str` is a `const u8[]` whose bytes form text in UTF-8 | Ch. 6 | `s[0..2]` of `"ação"` cuts a letter, and `str s = raw[0..2];` takes the bytes `ff fe`, both with no error and no trap. `io.read_line` and `fs.read_line` give the bytes they read, unchecked |
| A `Text` holds valid UTF-8 | Ch. 16 | It holds what the `str` it received held |
| `relay` and `child.output.read` give `const u8[]`, and `const u8[] last = "";` | Ch. 26, 27, 33 | The later chapters already keep bytes and text apart |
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

Answers proposed in the plan and approved by the owner on 2026-12-24:

- Q: What does a `str` promise about its bytes? → A (owner): always valid UTF-8, checked (rules 1 to 9). Asked with a decision card; the owner wants the language to serve programs that handle text in many languages.
- Q: What are the names of the functions that make a `str` from bytes and cut one by size? → A (owner): `str.from_utf8(bytes)`, `str.utf8_prefix(bytes)`, `t.set_lossy(bytes)` and `s.fit(n)` (rules 4 to 6).
- Q: What do the two `read_line` do with a line that is not text? → A (owner): `fs.read_line` returns the new `fs.Error.NotText`; `io.read_line` puts `?` in the place of each invalid byte, so that Chapter 5 stays free of errors (rule 7).
- Q: What happens to an argument of the program that is not valid UTF-8? → A (owner): the program stops before `main` with a message and exit code 1 (rule 13).
- Q: Is an empty literal refused for a type that holds a file? → A (owner): yes, `E0212`, except where a type declares `Zero` (rule 10).
- Q: What does `grizzly run` hand to the program? → A (owner): what comes after the file or folder and is not an option of `grizzly`, and everything after `--` (rules 14 and 15).
- Q: What does `grizzly` do when the reader of its output goes away? → A (owner): it ends at once, in silence, with exit code 141 (rule 17).

## The rules

### Text

1. `str` and `const u8[]` are two types. The bytes of a `str` are always valid UTF-8, as Unicode defines it: no cut sequence, no longer form than needed, no surrogate and nothing above U+10FFFF. The empty text is valid.
2. A `str` is accepted where a `const u8[]` is expected, at no cost. The way back is always written: a `const u8[]` or a `u8[]` where a `str` is expected is `E0202`.
3. `s[a..b]` of a `str` gives a `str`. A cut in the middle of a letter is the new trap `utf8`, and with a constant text and constant positions it is the new error `E0402`. The check looks at one byte at each end, and there is none at position 0 or at the length. `len`, `[i]` and `for` keep counting and giving bytes.
4. `str.from_utf8(bytes)` gives `str!text.ParseError`: the same bytes seen as text, or `Invalid`. `str.utf8_prefix(bytes)` gives the longest beginning of the bytes that is valid text, for data that arrives in pieces: the rest waits for the next piece.
5. `t.set_lossy(bytes)` on both forms of `Text` stores the bytes with U+FFFD in the place of each invalid sequence, as the Unicode standard recommends (one for each longest beginning of a letter), and returns the errors of `set`.
6. `s.fit(n)` gives the longest beginning of the text that has at most `n` bytes and does not cut a letter. It never stops the program. It is empty when the first letter is longer than `n`.
7. `fs.read_line` returns `fs.Error.NotText`, a new variant, for a line that is not valid UTF-8, and the next call reads the next line. `io.read_line` and `io.ask_str` put `?` in the place of each invalid byte. In all three, a line longer than the buffer ends at the last whole letter that fits.
8. A `Text` is always valid UTF-8, now by construction: `set`, `append` and `format` receive only text. Its bytes still change only through its functions (`E0505`).
9. A test that receives bytes keeps `const u8[] data`, which is no longer a `str`.

### Empty values

10. `{}` is `E0212` for a struct or an array, at any depth, that holds a value with no zero value, such as a file. The same holds for a field left out of a literal. A struct that declares `Zero` promises that its zeroed value is valid, so the check stops at it: `Queue<fs.File, 4> q = {};` stays accepted. This is about files only for now; the ranged types that do not hold zero keep the rule of Chapter 12, which looks inside a `Zero` struct too.

### Arguments

11. `main` is `void main()`, `void!E main()`, `void main(const str[] args)` or `void!E main(const str[] args)`. The parameter may have any name. Any other form is `E0205`.
12. `args` holds what was typed after the name of the program, in order, and the name is not in it. Without arguments it is empty. The texts live until the program ends.
13. On Linux and macOS an argument is the bytes the system gave, and on Windows its UTF-16 turned into UTF-8. An argument that is not valid text (bytes that are not UTF-8, or half of a surrogate pair) stops the program before `main`, with a message on standard error that gives its position, and exit code 1. A program whose `main` takes no parameter does not look at them.
14. `grizzly run <file or folder> a b` hands `a` and `b` to the program. An option of `grizzly` keeps its meaning before `--`, wherever it is, and an unknown one is still a usage error.
15. Everything after the first `--` goes to the program untouched, another `--` and `--watch`, `--format` and `--release` included. With no file or folder named, only what follows `--` is for the program, since the first plain argument is the folder.
16. The other commands keep refusing arguments they do not know, and refuse `--`.

### The command

17. When what reads the standard output of `grizzly` closes it, `grizzly` ends in silence with exit code 141, the one a shell shows for a program stopped by a closed pipe. A closed standard error is ignored and the command goes on.
18. An argument that is not valid UTF-8 is handed to the program as it is. Where `grizzly` itself must read it, it is a usage error (exit code 2), not a panic.
19. On Windows, `fs.open` and `fs.create` read the path as UTF-8, whatever the code page of the system. A file whose name is not valid text cannot be named by a program; Chapter 12 says it.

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

### User Story 2 - Text that is always text (Priority: P1)

A person writes a service that receives text in many languages, cuts it into pieces of a limited size, and puts together an answer that arrives in blocks. No text in it is ever half a letter without the program knowing.

**Why this priority**: it is the blocking bug of the release, and the text functions of the next two plans rest on its answer.

**Independent Test**: the two programs of BUG-040 are refused or stop at the right line, and the pieces of a text in Portuguese, Arabic, Chinese and with emoji, joined again, give the original.

**Acceptance Scenarios**:

1. **Given** `str s = "ação";`, **When** `s[0..n]` runs with `n` equal to 2, **Then** trap `utf8` on that line; with `n` equal to 3, the text `aç`.
2. **Given** a constant text cut at 2 by constants in the middle of a letter, **Then** `E0402`.
3. **Given** `u8[2] raw = { 0xff, 0xfe };`, **When** `str s = raw[0..2];` is written, **Then** `E0202`; `str.from_utf8(raw)` gives `Invalid`, and `t.set_lossy(raw)` stores two U+FFFD.
4. **Given** a text of any language and any `n` of 4 or more, **When** it is walked with `fit(n)`, **Then** each piece has at most `n` bytes and the pieces joined give the text.
5. **Given** a text given in blocks of 1 to 7 bytes, **When** each block is joined to what was left and read with `utf8_prefix`, **Then** the program prints the whole text.
6. **Given** every boundary of the encoding (`7f`, `80`, `c1`, `c2 80`, `e0 9f bf`, `e0 a0 80`, `ed 9f bf`, `ed a0 80`, `f0 8f bf bf`, `f0 90 80 80`, `f4 8f bf bf`, `f4 90 80 80`, `f5`), **Then** `from_utf8` agrees with the Unicode standard.
7. **Given** a file in Latin-1, **When** it is read with `fs.read_line`, **Then** `NotText` for the lines with accents, and the others arrive.

### User Story 3 - No file that was never opened (Priority: P2)

A person writes a struct with an `fs.File` and the compiler refuses to create it empty.

**Independent Test**: the `fail/` and `pass/` cases of rule 10.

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

- An element of a `List<str>`, a key of a `Map`, a field and an optional of type `str` follow rule 2 as a variable does.
- A template instantiated with `str` and with `const u8[]` gives two instances.
- A file read by the reader of a buffer of 0 to 3 bytes: the line is what fits in whole letters, and may be empty.
- A piece of data with an invalid byte in the middle: `utf8_prefix` stops before it each time. More than 3 bytes left over mean invalid data, not an unfinished letter, and the book says so.
- `argc` of zero, which a system may give: `args` is empty.
- An argument of 100 KB, and 10,000 arguments: they arrive whole.
- `grizzly run` with `--watch` and arguments: each run receives them.
- `grizzly run -- a` outside a package: the usage error of a missing file.
- `grizzly test` on a program whose `main` has a parameter: the tests run, and `main` is not called.
- A path on Windows longer than the limit the runtime has today keeps its error.
- A program whose `main` takes no parameter generates the same C as before.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The compiler keeps `str` and `const u8[]` apart by rules 1 to 3, with `E0202`, `E0402` and the trap `utf8`, and `grizzly check --traps` lists the new trap.
- **FR-002**: The functions of rules 4 to 6 exist in the library and in the editor's completion.
- **FR-010**: The three readings of a line follow rule 7.
- **FR-011**: The book teaches it: Chapter 6 (the type and the cut), Chapter 12 (`NotText`), Chapter 16 (the functions, with a text cut in pieces), Chapter 20 and Appendices B, C and F.
- **FR-003**: The compiler follows rule 10 for `{}`, for a field left out, and for the starting value it suggests.
- **FR-004**: The compiler accepts the four forms of `main` and refuses the others (rule 11).
- **FR-005**: A program receives its arguments by rules 12 and 13 on the three systems, from `grizzly run` and from the shell.
- **FR-006**: `grizzly run` follows rules 14 to 16, for a file, a folder, a package and `--watch`.
- **FR-007**: `grizzly` follows rules 17 and 18 in every command.
- **FR-008**: `fs.open` and `fs.create` follow rule 19.
- **FR-009**: The first program of Chapter 21 that needs only the arguments is a case of the suite as soon as the reading by blocks exists (plan 2); until then a case of this plan covers `args`.

## Success Criteria *(mandatory)*

- **SC-001**: Each rule has its case, and each acceptance scenario runs in CI on the three systems, or on the ones it names.
- **SC-002**: The C of every program of `bench/` and of the suite whose `main` has no parameter is the same as in `dev`, except where a file is opened or a text is cut or read.
- **SC-003**: A case of the suite is changed only where it makes a `str` from bytes, or an empty file inside a struct or an array; each one is listed in the pull request with the rule that asks for it.
- **SC-004**: `cargo test` passes with the sanitizers, and the five bugs are closed with a regression case each.
- **SC-005**: No program of `bench/` is more than 3% slower than in `dev`, timed side by side. If one is, the cause and a proposal go to the owner before the merge.

## Assumptions

- Targets with no operating system arrive in stage 8. There `main` has no arguments to receive; the item of those targets decides the error.
- Rules 2, 3 and 10 refuse or stop programs that compile today. The version is below 1.0.0, and the release notes say it.
- The walk by letters of FEAT-096 needs no answer for an invalid byte, since a `str` has none.
- `{b:c}` of Chapter 21, which arrives in the second plan, writes a byte as a letter: that plan decides what it does from 128 up, so that `Text.format` keeps rule 8.
