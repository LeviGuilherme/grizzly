# Research: Diagnostics for tools, and the tools of the command

## R1. The JSON form (IMP-046)

- **Decision**: a module `json` in the foundation writes and reads JSON (objects, arrays, strings with escapes and `\u` pairs, numbers, booleans, null), with unit tests from RFC 8259's examples. `diag::Diagnostic` gains `edits: Vec<Edit>` (file, start and end as line and column, text). `--format json` writes, on standard error, one object per line: first `{"kind":"start","version":1}`, then `{"kind":"diagnostic", ...}` and, for `run` and `test`, `{"kind":"trap","trap":"bounds","file":...,"line":...}`, which the driver builds from the runtime's `trap: <kind> at <file>:<line>` line, so the runtime does not change. Columns count Unicode scalar values, as the text form does. The contract is `contracts/json.md`.
- **Rationale**: JSON Lines streams, a tool reads it with one call per line, and the first line versions it. Diagnostics already hold everything except the edits.
- **Alternatives**: one JSON array at the end (nothing until the end, worse for `--watch`); SARIF (large, made for static analysis reports, not for edits an editor applies; a SARIF writer can be built on this form later).

## R2. `grizzly help <code>` (FEAT-084)

- **Decision**: the book's command, not `explain`. `docs/tools/explain.py` writes `src/explain/<code>.txt` from Appendix C (the English catalog, `docs/po/en.po`, since the compiler's messages are in English) and from two cases of the suite chosen per code (`tests/explain.toml` names them): a `fail/` case that gives the code and a `pass/` case that is its fix. The files are embedded with `include_str!`; `--check` runs in CI, and a test checks that every code the compiler can emit has one.
- **Rationale**: the book names the command (Chapter 34); the explanations stay in step with Appendix C, and the examples are cases the suite already checks.
- **Alternatives**: texts written by hand in the crate (drift from the book).

## R3. Fixes and `grizzly fix` (FEAT-029)

- **Decision**: an edit is attached where the `help:` has one form that keeps what the program does. First set, each with a `pass/` case of the fixed program and a check that `fix` reaches it:

  | Code | Fix |
  | --- | --- |
  | `E0002` | the missing `;` is added at the end of the statement (the compiler has no `=` for `==` help to attach an edit to) |
  | `E0210` | `_ = ` before the call |
  | `E0205` | the misspelt parameter name becomes the one that exists, when there is one at distance 1 or 2 |
  | `E0302` | `pub` before the item, in its module |
  | `E0505` | `const ref` becomes `ref` in the parameter |
  | `E0603` | the `case` that is never reached is removed, with its body |
  | `E0601` | none: the case to add needs a body only the programmer knows |

  `fix` runs `check`, applies the edits of one file from the end to the start, checks again, and stops when there are none or after ten rounds; an edit whose result does not parse is dropped and its diagnostic listed. The listing is the book's: `file:line  code  what changed`, then `N fixes applied, M errors left`.
- **`--watch`**: the driver keeps the modification time and size of every file of the package and of its folder dependencies, reads them every 250 ms with `std::fs::metadata`, waits 100 ms after a change for writes to end, and runs the command again (the incremental build of plan 2 makes it cheap). An error prints and the loop goes on. `Ctrl+C` ends it.
- **Alternatives**: the operating systems' change notices (inotify, FSEvents, ReadDirectoryChangesW) need either `unsafe` system calls or a crate.

## R4. Documentation (FEAT-027)

- **Decision** (as built: the comments are read from the text right above each item of the parsed module, `src/docs.rs`, so the lexer, the parser and `grizzly fmt`, which already keeps comments, are unchanged; a test of an example is named after the module as the compiler names it, `wire.Queue (doc)` for a library's `lib.grz`, and the book follows; the messages about an example name its line in the comment through `SourceMap::add_mapped`): the `///` lines are the documentation of the next item (function, struct, enum, interface, constant, type, field, method, variant); a module's first `//!` lines are its own. `src/markdown.rs` turns the subset the book uses (paragraphs, `*`/`_` emphasis, `` ` `` code, fenced and indented code, lists, links, `#` headings) into HTML, escaping the rest. `src/doc.rs` writes `build/doc/index.html` (the modules and their summaries) and `build/doc/<module>.html` (each public item, its signature as `grizzly fmt` prints it, its bounds and its text), with one embedded CSS and no JavaScript. `--list` prints the public interface in the form of Chapter 33. `--open` runs `xdg-open`, `open` or `cmd /c start`. Indented lines are examples: `grizzly test` wraps each in a test in the item's module and names it `<module>.<item> (doc)`. `check --docs` gives the warning `W0001` for a public item without documentation (warnings are new: they do not change the exit code unless `--deny-warnings`).
- **Rationale**: the book's pages need no server; the subset covers every `///` the book writes.
- **Alternatives**: CommonMark complete (large for no gain now); a search box in JavaScript (later, with publishing in v0.9.0).

## R5. The language server (FEAT-028)

- **Decision**: `src/lsp.rs` reads `Content-Length` framed JSON-RPC messages from standard input with the JSON of R1, keeps the open texts in memory, and after every change, once 150 ms pass without another, checks the package of the file with the open texts in place of the files (the `SourceMap` takes a text for a path). It answers from the typed tree and a new index of names (`src/names.rs`: every declaration and every use, with spans), kept from the last check that parsed: definition and rename from the uses of a declaration, hover from the type of the name, completion from the names in scope at the position and the members of the type before `.`, code actions from the edits of R3, formatting from `fmt`. Positions are converted between UTF-16 and characters per line. The VS Code extension gains `vscode-languageclient`, starts `grizzly lsp` (setting `grizzly.path`, else the `PATH`), and keeps the TextMate colors when the server cannot start.
- **Rationale**: Chapter 2 promises that the editor and the build never disagree, which holds when the server is the compiler. The front end checks an 11-module package in 3 ms (plan 2, R7), so a full check per change is fast enough; checking per module stays IMP-057.
- **Alternatives**: a separate server program (two compilers that drift); incremental parsing per keystroke (not needed at these sizes).

## R6. The debugger (FEAT-058)

- **As built**: the C already named slices `grz_sl_<T>`, arrays `grz_arr_<T>_<N>`, optionals `grz_opt_<T>` and error unions `grz_res_<T>_<E>`; only `u8` and `i8` gained names (`grz_u8`, `grz_i8`, in both builds, the same machine code). An enum's variants reach the scripts through a string `grz_dbg_<C name>` that the development build keeps (`-DGRZ_DEBUG`). `str` and `u8[]` are both `grz_sl_u8`, so a byte slice whose bytes are printable UTF-8 is shown as text. GDB's safe path is one line of `~/.gdbinit` (`add-auto-load-safe-path`), as Chapter 34 says, since no environment variable sets it; the GDB script is written in pieces of `__asm__`, each under the 4095 characters of a C string. Temporaries were already declared in the block of the statement that uses them; GDB hides them from `bt full` and the debug adapters, not from `info locals`. The VS Code extension adds the scripts to the debug configurations of CodeLLDB (`initCommands`) and of the C/C++ extension (`setupCommands`).
- **Decision**: in the development build the C names its types after Grizzly (`typedef uint8_t grz_u8;` and the like, slice structs `grz_slice_u8`, optionals `grz_opt_<T>`, error unions `grz_res_<T>_<E>`), which the formatters match by name. `src/rt/debug/grizzly_gdb.py` and `grizzly_lldb.py`, installed under `share/grizzly/debug/`, print `u8`/`i8` as numbers, `str` as quoted text, slices as `[a, b, c]` (at most 100 elements), `T?` as `none` or the value, `T!E` as the value or `error(Variant)`, enums by their variant and fields. GDB loads its script by an inline `.debug_gdb_scripts` section that the runtime header emits in the development build (`gdb` asks for the safe path once; the installer's `env` adds it); a GDB frame filter drops locals named `grz_t*`. LLDB loads its script through the VS Code extension's debug configuration (`initCommands`) or one line in `~/.lldbinit`; it cannot hide locals, so the emitter declares each temporary in the innermost C block that uses it. The release build does not change.
- **Rationale**: debuggers already read names and lines from the C; only values and types need formatting, which both debuggers do in Python.
- **Alternatives**: DWARF written by the compiler (only with the LLVM path, v1.4.0); renaming temporaries to something shorter (still visible).

## R7. Tree-sitter (FEAT-057)

- **Decision**: `editors/tree-sitter/grammar.js` written from Appendix E, with `queries/highlights.scm`; `src/parser.c` generated by `tree-sitter generate` and committed, so editors build it without Node. A CI job installs the Tree-sitter CLI with npm and parses every code block of the book (`docs/tools/extract_cases.py` already finds them) with `tree-sitter parse --quiet`, failing on an error node; it also checks that the committed parser matches the grammar.
- **Alternatives**: publishing to npm and crates.io now (an outward step for the owner, with the editors' packages, after the release).

## R8. The skill (IMP-047)

- **Decision**: `docs/tools/skill.py` writes `editors/skill/grizzly/SKILL.md` (front matter with name and description, the commands, the check, fix and test loop, the rules a program must keep) and `references/` with the book's summaries of each chapter, Appendix C and the grammar, from the English catalog; `--check` in CI; the release attaches `grizzly-skill-<version>.zip`. It describes the language and the commands, and it is about Grizzly, not about who writes the code.
- **Alternatives**: a skill written by hand (drifts from the book).

## R9. `grizzly check --traps` (FEAT-091)

- **Decision**: `emit` already writes one call of the runtime per check left (`grz_index_*`, `grz_add_*`, `grz_trap("<kind>", ...)`); it records each one, with its span, kind and the source text of the expression, in a list the driver prints sorted by file and line, as Chapter 12 shows; `bounds` counts the checks it removes, which gives "N were proven safe". `--format json` gives one object per place. A test compares the counts per kind with `bench/evaluate.py`'s for every program of `bench/programs`.
- **Rationale**: the list comes from what is emitted, so it cannot disagree with the program.

## R10. IMP-048

- **Decision (owner, 2026-12-20)**: moved to v1.0.0. The study needs coding agents run over a set of tasks in three languages, with access to their services that neither the sessions nor CI have, and its subject is the complete language. Nothing of it is in this plan.

## R11. Error and warning codes

| Code | What | Where |
| --- | --- | --- |
| `W0001` | A public item without documentation, under `check --docs` | the item |

`W0001` opens the group of warnings in Appendix C.
