---
id: 23
title: Tests run one per process and fmt keeps the author's lines
status: accepted
date: '2026-12-15'
version: v0.3.0
subsystems: [compiler, runtime, acceptance]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0023: Tests run one per process and fmt keeps the author's lines

## Context

Stage 3 ends with the tools of Chapters 2, 19 and 20: tests written in the language with `@test`, `@trap(kind)` and `assert`, the `grizzly test` command that runs them, and `grizzly fmt`, the one style of the language (FEAT-018, FEAT-019, `specs/014-tests-and-fmt`). The book asks that every test run isolated, that a failure or a trap in one does not touch the others, that tests run in parallel, that a build carry nothing of them, and that the generated C of a test run be compiled with the sanitizers on. It also asks for a single style with no options. The compiler stays one crate with no dependencies and no `unsafe` (ADR-0002), and runs on Linux, macOS and Windows (ADR-0005).

## Decision

- `@test` and `@trap(kind)` are attributes of a function, written on the lines before it, `@trap` above `@test`. A test takes no parameters and returns `void` or `void!E`. Every other attribute, and every misuse of these two, is `E0217`; the attributes of later stages are named as not available yet.
- `assert(cond)` and `assert(cond, format, values...)` are a builtin in every function. A false condition writes `assert failed at <file>:<line>: <condition as written>`, then the formatted text on the next line, and exits with 101 like every trap. The message's values are computed only when the condition is false.
- `build`, `run` and `emit-c` check the tests with the program and leave them out of the C, so the executable is the same with and without them.
- `grizzly test` builds one test program whose entry point runs the test named by its argument, or lists them with `--grz-list`. The driver runs each selected test in its own process, as many at a time as the machine has threads, and judges the end of each by its exit code and its first words on standard error: 0 passes; 101 with `trap: <kind> at` passes only under `@trap(<kind>)`; 101 with `assert failed at`, 1 with `returned <Error>`, a sanitizer report or a signal fail. The results are written in the order the tests are written, as the book shows them. On Linux and macOS the test program is compiled with `-fsanitize=address,undefined`.
- `grizzly fmt` prints the file from its tokens, with the comments the lexer keeps on request. It decides the spaces between tokens, the indentation, the place of braces and one statement per line; it keeps every comment as written and the author's line breaks, folding blank lines to one. A body or a value written on one line stays on one line. A file that does not parse is refused and left as it is. The rules are those of the book's code: the corpus of `tests/` and of the book in its four languages is already in style, and a test holds it so.

## Alternatives Considered

- **All tests in one process, with `setjmp` around each**: a trap leaves the process in an unknown state, a sanitizer report ends the process, and `exit` in the runtime would have to change.
- **`fork` per test**: not on Windows.
- **Printing the syntax tree for `fmt`**: loses comments and the author's line breaks, and needs every construct to be printable before `fmt` can run on any file.
- **A width-based printer that breaks long lines**: the owner chose to keep line breaks in this stage; breaking long lines is IMP-034.

## Consequences

A test can trap, overflow its stack or trip a sanitizer without touching the others, and the cost is one process start per test, a few milliseconds. The runner needs nothing but the standard library. Writing the results at the end keeps them in a fixed order, at the price of no output until the last test ends. `fmt` can run on any file that parses, comments included, but cannot reflow a long line, and a construct the book has not written yet gets its style when the book writes it. The decision holds while tests are single programs; packages, integration tests in `tests/`, fuzzing and schedules come with their stages and extend the same runner.
