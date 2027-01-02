---
plan_id: grizzly_nesting_limit
project: grizzly
title: Long or deeply nested code never ends the compiler with a stack overflow
kind: bug
version: v0.8.0
status: completed
author: LeviGuilherme
created_at: '2027-01-02T01:39:47'
updated_at: '2027-01-02T01:43:27'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- BUG-100
milestones:
- name: A
  done: true
  done_at: '2027-01-02'
  by: LeviGuilherme
- name: B
  done: true
  done_at: '2027-01-02'
  by: LeviGuilherme
status_log:
- at: '2027-01-02T01:39:47'
  by: LeviGuilherme
  status: in_progress
  note: Plan created
- at: '2027-01-02T01:43:26'
  by: LeviGuilherme
  note: Milestone 'A' completed
- at: '2027-01-02T01:43:27'
  by: LeviGuilherme
  note: Milestone 'B' completed
- at: '2027-01-02T01:43:27'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Long or deeply nested code never ends the compiler with a stack overflow

Stage 8 (v0.8.0). Backlog: BUG-100 (medium). Kind: bug. Branch: `fix/nesting-limit`.

## Reproduction

On `dev` at 82c91e49, `grizzly check`, exit 134:

| Code | Stack of 8 MB, the usual one of Linux and macOS |
| --- | --- |
| `1 + 1 + ...` | about 2,200 terms |
| `((...1...))` | about 6,900 |
| nested blocks, `else if`, `!`, calls | fail at 12,000 |

Windows holds more: the command already runs there in the thread with room. The first version of this plan said that about 280 terms were enough on Windows, from a measurement on Linux with a stack of 1 MB, which is wrong.

Separately, `grizzly run` with 300 `else if` or 300 nested blocks passes the checks and fails in Clang, whose limit is 256 nested braces; 200 pass.

## Root cause

The parser and every phase after it walk the tree with one call for each level, in the first thread of the process, whose stack the system chooses. Only the evaluation at compile time has room of its own (`src/evaluate/room.rs`, a thread of 256 MB, ADR-0069), and nothing limits the depth of the tree.

## Decisions

1. **Deep code is compiled in the thread with room**, the one ADR-0069 already has: the parser asks for it as the evaluator does. The language server, `fix`, `--watch` and every command on Windows already run there from the start. Changed during the work: the plan had every command start there, and ADR-0069 had measured that the requests of memory are slower in such a thread, 12 ms in a chapter of the book.
2. **The tree has a limit, with an error of its own, E0005**, reported where the limit is passed: 256 levels of nesting (parentheses, blocks, `else if`, unary operators, calls, types, patterns), and 10,000 operators in one chain such as a sum. The parser counts, so no later phase sees a deeper tree. Changed during the work: the plan had 1,000 levels, and Clang itself ends with a stack overflow between 480 and 900 positions of a list inside one another. At both limits the released compiler passes with room to spare, and the one built without optimization with a stack of 768 MB in the place of 256.
3. **The C follows**: `-fbracket-depth` for Clang, only when the C is that deep, so that what the checks accept compiles.
4. A limit with no thread was refused: with 1 MB it would have to be about 200 terms, below what generated code has. A thread with no limit was refused: it only moves the point where the compiler falls.

## Files

`src/driver.rs`, `src/boards.rs`, `src/emit.rs`, `src/room.rs` (from `src/evaluate/room.rs`), `src/parser.rs`, `src/toml.rs` (a manifest has the same defect: 20 values inside one another, `E0306`), `src/borrow.rs` (the analysis of 980 `if`s inside one another took 28 s, and takes 0.1 s), `src/explain/E0005.txt`; the book first (the limit in the chapter of expressions, E0005 in Appendix C) with its translations; `docs/spec/`; ADR-0069 amended.

## Tests

`pass/`: a program at each limit compiles and runs. `fail/`: one over each limit is E0005 at its line. `tests/nesting.rs` runs each kind of nesting at and past its limit, the check with a stack of 2 MB on Linux and macOS, and in CI on Windows. The server answers E0005 to a file over the limit and keeps working. The fuzzer of the round gets deep nesting as a mutation.

## Release, security, rollback

Code over the limits did not compile before, so nothing that works stops. Rollback is reverting the pull request.

## Milestones

- A: the room and the limits measured, the book and the parser.
- B: the C, the server, the specification and the tests.
