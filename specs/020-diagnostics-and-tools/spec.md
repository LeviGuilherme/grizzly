# Feature Specification: Diagnostics for tools, and the tools of the command

**Feature Branch**: `feat/020-diagnostics-and-tools`

**Created**: 2026-12-20

**Status**: Approved

**Input**: The third of the plans of stage 5 of the roadmap (`specs/roteiro.md`), release v0.5.0, in the order the owner chose on 2026-12-20 (FEAT-091 joins this plan; FEAT-089 and IMP-052 get a plan of their own after it; integration tests and fuzzing come last). The items: IMP-046 (diagnostics and traps as JSON with fixes a tool can apply), FEAT-084 (an explanation of every error code), FEAT-029 (`grizzly fix` and `--watch`), FEAT-027 (`grizzly doc`), FEAT-028 (`grizzly lsp`), FEAT-058 (the debugger shows Grizzly, not C), FEAT-057 (a Tree-sitter grammar), IMP-047 (a skill for writing Grizzly, generated from the book), IMP-048 (a public study of programs written by coding agents) and FEAT-091 (`grizzly check --traps`). The book in `docs/src/` stays the source of truth (ADR-0004); where the book does not say enough for a program to be written, the rule is written in the book first.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| Every message has a code, the file, the line and the column, and may end with `note:` and `help:` | Ch. 2 | Works, as text only |
| `grizzly help E0501` explains a code, with an example of the error and of the fix; `grizzly help test` the options of a subcommand | Ch. 34 | Only the usage text |
| `grizzly check --traps` lists where the program can still trap, with the kind, and how many checks were proven | Ch. 12, 34 | `bench/evaluate.py` counts them from the C |
| `grizzly fix` applies the fixes that keep what the program does and have one right form; `--dry-run`; the rest are listed | Ch. 34 | No |
| `--watch` on `run`, `check` and `test` builds again when a file of the package is saved, redoing only what changed | Ch. 20, 34 | No |
| `///` before an item is its documentation, in Markdown, first line the summary; `grizzly doc` writes pages in `build/doc`; `--list` prints the public interface; `--open` | Ch. 33, 34 | `///` is a plain comment |
| The indented lines of a documentation comment are an example that `grizzly test` compiles and runs (`test lib.Queue (doc) ... ok`) | Ch. 33 | No |
| `grizzly check --docs` points at public items without documentation | Ch. 33, 34 | No |
| `grizzly lsp`: errors while typing, completion, go to definition, the type of a variable, rename in every file, the fix of a message in one click; the editor and the build never disagree | Ch. 2, 34 | No; the VS Code extension only colors |
| In the debugger, breakpoints by `.grz` file and line, variables with their names, slices, optionals and enums shown as in the code | Ch. 34 | Lines and names work; `u8` shows as a character, slices and optionals as C structs, the compiler's temporaries are visible |
| `grizzly lsp` gives semantic colors; the TextMate grammar colors the rest | `docs/architecture/editors.md` | TextMate only |

Not in the book, from the backlog: the JSON form of diagnostics and traps (IMP-046), a Tree-sitter grammar (FEAT-057), a skill generated from the book (IMP-047) and the study of IMP-048.

Out of this plan, with their stages: `--all-targets`, `--all-options` and `--unsafe` of `check` (v0.8.0), `--stacks` and `--lib` of `build`, `bench`, `publish`, `clean`, the pools a function changes on its documentation page (v0.6.0, IMP-006) and the notes of Chapter 26 on functions that wait (v0.7.0).

## Clarifications

### Session 2026-12-20

- Q: How is stage 5 split? → A: in plans in sequence; this is the third, and it carries FEAT-091 (owner, 2026-12-20).
- Q: FEAT-084 is called `grizzly explain`, the book writes `grizzly help E0501`. Which? → A (owner, 2026-12-20): the book's `grizzly help <code>` and `grizzly help <subcommand>`; the text of each code comes from Appendix C, with a failing and a passing example taken from the acceptance suite; no `explain`.
- Q: What does the JSON form look like, and does the runtime change? → A (owner, 2026-12-20): `--format json` on `check`, `build`, `run` and `test` writes one JSON object per line on standard error (JSON Lines), one per diagnostic and one per trap, with the code, the file, the line and column of the start and of the end, the message, the label, the notes, the helps and the fixes as exact text edits; a program's trap stays the runtime's line, and the driver turns it into JSON. The text form does not change.
- Q: Which fixes does `grizzly fix` apply? → A (owner, 2026-12-20): only those of a diagnostic that carries an edit, and a diagnostic carries one only where the book's `help:` has a single form that keeps what the program does; the list of codes is in research R3 and grows code by code, each with a case.
- Q: How does `--watch` see a saved file without a third-party crate? → A (owner, 2026-12-20): by reading the modification times of the package's files four times a second, with the standard library; the build in between is the incremental one of plan 2.
- Q: What does `grizzly doc` write? → A (owner, 2026-12-20): one static HTML page per module and an index in `build/doc`, with its CSS inside, no JavaScript, from a Markdown subset written in the crate (paragraphs, emphasis, code, lists, links, headings); the examples run with `grizzly test`; `check --docs` warns with a code.
- Q: Which requests does `grizzly lsp` answer in this release? → A (owner, 2026-12-20): all the book names: diagnostics as the text changes, completion (names in scope and members after `.`), go to definition, hover with the type, rename of a name in every file of the package, code actions from the fixes, and formatting; over standard input and output, with JSON-RPC and JSON written in the crate. The VS Code extension starts it.
- Q: How does the debugger show Grizzly? → A (owner, 2026-12-20): the compiler emits C type names that say what the value is, and the installation brings Python formatters for GDB and LLDB that show `u8` as a number, `str` as text, slices as their elements, optionals as `none` or the value, error unions and enums by their variant; GDB loads them by itself (a `.debug_gdb_scripts` entry), LLDB through the VS Code extension or one line in `~/.lldbinit`; GDB hides the compiler's temporaries with a frame filter, and LLDB sees them only inside the C block that uses them.
- Q: Where do the Tree-sitter grammar and the skill live? → A (owner, 2026-12-20): the grammar in `editors/tree-sitter/`, its generated parser committed, every code block of the book parsed by it in CI; the skill in `editors/skill/grizzly/` (the open Agent Skills format), generated from the book by `docs/tools/skill.py`, checked in CI with `--check` and attached to each release.
- Q: IMP-048 needs coding agents run over a set of tasks, with API access the sessions and CI do not have. → A (owner, 2026-12-20): it leaves v0.5.0 for v1.0.0, where the complete language is the subject of the study; this plan does not start it.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Diagnostics a tool can read and apply (Priority: P1)

An editor, a script or a coding agent runs `grizzly check --format json` and gets every diagnostic as data: the code, where it starts and ends, the message and an edit to apply. A trap at run time comes the same way.

**Why this priority**: `fix`, `lsp`, the skill and every tool of the stage read this form.

**Independent Test**: every `fail/` case of the suite, through `--format json`, gives the same codes and lines as the text form, and each object is valid JSON with the fields of the contract.

**Acceptance Scenarios**:

1. **Given** a program with two errors, **When** `grizzly check --format json` runs, **Then** two lines, each a JSON object with `code`, `file`, `line`, `column`, `end_line`, `end_column`, `message`, `label`, `notes`, `helps` and `fixes`, and exit code 1.
2. **Given** a program that traps, **When** `grizzly run --format json` runs, **Then** one object with `"kind": "trap"`, the trap kind, the file and the line, and exit code 101.
3. **Given** `E0002` (`=` where `==` is meant), **Then** its `fixes` hold one edit that replaces `=` with `==` at that column.
4. **Given** no `--format`, **Then** the text is byte for byte today's.

### User Story 2 - The explanation of a code (Priority: P1)

Someone who meets `E0214` runs `grizzly help E0214` and reads what the rule is, with a program that breaks it and one that keeps it.

**Independent Test**: `grizzly help` for every code of Appendix C prints a text and two examples; the failing one gives that code and the passing one compiles, checked by a test.

**Acceptance Scenarios**:

1. **Given** `grizzly help E0214`, **Then** the explanation of Appendix C, an example that gives `E0214` and its fix.
2. **Given** a code that does not exist, **Then** an error that says so, and exit code 1.
3. **Given** `grizzly help test`, **Then** the options of `test`.

### User Story 3 - Where a program can still trap (Priority: P1)

A programmer of a service that must not stop runs `grizzly check --traps` and gets each place a check stayed, with its kind and the expression, and how many were proven.

**Independent Test**: the book's `config-reader` gives the listing of Chapter 12 in form; for the suite's programs the count of each kind equals the count `bench/evaluate.py` finds in the C.

**Acceptance Scenarios**:

1. **Given** a program with an index the compiler cannot prove, **Then** a line `file:line  bounds  <expression>`.
2. **Given** a program with no check left, **Then** `0 places can trap, N were proven safe`, and exit code 0.
3. **Given** `--format json`, **Then** one object per place.

### User Story 4 - `grizzly fix` and `--watch` (Priority: P2)

`grizzly fix` applies the fixes the compiler knows and lists what is left; `grizzly run --watch` builds and runs again at every save.

**Independent Test**: each fixable code has a case whose program, after `grizzly fix`, compiles and is equal to the expected file; `--dry-run` changes nothing; `--watch` builds again after a file changes, in a test that writes the file.

**Acceptance Scenarios**:

1. **Given** a package with an `E0210` and an `E0601`, **When** `grizzly fix` runs, **Then** `_ =` is written before the call, the `E0601` stays, and the listing says `1 fix applied, 1 error left`.
2. **Given** `--dry-run`, **Then** the same listing and no file changed.
3. **Given** `grizzly run --watch` and a change to a body, **Then** the program is built and run again, compiling one module.

### User Story 5 - Documentation from `///` (Priority: P2)

A library's author writes `///` comments; `grizzly doc --list` prints the public interface, `grizzly doc` writes pages, `grizzly test` runs the examples and `grizzly check --docs` points at what has none.

**Independent Test**: the `wire` library of Chapter 33 gives the `--list` of the book; its example runs as `test lib.Queue (doc)`; a public function without `///` gives the warning.

**Acceptance Scenarios**:

1. **Given** the `wire` library, **When** `grizzly doc --list` runs, **Then** the listing of Chapter 33.
2. **Given** `grizzly doc`, **Then** `build/doc/index.html` and one page per module, with each public item, its signature and its text.
3. **Given** an example that no longer compiles, **Then** `grizzly test` fails on it.
4. **Given** `--open`, **Then** the index opens with the system's command for it.

### User Story 6 - An editor that knows the language (Priority: P2)

In VS Code, with the extension, errors appear while typing, names complete, F12 goes to a definition, hovering shows a type, F2 renames, and a light bulb applies a fix.

**Independent Test**: a test drives `grizzly lsp` through standard input and output with the messages an editor sends and checks every answer; the extension's tests start the server.

**Acceptance Scenarios**:

1. **Given** an open file with an error, **When** the text changes, **Then** `textDocument/publishDiagnostics` with the code and range, computed from the unsaved text.
2. **Given** a name, **Then** definition, hover, completion and rename answer for it, across the modules of the package.
3. **Given** a diagnostic with a fix, **Then** a code action with its edit.

### User Story 7 - A debugger that shows Grizzly (Priority: P3)

Stopped at a breakpoint in GDB, LLDB or VS Code, a `u8` shows `200`, a `str` its text, a slice its elements, a `u8?` `none` or its value, and the compiler's temporaries do not crowd the list.

**Independent Test**: `tests/debugger.rs` stops in a program with each kind of value and checks what GDB (Linux) and LLDB (macOS) print.

### User Story 8 - Grizzly beyond VS Code, and for agents (Priority: P3)

Neovim, Zed, Helix and GitHub color Grizzly through Tree-sitter; a coding agent learns the language from a skill generated from the book.

**Independent Test**: the Tree-sitter grammar parses every code block of the book without an error node; `docs/tools/skill.py --check` finds the skill current.

### Edge Cases

- A file that does not parse still gives diagnostics, in JSON and in the editor, and the editor keeps its last good information for completion.
- `grizzly fix` never writes a file that then fails to parse; two fixes that touch the same text are applied one at a time, checking again in between.
- `--watch` with a file saved twice in a row builds once; an error leaves the command running.
- A documentation example of a program, not a library, imports the program's modules as a test does.
- The language server receives text in UTF-16 positions (the protocol's default) and the compiler counts characters: the server converts.
- On Windows the debugger of VS Code is the one of the C toolchain; the formatters work with LLDB there too.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `check`, `build`, `run` and `test` accept `--format json` and write the diagnostics and traps as the contract `contracts/json.md` says; without it, the output does not change.
- **FR-002**: a diagnostic may carry edits; only a fix with one right form that keeps what the program does is an edit, and each code that has one has a `pass/` case of the result.
- **FR-003**: `grizzly help <code>` prints the explanation of every code of Appendix C with a failing and a passing example; a test checks that each example gives that code and that its fix compiles; `grizzly help <subcommand>` prints its options.
- **FR-004**: `grizzly check --traps` lists every check left in the generated program, with file, line, kind and the source text, sorted by file and line, and the count proven; the counts per kind equal those in the C.
- **FR-005**: `grizzly fix [--dry-run]` applies the edits, checks again until none is left, never leaves a file that does not parse, and lists the applied fixes and the errors left.
- **FR-006**: `--watch` on `check`, `run` and `test` builds again within a second of a saved change to a file of the package or of a folder dependency, and keeps running after an error.
- **FR-007**: `///` lines before an item are its documentation; `grizzly doc` writes `build/doc`, `--list` prints the public interface in the book's form, `--open` opens the index; examples run with `grizzly test` as `<module>.<item> (doc)`; `check --docs` warns about public items without documentation with a code of its own.
- **FR-008**: `grizzly lsp` speaks the Language Server Protocol 3.17 over standard input and output and answers `initialize`, `shutdown`, `exit`, `textDocument/didOpen`, `didChange` (full text), `didClose`, `didSave`, `publishDiagnostics`, `completion`, `definition`, `hover`, `rename`, `codeAction` and `formatting`; its diagnostics are those of `grizzly check` for the same text.
- **FR-009**: the VS Code extension starts `grizzly lsp` from the `PATH` or a setting, and keeps working as today when it cannot.
- **FR-010**: in a development build, GDB and LLDB show the values of Grizzly as the book writes them, through formatters the installation brings; GDB hides the compiler's temporaries.
- **FR-011**: `editors/tree-sitter/` holds a Tree-sitter grammar with highlight queries that parses every code block of the book without an error node, checked in CI.
- **FR-012**: `editors/skill/grizzly/` holds a skill in the open Agent Skills format, generated from the book by `docs/tools/skill.py`, current in CI, attached to each release.
- **FR-013**: the compiler stays one crate in stable Rust with no `unsafe` and no third-party dependencies (ADR-0002); JSON, JSON-RPC, the Markdown subset and the file watching are written in it.
- **FR-014**: every new rule of the language comes with a `pass/` and a `fail/` case; tests check codes and lines, never texts.

### Key Entities

- **Diagnostic**: code, span, message, label, notes, helps, and now edits; and its JSON form.
- **Edit**: a file, a range and the new text.
- **Trap site**: file, line, kind and the source text of a check left in the C.
- **Documentation**: the `///` text of an item, its summary and its examples.
- **Server state**: the open texts, the last result of checking each package, the positions of names.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: every `fail/` case of the suite gives the same codes and lines in JSON as in text.
- **SC-002**: every code of Appendix C has an explanation and two examples that a test checks.
- **SC-003**: the counts of `check --traps` equal the counts of `bench/evaluate.py` for every program of `bench/programs`.
- **SC-004**: `grizzly lsp` answers a change in a file of the suite's largest package within 100 ms on the session's Linux machine.
- **SC-005**: the Tree-sitter grammar parses all code blocks of the book without an error node.
- **SC-006**: the suite, the book's programs and `bench/run.py` against `dev` are unchanged for programs that use none of the new commands.

## Assumptions

- The editor's language client is written in JavaScript in the extension and may use npm packages (`vscode-languageclient`); the rule of no dependencies is about the compiler crate.
- Tree-sitter's CLI generates the parser in CI, with Node; the generated C is committed so that editors need no generation.
- The JSON form is new and versioned (`"version": 1` in the first object); changing it later is a decision with an ADR.
