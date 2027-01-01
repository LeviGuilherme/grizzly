---
title: Tools
summary: The commands around the compiler that read its diagnostics, its names and its documentation comments - JSON, help, fix, watch, doc and the language server - and the fuzzing search of grizzly test.
code: [src/fuzz.rs, src/json.rs, src/explain.rs, src/explain, src/traps.rs, src/fix.rs, src/watch.rs, src/docs.rs, src/markdown.rs, src/doc.rs, src/names.rs, src/cursor.rs, src/complete.rs, src/uses.rs, src/library.rs, src/std/decl, src/lsp.rs, docs/tools/explain.py]
---

# Tools

The commands around the compiler that read its diagnostics, its names and its documentation comments: JSON, help, fix, watch, doc and the language server.

## Responsibilities

Turning what the compiler knows into tools for the person writing the program, without a second front end: every tool runs the same phases as `build` and reads their results (Chapter 34 of the book). Stage 5 (`specs/020-diagnostics-and-tools`) built them.

## Structure

| Module | Phase | Role |
| --- | --- | --- |
| `json` | foundation | Writes and reads JSON (RFC 8259), with no dependency |
| `names` | foundation | The index of names: what each name is, by its span, recorded by `check` while it runs, only when the language server asks |
| `uses` | signatures | The names the checks do not reach by an expression: walks the declarations, imports, types, patterns, bounds and `from(...)` of the modules after the checks and records them in `names` |
| `library` | driver | The text of the standard library for the editor: the modules `std` has in Grizzly, and `src/std/decl/`, the documented declarations of what the compiler gives itself (`std.io`, `std.fs`, the functions and members of the language) |
| `docs` | reading | The documentation comments (`//!`, `///`) of a module, read from its text, and the examples in them turned into tests |
| `explain` | driver | `grizzly help <code>`: the explanations in `src/explain/<code>.txt`, written by `docs/tools/explain.py` from Appendix C, the English catalog and `tests/explain/<code>/` |
| `traps` | driver | `check --traps`: the checks `bounds` left in the program, by file, line and kind, and the count of the proven ones; given a folder, the driver warns (a `message` in JSON) of the `.grz` files the program does not import, leaving out folders that are other programs |
| `fix` | driver | `grizzly fix`: applies the edits of the diagnostics |
| `watch` | driver | `--watch`: waits for a change of the files of the package |
| `markdown`, `doc` | driver | `grizzly doc`: the pages of the documentation, and `check --docs` (`W0001`) |
| `cursor` | signatures | What the checks know where they reach the cursor of the editor: the type before the `.`, the variables in scope, the fields or arguments not given yet |
| `complete` | driver | The list the editor shows for what `cursor` holds |
| `lsp` | driver | `grizzly lsp`: the language server |
| `fuzz` | driver | `grizzly test --fuzz`: supervises the search, reduces and saves the input that fails |

## Behavior

- **JSON** ([ADR-0033](../adr/0033-diagnostics-and-traps-are-json-lines-on-standard-error-with.md)): `--format json` on `check`, `build`, `run` and `test` writes JSON Lines on standard error: `start`, one `diagnostic` per error or warning with its `fixes`, one `trap` for a trap of `run` or `test` (built from the runtime's line), `trap_site` and `sites` for `check --traps`, and `end` with the counts. The contract is `specs/020-diagnostics-and-tools/contracts/json.md`.
- **Help**: `grizzly help <code>` prints the row of Appendix C in English, its chapter, a program that fails with the code and the same program fixed; `tests/help.rs` checks that each failing example gives its code and each fixed one compiles. `explain.py --check` runs in CI.
- **Fix**: up to ten rounds of check and apply; in each round the edits are applied from the last to the first, an edit that overlaps another is left for the next round, and an edit is kept only when the file still parses after it. A file is written only when its text on disk is the text that was checked. `--dry-run` counts the edits. The suite's `fix/` cases hold a program and the program `fix` must make of it.
- **Watch**: `check`, `run` and `test` with `--watch` run again when a `.grz` or project file of the package changes (size and modification time, polled every 250 ms, run after 100 ms with no other change); `build/` and dot-folders are left out.
- **Doc**: `grizzly doc` writes `build/doc/index.html` and one page per public module, static HTML with the CSS inside and no script; `--list` prints the public items as the book shows them, and `--open` opens the index. `grizzly test` turns each example of a `///` comment (lines indented by four spaces) into a test named `<module>.<item> (doc)`, whose lines report at the line of the comment. `check --docs` gives `W0001` to a public item without documentation, an error under `--deny-warnings`.
- **Fuzzing** ([ADR-0036](../adr/0036-integration-tests-are-dependents-of-the-package-and-the-fuzz.md)): `grizzly test --fuzz <test>` builds the test program with Clang's coverage instrumentation, `GRZ_FUZZ`, optimization and the sanitizers, starts it with `--grz-fuzz`, a file it maps in memory and the saved inputs, and watches the count of inputs run in that file: when the program stops, or the count stands still for a second, the input in the file is the finding. It is run again alone, reduced by removing pieces of halving size while it fails the same way, and saved as the next `NNN` of `tests/inputs/<test>/`. `--seconds` ends the search with 0; a line every ten seconds says how far it went. With a C compiler that is not Clang, `--fuzz` is a usage error.
- **Chosen orders** ([ADR-0062](../adr/0062-a-trap-may-end-one-task-and-a-stuck-group-is-found-while-oth.md)): `grizzly test --schedules n` builds the test program with `GRZ_CHOSEN` and runs each test that has more than one order `n` times, with seeds in a row from one taken from the clock, as many at a time as the machine has threads; it shows the failure with the lowest number. A start of the program runs 16 orders on Linux and macOS (`ORDERS_A_START`), because a start with the detectors on costs more than an order. On macOS a process with the detector of memory costs some 60 ms to start and as much to copy, against 0.4 ms without it, so there the first 17 orders of each test run with every detector and the others, in a second build of the test program, only with the one of undefined behaviour; on Windows, and for a test that receives bytes, each order is a start. `--seed n` runs each test once with that seed.
- **Language server** ([ADR-0034](../adr/0034-the-language-server-is-the-compiler-and-the-debuggers-show-g.md)): `grizzly lsp` reads framed JSON-RPC from standard input, keeps the open texts, checks the package 150 ms after the last change with those texts in place of the files (`modules::set_open_files`), and answers definition, hover, rename, code actions and formatting from the last check that parsed. When the text changed since that check, a place is moved between the two texts, and a rename is refused in a file that does not parse. The program it checks has more than the one `build` compiles: the files of `tests/`, every open file of the package that nothing imports (`modules::set_also`) and, without a package, the nearest `main.grz` above that imports the file. Go to definition enters the standard library through read-only copies written beside the cache of dependencies, `$GRIZZLY_HOME/std/<version>/`, each prepared apart and put in place whole, because two servers may write it at once. A rename changes only places that hold the old name, refuses what the package does not declare, and is checked before the editor gets it: when the new name would add an error, the answer is that error. A completion runs a check of its own on the text as it is: the word at the cursor is replaced by a mark (`names::CURSOR`), the parser forgives what is missing to close the statement that holds it, and `check` notes what it knows when it reaches the mark, so the answer follows the rules of the language with no copy of them. Where no check reaches (the type of a field, a file with an open block), the names of that check, then of the last one that parsed, answer. Where a statement, a `case` or an item of a file can start, which `complete::structures` reads from the tokens before the word, and when nothing follows it on the line, the keyword gives way to a snippet with its structure; a client that does not declare `snippetSupport` gets the plain words. At a `case` of a `switch`, a second check with a `case` at the mark says the enum and, by the same analysis as `E0601`, the variants no other `case` handles, and one item writes them all. After Enter (`textDocument/onTypeFormatting`), `fmt::line_at` counts the brackets open at the new line, as the style does but from the tokens alone, because the file may not parse yet, and the answer moves that line and the closing bracket the editor put after it. The VS Code extension starts it ([editor support](editors.md)).

## Interfaces

- Called by: people, editors and any program through the command line and LSP.
- Calls: the phases of the [compiler](compiler.md), through `driver`.

## Decisions

- [ADR-0033](../adr/0033-diagnostics-and-traps-are-json-lines-on-standard-error-with.md): diagnostics and traps as JSON Lines on standard error, with the edits that fix them.
- [ADR-0034](../adr/0034-the-language-server-is-the-compiler-and-the-debuggers-show-g.md): the language server is the compiler, and the debuggers show Grizzly through Python formatters.
- [ADR-0036](../adr/0036-integration-tests-are-dependents-of-the-package-and-the-fuzz.md): the fuzzing search is an engine of our own on Clang's coverage.
- [ADR-0038](../adr/0038-the-arguments-of-a-program-are-a-const-slice-of-texts-given.md): the arguments `grizzly run` hands to the program.
