---
id: 15
title: Opening and reading a file return an fs.Error, writing still traps
status: accepted
date: '2026-12-14'
version: v0.3.0
subsystems: [runtime, compiler]
supersedes: []
superseded_by: []
amends: []
amended_by: [37]
---

# ADR-0015: Opening and reading a file return an fs.Error, writing still traps

## Context

Stage 2 gave `std.fs` its first functions, and every failure of `fs.open`, `fs.create`, `fs.write` and `fs.read_line` was trap `io`. Chapter 12 of the book treats a missing file as an expected failure, not a defect: `fs.open` returns an `fs.File!fs.Error`, `try fs.open(path).read_line(&buffer)` has "two calls that can fail", and a configuration file that is not there reaches `main` as `ConfigError.File(fs.Error.NotFound)`. Chapter 6 calls `fs.write` without handling any result, and that example must keep failing only with `E0503`. The book names `fs.Error.NotFound` and no other variant.

## Decision

- `fs.open` and `fs.create` return `fs.File!fs.Error`, and `fs.read_line` returns `str!fs.Error`. `fs.write` keeps trap `io`.
- `fs.Error` is `enum Error { NotFound, Denied, Other }`. `NotFound` covers a missing file or folder, `Denied` a refused permission or a read-only file system, and `Other` every other failure the C library reports.
- The runtime reports the error as a number (0 for success, then the variants in order) and writes the value through a pointer; the generated C builds the error union, so the runtime does not depend on the generated types.
- An error from `std.fs` starts an error path with no place of its own ([ADR-0016](0016-an-error-union-is-a-c-struct-with-a-flag-and-a-union-and-its.md)): the first place is the `try` that passes it on.
- The stage 2 cases that opened files without handling a result now handle it: `tests/etapa-2/pass/p03_files_close_once.grz` and `fail/f07_move_in_loop.grz` use `try` in a `void!fs.Error main`, `trap/t04_write_fails_at_its_line.grz` handles the error of `fs.create` and still traps on `fs.write`, and `trap/t03_open_missing_file.grz` becomes `pass/p05_open_missing_file.grz`, which checks the error that reaches `main`.

## Alternatives Considered

- **`fs.write` returning `void!fs.Error` too**: Chapter 6 would need a change, and the owner chose to follow the book.
- **Keeping trap `io` everywhere until a later stage**: contradicts Chapter 12, which this stage implements.
- **One variant per `errno` value**: ties the language to one C library and to one system; three variants cover what a program can act on.

## Consequences

A program that opens a file decides what a missing file means, and the book's `config-reader` and the examples of Chapter 12 compile as written. Code written for stage 2 that opens files no longer compiles without `try` or another way of handling the error. A later stage that adds functions to `std.fs` follows the same split: an expected failure is an `fs.Error`, a failure that only a defect explains is a trap.
