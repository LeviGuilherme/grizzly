---
plan_id: grizzly_the_lock_covers_every_file
project: grizzly
title: The lock covers every file the compiler reads from a dependency
kind: bug
version: v0.8.0
status: completed
author: LeviGuilherme
created_at: '2027-01-02T01:03:34'
updated_at: '2027-01-02T01:16:37'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- BUG-098
- BUG-099
- BUG-101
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
- at: '2027-01-02T01:03:34'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2027-01-02T01:16:37'
  by: LeviGuilherme
  note: Milestone 'A' completed
- at: '2027-01-02T01:16:37'
  by: LeviGuilherme
  note: Milestone 'B' completed
- at: '2027-01-02T01:16:37'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# The lock covers every file the compiler reads from a dependency

Stage 8 (v0.8.0). Backlog: BUG-098 (high), BUG-099 (medium), BUG-101 (low). Kind: bug. Branch: `fix/lock-covers-every-file`.

## Reproduction

On `dev` at 82c91e49, on Linux:

| Case | Today | Expected |
| --- | --- | --- |
| A link in `vendor/dep/src/` to a file in `vendor/dep/build/` | compiles, prints 666 | E0309 |
| The same link to a file outside the package | compiles, prints 667 | E0309 |
| The C of a dependency, in its own `vendor/one.c`, changed in `vendor/dep/vendor/` | compiles, prints 666 | E0309 |
| The same file changed in the cache of the user | compiles, prints 777 | E0309 |
| `grizzly vendor` with that dependency, then a build | E0306, no file `vendor/one.c` | compiles |
| `commit = "master"` in the lock | compiles | E0306 |

## Root cause

`git::files` lists what `hash_tree` reads and `copy_tree` copies. It leaves out `build/`, `vendor/` and `.git/` at the root of the package, and everything that is not a plain file, so links disappear from both. The compiler reads all of them: modules by their path, C through `c_sources` and `c_include`. `read_lock` takes any text as `commit`.

## Decisions

1. **The hash covers every file of the package, with no folder left out.** The folders hashed are only the ones the compiler extracts from Git or copies to `vendor/`; no build writes there. Refusing `build/` and `vendor/` instead would break the packages that keep C in `vendor/`, the layout of Chapter 30.
2. **A link enters the hash as a file whose content is its target**, written with `/`. It is what Git writes on a Windows without links, so the hash is the same on the three systems.
3. **A link that leaves the package is refused** (E0309 from `vendor/` or the cache, with the path of the link). One that stays inside is accepted, because its target is in the hash. Refusing every link would refuse repositories that only use them in their documentation or settings.
4. **`grizzly vendor` copies the same list**: links are made again as links, and as the plain file Git would write where the system refuses them.
5. **`commit` is 40 or 64 lower-case hexadecimal digits**; anything else is E0306 at its line.
6. **Locks already written**: the hash does not change for a package with no link and no `build/` or `vendor/` at its root. For the others the build stops with E0309, and its help says to run `grizzly update <name>`. The old hash is not accepted as an alternative, because it is the defect. ADR-0031 gets an amendment with decisions 1 to 3.

## Files

`src/git.rs` (`files`, `hash_tree`, `copy_tree`), `src/deps.rs` (`read_lock`, `hash_error`), `tests/packages.rs`, Chapter 14 and its translations (one sentence: what the hash covers), `docs/spec/`, ADR-0031, `docs/architecture/compiler.md`.

## Tests

In `tests/packages.rs`, one test for each line of the table, plus: a link inside the package compiles from the cache and from `vendor/`; the hash of a package with no link and none of the three folders is the one of v0.7.0 (fixed value); the hash of a link equals the one of the plain file Git writes. The tests that make links run on Linux and macOS; the last one runs on the three systems.

## Security, release, rollback

The description of the defect becomes public with the pull request of the fix, not before. The notes of v0.8.0 name it and the locks that need `grizzly update`. Rollback is reverting the pull request; locks written by it for the affected packages would then need `update` again.

## Milestones

- A: the hash, the links and the copy, with their tests.
- B: the `commit` field, the book, the specification and the ADR.
