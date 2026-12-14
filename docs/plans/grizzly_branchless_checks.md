---
plan_id: grizzly_branchless_checks
project: grizzly
title: Checked branches without a jump
kind: feature
version: v0.3.0
status: completed
author: LeviGuilherme
created_at: '2026-12-14T05:31:50'
updated_at: '2026-12-14T05:48:08'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-012
spec_dir: specs/011-branchless-checks
milestones:
- name: Choice without a jump
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
status_log:
- at: '2026-12-14T05:31:50'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-14T05:33:19'
  by: LeviGuilherme
  status: in_progress
  note: Plan updated
- at: '2026-12-14T05:48:08'
  by: LeviGuilherme
  note: 'Milestone ''Choice without a jump'' completed: hailstone 1.53 to 1.04 times C with Clang; no row slower'
- at: '2026-12-14T05:48:08'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Implementation Plan: Checked branches without a jump

**Branch**: `feat/011-branchless-checks` | **Date**: 2026-12-14 | **Spec**: `specs/011-branchless-checks/spec.md`

## Summary

IMP-012, redirected: in the release build with Clang, a short `if`/`else` whose sides only compute a value becomes a choice without a jump. Both sides are computed with wrapping arithmetic and an overflow flag per operation; the flags of the side taken are tested once where the sides meet, and the trap names the first operation of that side that failed. Checked `+` and `*` with a constant operand become a comparison with the limit. Measured by hand on hailstone: 1.53 to 1.05 times the time of C. Nothing changes in the language, the book, the development build or GCC's output.

## Technical Context

**Language/Version**: Rust (stable, edition of the crate), C11 for the generated code and the runtime
**Primary Dependencies**: none (ADR-0002)
**Storage**: none
**Testing**: the acceptance suite (`cargo test`), new cases in `tests/etapa-3/`, unit tests in `src/emit.rs` for the recognition of a pure choice, and the performance suite
**Target Platform**: Linux, macOS and Windows (ADR-0005); the choice is emitted under `#if defined(__clang__) && defined(__OPTIMIZE__)`, so every C compiler still builds the program
**Project Type**: the compiler crate
**Performance Goals**: hailstone at most 1.15 times C with Clang; no row slower with Clang or GCC
**Constraints**: same traps at the same lines; the development build unchanged; no `unsafe`, no dependency
**Scale/Scope**: one recognizer and one emission path in `src/emit.rs`, a few functions in `src/rt/grz_rt.h`

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | The recognizer of a pure choice is a separate function over the typed tree; the emission reuses the existing temporaries |
| II. Simplicity First | Only the innermost choice with one assignment or one `return` per side; nested choices and longer sides are left for later |
| III. Architecture Style: pipeline | Only `emit` and the runtime change; no type decision moves into `emit` (it reads the types the checker gave) |
| IV. Development Cycle | Tests first: the trap and no-trap cases of the spec are written before the emission |
| Architecture decisions | ADR-0002 and ADR-0003 hold; a new ADR-0020 records the choice without a jump, why the deferred flag was dropped, and why it is Clang only |

Re-checked after the design: no violation.

## Project Structure

### Documentation (this feature)

```text
specs/011-branchless-checks/
├── spec.md
├── plan.md              # this file, with the research decisions
├── tasks.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
src/emit.rs              # pure-choice recognizer and the choice emission
src/rt/grz_rt.h          # flag-setting checked operations with the constant-limit form
tests/etapa-3/           # trap and no-trap cases of the choice
docs/adr/0020-...md      # the decision
docs/architecture/compiler.md, runtime.md
```

**Structure Decision**: everything lives in the emitter and the runtime, as ADR-0016 did for `try`: no new phase.

## Design decisions (research)

**R1. What qualifies.** A statement `if (c) { x = a; } else { x = b; }`, or `if (c) { return a; } return b;` at the end of a function (also with `else`), where `x` is a local of integer or `bool` type, and `c`, `a` and `b` are pure (spec FR-002). Recognized on the typed tree in `emit`, only for `--release`. *Alternatives*: a general if-conversion pass (much larger, and the C compiler already does it when there is no check in the way); deferring the flag past visible effects, the original IMP-012 (measured slower: the C compiler turns the flag back into a jump).

**R2. The emitted C.** Under `#if defined(__clang__) && defined(__OPTIMIZE__)` (the release build; the development build compiles at `-O0`, so it keeps today's form): each operation of each side is written with `grz_f<op>_<T>(a, b, &flag_k)`, which returns the wrapped result and sets its own flag; then `if (__builtin_expect(c ? (f1 | f2) : f3, 0))` around one `if (f) grz_trap("overflow", <file>, <line>);` per flag of the side taken, in order; then `x = c ? va : vb;` or `return c ? va : vb;`. Under `#else`, today's code. The `#line` before the choice is the `if`'s line; the trap gets its line from the flag, so the message is the same as today. *Alternatives*: one flag for the whole side (cannot name the line).

**R3. Constant limits.** `grz_f<op>_<T>` uses `__builtin_constant_p` on each operand: `x * c` overflows when `x` is outside `[MIN / c, MAX / c]` (with the sign rules for negative `c`), `x + c` when `x > MAX - c` (or `x < MIN - c`), so Clang emits `lea` or `add` and a compare, as in C. Without a constant it uses `__builtin_*_overflow`. Measured: the builtin form on both sides keeps a `mul` with the overflow flag and was slower (2.0 times C); the comparison form is what reaches 1.05.

**R4. Why Clang only.** With GCC 13 the same C took hailstone from 1.22 to 1.32 times C, because GCC already lays out the current form well and does not gain from the speculative side. The generated file keeps both forms; the C compiler picks one. *Alternatives*: deciding in the driver from the compiler's name (the generated C would then depend on the machine that emitted it).

**R5. Lines and the debugger.** The development build is unchanged, so stepping is unchanged. In the release build the choice is one line of C under the `if`'s `#line`; the trap names the operation's own line through the flag.

## Contracts

No interface changes: same commands, same messages, same exit codes. The generated C of a release build changes for qualifying choices only.

## Validation (quickstart)

1. `python3 bench/run.py --only hailstone` with Clang: Grizzly at most 1.15 times C (SC-001).
2. `grizzly emit-c bench/programs/hailstone/hailstone.grz` shows the choice under `#if defined(__clang__) && defined(__OPTIMIZE__)`.
3. `cargo test` and `CC=gcc cargo test --test suite` pass unchanged (SC-003).
4. The full suite compared with `dev`: no slower row (SC-002).

## Complexity Tracking

None: no constitution violation.

## Dev Cycle Protocol

### Backlog items and release

IMP-012, in release `v0.3.0`, redirected as the spec says (its backlog entry is rewritten in the same pull request). It comes after milestone 4 of `grizzly_cases_and_errors` and before milestone 5. FEAT-069 and `specs/performance-path.md` drop their mention of a book rule from IMP-012.

### Tests (quality-assurance)

- `tests/etapa-3/trap/`: an odd `n` whose `3 * n + 1` overflows traps at that line in the release build too; a choice whose two sides overflow names the first operation of the side taken; signed sides with a negative constant.
- `tests/etapa-3/pass/`: an even `n` whose other side would overflow does not trap; the assignment form; a side that is a plain variable.
- Unit tests in `src/driver.rs` that compile small programs and check which ones get the choice.
- No manual test: nothing a person sees changes.
- Acceptance criteria: SC-001 to SC-003.

### Documentation (architecture-docs, user-docs)

- ADR-0020 "A pure checked choice is emitted without a jump for Clang", with the measurements and the dropped alternative; constitution regenerated.
- `docs/architecture/compiler.md` (the release build's choice) and `runtime.md` (the flag-setting operations and the cold trap).
- The book and the README do not change.

### CI, release and observability (devops-release)

No workflow change: CI already runs the suite with Clang and GCC on the three systems. No version bump by itself (part of `0.3.0`). The pull request carries the performance table compared with `dev`.

### Security, migration and rollback

Nothing to migrate. Rollback is reverting the merge on `dev`; programs keep working, only slower.

## Execution steps and milestones

1. **M1 Choice without a jump**: the runtime functions, the recognizer, the emission, the tests, the ADR and the docs, measured against `dev`. One pull request.
