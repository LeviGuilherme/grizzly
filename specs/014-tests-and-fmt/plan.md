# Implementation Plan: Tests in the language and one style for every file

**Branch**: `feat/014-tests-and-fmt` | **Date**: 2026-12-15 | **Spec**: `specs/014-tests-and-fmt/spec.md`

## Summary

FEAT-018 and FEAT-019 close stage 3. The language gains attributes, of which this stage accepts `@test` and `@trap(kind)`, and the `assert` builtin. `grizzly test` builds one test program from a file or folder, whose entry point runs one test chosen by an argument, and the driver runs each selected test in its own process, in parallel threads, with the sanitizers on Linux and macOS. `grizzly build` leaves the tests out. `grizzly fmt` formats from the token stream, with the comments the lexer now keeps on request, under rules taken from the code of the book, and the corpus of the book and of `tests/` is the test that the rules are right. The book changes first: E0217 in Appendix C and Chapter 20.

## Technical Context

**Language/Version**: Rust stable (the compiler), Grizzly, C11 for the generated test entry point
**Primary Dependencies**: none (ADR-0002); `std::thread` and `std::process` for the runner
**Storage**: none; `fmt` rewrites files in place
**Testing**: unit tests in the crate (lexer, parser, checker, formatter), a new `test/` folder kind in the acceptance suite, the formatter run over the whole corpus in `cargo test`, manual tests on three systems
**Target Platform**: Linux, macOS, Windows (ADR-0005)
**Project Type**: compiler and its command line
**Performance Goals**: 50 tests in under 5 seconds with the build (SC-001); `fmt` of the whole corpus in under a second
**Constraints**: no `unsafe`, no dependencies; tests never in the built program; fmt idempotent and comment-preserving
**Scale/Scope**: two attributes, one builtin, two commands, one error code

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | Test discovery is a checker fact (the `@test` functions), emission adds one entry point, the runner lives in the driver; `fmt` is a phase of its own over tokens, separate from the pipeline |
| II. Simplicity First | One process per test instead of an in-process harness that would have to survive traps; a token-level formatter instead of a full pretty printer, because the author's line breaks are kept |
| III. Architecture Style: pipeline | `test` reuses every phase and changes only the entry point; `fmt` runs lexer and parser to refuse broken files, then formats tokens |
| IV. Development Cycle | The book first (ADR-0004), a pass and a fail case per rule, manual tests on three systems |
| Architecture decisions | ADR-0002 (no dependency), ADR-0003 (C and `#line`), ADR-0004 (the book defines the language), ADR-0005 (three systems); a new ADR-0023 records how tests run and how fmt decides its style |

Re-checked after the design: no violation.

## Project Structure

### Documentation (this feature)

```text
specs/014-tests-and-fmt/
├── spec.md
├── plan.md
├── tasks.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
docs/src/ch20-testes.md, ap-c-erros.md      # E0217 and the rules of the attributes
src/lexer.rs        # `@`, `assert` stays a name; a mode that keeps comments
src/ast.rs, parser.rs  # attributes on functions
src/check.rs        # E0217, `assert`, test discovery, no `main` needed for tests
src/emit.rs, rt/grz_rt.h  # `assert` and the test entry point; `grz_assert_begin`, `grz_assert_end`
src/driver.rs       # `test` and `fmt` commands, the runner
src/fmt.rs          # the formatter (new)
tests/suite.rs      # the `test/` folder kind; fmt over the corpus
tests/etapa-3/{pass,fail,test}/
editors/            # `@test`, `@trap` and `assert` in the grammar
```

## Design decisions (research)

**R1. One process per test.** The test program's entry point reads `--grz-list` (print the full names, one per line) or a test's full name (run that test). The driver lists, filters, and runs each test as `exe <name>` in a pool of threads sized by `std::thread::available_parallelism`, capturing both outputs. A trap, a sanitizer report or a crash in one test cannot touch another, on every system, with no signal handling in the runtime. *Alternatives*: `fork` per test (not on Windows); all tests in one process with `setjmp` around each (a trap leaves state behind, and sanitizer reports end the process).

**R2. Outcome of a run.** Exit 0: passed. Exit 101 with `trap: <kind> at` on standard error: a trap, which passes only when `@trap(<kind>)` names it. Exit 101 with `assert failed at`: a failed assert. Exit 1 with `returned <Error>` from the entry point: a `void!E` test that returned an error. Anything else (a sanitizer's exit, a signal): failed, with its standard error shown. A test with `@trap` that ends normally fails with "expected a `<kind>` trap".

**R3. Output.** As the book shows it in Chapter 19: `running <n> tests`; then one line per test, in the order the tests are written (modules in the order they are loaded), `  <module>.<name> ... ok` or `FAILED`, with a failed test's standard error under it, indented; then `<n> passed, <m> failed`. The lines are written when every test has ended, so the order does not depend on which ended first. `--list` prints the full names and runs nothing. Exit 0 or 1.

**R4. Leaving tests out.** The checker marks `@test` functions; emission skips them for `build`, `run` and `emit-c`, and functions reachable only from tests stay `static` and unused, which the C compiler drops (`GRZ_FN` is `static`). SC-003 compares the `--release` executables.

**R5. `assert`.** A builtin, like `panic`: `assert(cond)` or `assert(cond, format, args...)` with the format of `io.println`. It emits `if (!cond) { grz_assert_begin("<cond as written>", file, line); <the message on standard error, indented>; grz_assert_end(); }`, in `grz_rt.h`, so the message's values are computed only when the condition is false; names that the condition's patterns declare are seen only inside the condition; exit 101 like every trap, with `assert failed at` so the runner and a reader tell it from `panic`. The condition text is taken from the source between the parentheses.

**R6. Attributes.** `@` becomes a token; an attribute is `@name` or `@name(args)` on the lines before a function. Accepted: `@test` (no parameters, returns `void` or `void!E`) and `@trap(kind)` (with `@test`, kind among those of FR-005). Everything else, and every misuse, is E0217 at the attribute, whose message names the rule. Attributes on structs and fields wait for their chapters.

**R7. `fmt` from tokens.** The lexer gets a mode that returns comments as tokens with their line. The formatter walks the tokens with a nesting stack: braces that open a block indent by four spaces and put their contents on new lines; braces of an initializer stay inline unless the author broke the line; spaces follow fixed rules per pair of tokens (binary operators, commas, keywords before parentheses, none inside parentheses and brackets); a newline in the source between two tokens is kept, two or more become one blank line; trailing spaces go. A file that does not lex and parse is refused. *Alternatives*: printing the syntax tree (loses comments and the author's breaks, and needs every construct printable); a width-based printer (the owner chose to keep line breaks in this stage).

**R8. The style is the book's.** The rules are tuned until `fmt` changes nothing in any `.grz` of `tests/` (the `fail/` cases that parse included) and any program extracted from the book; `cargo test` runs it over the corpus (`tests/fmt_corpus.rs`), in CI too, so a later case out of style fails at once; the corpus test skips the `fail/` cases that do not parse, which `grizzly fmt --check` would report as errors.

**R9. The suite's `test/` folder.** A case in `tests/etapa-3/test/` is run with `grizzly test`, with the same directives (`expect-exit`, `expect-stdout`), so the runner's output is held to its form.

## Contracts

- **Command**: `grizzly test <file | folder> [filter] [--list] [--release]`; exit 0 all passed or none, 1 a failure or a compile error, 2 bad arguments.
- **Command**: `grizzly fmt <file | folder> [--check]`; exit 0 done or all in style, 1 a file out of style (with `--check`) or refused, 2 bad arguments.
- **Runtime**: `grz_assert_begin(cond, file, line)` and `grz_assert_end()`, exit 101.
- **Diagnostic**: `E0217` "an attribute where it does not apply", with a message per case.

## Validation (quickstart)

1. `grizzly test tests/etapa-3/test/t01_*.grz` prints its result lines and the summary, exit as expected.
2. The corpus test passes: every `.grz` of `tests/` that parses is in style; the Chapter 2 example is formatted as the book shows.
3. `cargo test` passes, with the formatter over the corpus and the new suite folder.

## Complexity Tracking

None: no constitution violation.

## Dev Cycle Protocol

### Backlog items and release

FEAT-018 and FEAT-019, release `v0.3.0`, the last features of stage 3, after the stage evaluation. After this plan come the removal of `prototype/risk/`, the evaluation of the stage again and the release candidate.

### Tests (quality-assurance)

- Lexer: `@`, comments kept in the formatting mode. Parser: attributes. Checker: each E0217 case, `assert` types. Formatter: unit cases per rule, idempotence, the corpus.
- Suite: `pass/` for `assert` true in a program; `trap/` for a false `assert`; `fail/` per E0217 case; `test/` for passing tests, a failing assert with a message, a `void!E` test, `@trap` matched and not matched, a filter, `--list`.
- Driver: tests left out of `build` (SC-003).
- Manual tests: MT-RUN for `grizzly test` and `grizzly fmt` on three systems.

### Documentation (architecture-docs, user-docs)

- Book: Appendix C (E0217), Chapter 20 (the rules of the attributes), Chapter 2 and 34 checked against the built `fmt`.
- ADR-0023 "Tests run one per process, and fmt keeps the author's lines"; `docs/architecture/compiler.md` and `runtime.md`; README (features up to Chapter 20's first part, the two commands); `--help` text.

### CI, release and observability (devops-release)

CI runs the corpus test with the rest of `cargo test`. No new workflow. Part of `0.3.0`.

### Security, migration and rollback

`fmt` writes a file only after it parsed and the new text is complete, through a temporary file renamed over the original. Rollback is reverting the merge.

## Execution steps and milestones

1. **M1 The book with attributes and `assert`**: Appendix C and Chapter 20; `@`, attributes, E0217, `assert` in every function, tests left out of `build`.
2. **M2 `grizzly test`**: the test entry point, the runner, `@trap`, `void!E`, the sanitizers, the `test/` suite folder.
3. **M3 `grizzly fmt`**: comments kept by the lexer, the formatter, the corpus test, `--check` in CI.
4. **M4 Docs and editors and manual tests**: ADR-0023, architecture pages, README, the editor grammar, MT-RUN cases.
