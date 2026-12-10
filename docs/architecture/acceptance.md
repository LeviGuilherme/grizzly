---
title: Acceptance Suite
summary: Cases per stage that the compiler must accept, refuse or stop with a trap, as the book says.
code: [tests]
---

# Acceptance Suite

Cases per stage that the compiler must accept, refuse or stop with a trap, as the book says.

## Responsibilities

The cases each stage of the roadmap must meet: programs that compile and run, programs that stop with a trap and programs the compiler must refuse. It checks error codes and lines, never message text. An existing case is not changed to make the compiler pass.

## Structure

- `tests/etapa-N/pass/`: the program compiles and runs; exit code and standard output are checked.
- `tests/etapa-N/trap/`: the program compiles and ends with the given trap (exit code 101).
- `tests/etapa-N/fail/`: the compiler refuses the program with the given error on the given line, without calling the C compiler.
- A case is a `.grz` file, or a folder with `main.grz` when it uses several modules. The format of the directives is in `tests/README.md`.

## Behavior

Stage 1 has 38 cases. The runner (`tests/suite.rs`, written in stage 1) runs every case with `cargo test`, once with `-Wall -Wextra -Werror` and once with `-fsanitize=address,undefined` on Linux and macOS. Cases extracted from the book join the suite as each stage adds the extractor.

## Interfaces

Runs the [compiler](compiler.md) binary and the executables it produces. Its cases come from the [book](book.md).

## Decisions

- [ADR-0004](../adr/0004-the-book-defines-the-language-and-is-the-acceptance-test.md): the book defines the language and is the acceptance test.
