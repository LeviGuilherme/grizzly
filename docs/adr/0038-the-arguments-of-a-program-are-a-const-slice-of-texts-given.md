---
id: 38
title: The arguments of a program are a const slice of texts given to main
status: accepted
date: '2026-12-24'
version: v0.6.0
subsystems: [compiler, runtime, tools]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0038: The arguments of a program are a const slice of texts given to main

## Context

`main` took no parameter and `grizzly run` refused anything after the file, while the first program of Chapter 21 receives the name of a file (FEAT-101). In C the list starts with the name of the program, which whoever starts it chooses, and its texts are bytes in any encoding; on Windows they arrive in the code page of the system and lose letters. A path given as an argument must also open the file it names, which Windows did not do for a name with an accent (BUG-041).

## Decision

- **The forms of `main`** (`sigs`): `void` or `void!E`, with no parameter or with one `const str[]` of any name. Anything else is `E0205`.
- **The list**: what was typed after the name of the program, in order, without the name. It is empty when there is nothing, and its texts live until the program ends.
- **The entry point** (`emit`, `grz_args` in the runtime): only a program whose `main` takes the list reads it. Linux and macOS point into `argv`; Windows reads the line in UTF-16 (`GetCommandLineW` and `CommandLineToArgvW`) and turns each argument into UTF-8. An argument that is not valid text, also half of a surrogate pair, stops the program before `main`, with its position on standard error and exit code 1 (ADR-0037).
- **`grizzly run`** (`driver`): plain arguments after the file or folder go to the program, an option before `--` belongs to `grizzly`, and everything after the first `--` goes to the program untouched. An option `grizzly` does not know is a usage error, and the other commands refuse `--`. The command keeps its own arguments as the system gives them (`OsString`), so one that is not UTF-8 is handed over as it is, or is a usage error where `grizzly` must read it (BUG-042).
- **Paths** (`grz_fs_open`): on Windows a path is turned into UTF-16 and opened with `_wfopen`.

## Alternatives Considered

- **The name of the program as the first element**, as in C: every program would skip it. A function that asks the system for the path is a separate item (`process.executable()`).
- **A function, `process.args()`**: the need of the program would not show in its first line. Declined by the owner.
- **A replacement character in an argument that is not text**: a program would open or delete another file.
- **`wmain` on Windows**: the toolchain asks for a flag, and the entry point would be different per system.

## Consequences

A program receives its arguments ready to use, equal on the three systems, and a file whose name is not valid UTF-8 cannot be given to it on Linux. Targets with no operating system have no arguments; the stage that brings them decides the error. Checked by `tests/args.rs`, on the three systems, and by the cases of `main` in `tests/etapa-6/`, with the directive `// args:`.
