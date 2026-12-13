# Implementation Plan: Cases and errors

**Branch**: `feat/009-cases-and-errors` | **Date**: 2026-12-13 | **Spec**: `specs/009-cases-and-errors/spec.md`

## Summary

The language part of stage 3 (release v0.3.0), Chapters 9 to 12 of the book. The compiler learns enums with data and the exhaustive `switch`, patterns and `is`, optionals `T?` with `else`, error unions `T!E` with `try`, `try ... else`, the automatic wrap into a carrying variant and a `main` that returns an error, `defer`, `checked`, `panic`, contracts with `where` and ranged types. `std.fs` follows Chapter 12: opening and reading a file return `T!fs.Error`. The checks keep their homes: `check` decides names, types and patterns, a new pure module decides exhaustiveness and reachability, `bounds` grows into a range analysis that uses contracts and ranged types, and a new `lower` phase turns `try`, `else`, `checked` and `defer` into plain statements so `emit` keeps only translating. `command-parser` (Chapter 9) and `config-reader` (Chapter 11) run as the book shows.

## Technical Context

**Language/Version**: stable Rust (2021 edition), no `unsafe`
**Primary Dependencies**: none (ADR-0002)
**Storage**: N/A
**Testing**: `cargo test`: unit tests per module, `tests/etapa-1/`, `tests/etapa-2/`, the new `tests/etapa-3/` and the cases extracted from Chapters 1 to 12 into `tests/book*/`
**Target Platform**: Linux, macOS and Windows, Clang as the reference C compiler, GCC supported (ADR-0007)
**Project Type**: compiler, a single crate
**Performance Goals**: enums, optionals and error unions cost what the book's "No C gerado" sections say (a tag and a union, an `if` and a `return`); the error path costs nothing on the success path; contracts and ranges remove the checks of SC-005
**Constraints**: generated C with no warnings under `-Wall -Wextra -Werror`; no report under the address and undefined-behaviour sanitizers; C11 only (no statement expressions), so every `try` ends up at statement level
**Scale/Scope**: test programs of up to a few hundred lines; exhaustiveness is linear in the number of cases times the depth of the patterns for the book's types

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | One module per concern: `patterns` (exhaustiveness and reachability, pure, unit-tested on small pattern lists), `lower` (statement form of `try`, `else`, `checked`, `defer`), `bounds` (ranges); no I/O in any of them |
| II. Simplicity First | Patterns over the shapes the book uses; no generic sum types, no exceptions, no unwinding. Optionals of optionals are refused. The trap handler stays in stage 8. Ranges come only from contracts of the form `p <op> constant` and from ranged types |
| III. Architecture Style: pipeline | One phase added (`lower`, typed tree in, typed tree out) between `bounds` and `emit`; the driver runs it in order |
| IV. Development Cycle | `tests/etapa-3/` and the book cases come before each piece; gaps in the book are recorded in `research.md` and confirmed at plan approval |
| Product requirements (TECH_SPEC) | Located traps (new kinds `panic` and `contract`), diagnostics in the book's format, generated C with no hidden fields beyond the tag, CI on the three platforms |
| Architecture decisions | Follows ADR-0001 to ADR-0013; adds ADR-0014 and ADR-0015 (below) |

Re-checked after the design: no violation.

## Project Structure

### Documentation (this feature)

```text
specs/009-cases-and-errors/
├── spec.md
├── plan.md              # this file
├── research.md          # decisions R1 to R16
├── data-model.md        # types, patterns, the typed tree and the error path
├── contracts/
│   ├── diagnostics.md   # codes, notes and traps the user sees
│   └── c-and-runtime.md # C layout, runtime functions, std.fs
├── quickstart.md        # how to check the feature end to end
├── tasks.md             # from /speckit-tasks
└── checklists/requirements.md
```

### Source Code (repository root)

```text
src/
├── lexer.rs        # enum, switch, case, default, is, some, none, ok, err, try, defer, checked, panic, where, type; `?` and `!` in types
├── ast.rs          # EnumDecl, TypeAlias (ranged), T? and T!E type forms, Switch, Pattern, Is, Else, Try, Defer, Checked, Panic, where clauses
├── parser.rs       # the forms above, with the precedence of Appendix B
├── types.rs        # Ty::Enum, Ty::Opt, Ty::Res, Ty::Ranged; copy/move/resource rules extended
├── sigs.rs         # EnumInfo, RangedInfo, contracts on FnInfo, enum methods, std.fs.Error and the new std.fs signatures
├── check.rs        # names and types of the new forms; E0602, E0604, E0605, E0210 for error unions, E0214
├── patterns.rs     # NEW: exhaustiveness (E0601) and reachability (E0603)
├── tast.rs         # Switch with decision data, Is, OrElse, Try, Checked, Defer, Panic, ContractCheck, RangedConvert
├── borrow.rs       # moves through enum payloads, patterns that bind resources, drop of enums that hold resources
├── bounds.rs       # interval facts from contracts and ranged types; overflow and bounds checks removed
├── lower.rs        # NEW: statement form of try, else, checked, defer (with drops), contract checks at the call
├── emit.rs         # enums, optionals, error unions, switch, main returning an error, the error path calls
├── driver.rs       # runs `lower`; nothing else changes
└── rt/grz_rt.h     # grz_panic, trap kinds panic and contract, checked arithmetic without trap, the error path, fs errors
tests/
├── etapa-2/        # the cases that open files change to handle the error (ADR-0014)
├── etapa-3/{pass,trap,fail}/
└── book*/          # regenerated with Chapters 9 to 12
docs/tools/extract_cases.py   # CHAPTERS gains ch09 to ch12
docs/grammar/                 # Appendix E grammar gains the new forms
editors/                      # the new keywords in the TextMate grammar
```

**Structure Decision**: the single crate of stages 1 and 2, with two new modules (`patterns`, `lower`).

## Compiler phases

```text
AST ─ sigs ─▶ signatures ─ check (+ patterns) ─▶ typed tree ─ borrow ─▶ drop points
                                                             └ bounds ─▶ proven indexes and operations
                                                               └ lower ─▶ statement-form typed tree ─ emit ─▶ C
```

`patterns` is called by `check` for every `switch` and gives back, per case, whether it is reachable and, per `switch`, the first missing value. `lower` runs after `borrow` and `bounds`, so both still see `try` and `defer` as written and report errors at the user's lines.

## Design decisions

The decisions and their alternatives are in `research.md` (R1 to R16). In short:

- **Types** (R1, R2): `Ty::Enum`, `Ty::Opt(T)`, `Ty::Res(T, E)` with `E` an enum, `Ty::Ranged`. An enum is a resource when any payload is.
- **Patterns** (R3, R4): one pattern tree for `switch`, `is` and nested `some`, `ok`, `err`; exhaustiveness by the usefulness algorithm over the finite types; bindings of `is` live in the rest of the `&&` chain and in the guarded block.
- **Optionals and errors** (R5 to R9): `else` and `try ... else` blocks must diverge, with `panic` counted as divergence; `try` unwraps every error union in its operand and returns the first failure; the wrap uses the only variant that carries the received error type.
- **Error path** (R10): each `try` that passes an error on records its place in a fixed ring in the runtime; `main` writes it; the optimized build, if IMP-009 arrives in this release, compiles the calls away.
- **`defer`, `checked`, `panic`** (R11 to R13).
- **Contracts and ranges** (R14, R15): contracts checked at compile time when the arguments are known, otherwise at the call site (so the trap names the line of the call); intervals feed `bounds`.
- **`std.fs`** (R16, ADR-0014): `fs.open`, `fs.create` and `fs.read_line` return errors; `fs.write` keeps trap `io` because Chapter 6 calls it without handling a result.

## Contracts

`contracts/diagnostics.md` (codes `E0601` to `E0605`, `E0214`, `E0210` for error unions, traps `panic` and `contract`, the output of an error that reaches `main`) and `contracts/c-and-runtime.md` (C layout of each new type, runtime functions, `std.fs` signatures and `fs.Error`).

## Validation

`quickstart.md`.

## Complexity Tracking

None: no constitution violation.

## Dev Cycle Protocol

### Backlog items and release

FEAT-014, FEAT-015, FEAT-016 and FEAT-017, in release `v0.3.0` (Cases and errors). FEAT-018 and FEAT-019 (`@test`, `grizzly test`, `grizzly fmt`) are the third plan of the stage; IMP-004 and ADJ-001 are delivered on their own. A new backlog item records the trap handler (`on_trap`, `std.trap`) for `v0.8.0`, as the owner decided (FR-023). If the performance items registered for `v0.3.0` (IMP-009 and the ones after it) land before this plan ends, the optimized build drops the error path as R10 says; nothing else here depends on them.

### Tests (quality-assurance)

- `tests/etapa-3/`: a `pass/` and a `fail/` (or `trap/`) case for each rule of FR-001 to FR-028, including the edge cases of the spec (nested patterns, `try` over a chain, enums that hold an `fs.File`, `defer` in a loop, `return` value computed before the `defer` runs, `checked` without arithmetic, a ranged type without zero).
- `tests/etapa-2/`: `p03_files_close_once` and `t03_open_missing_file` change to handle the error of `fs.open` and `fs.create`, under ADR-0014; `t03` becomes a case that checks `fs.Error.NotFound` and exit code 1 from a `main` that returns it. No other stage 2 case changes.
- `tests/book*/`: Chapters 9 to 12 extracted, in the four languages; `command-parser` and `config-reader` with `// stdin:` input. The Chapter 12 examples of `on_trap` and `grizzly check --traps` are marked as not extracted until stage 8.
- Unit tests in `patterns.rs` (missing variant, nested `ok`/`err`, integers and text needing `default`, unreachable case), `lower.rs` (order of `defer` and drops at each exit, `try` in the middle of an expression keeps left-to-right evaluation) and `bounds.rs` (intervals from contracts and ranges, near misses).
- Manual suite: no new test; MT-EDIT-001 and the debugger test still apply, and the debugger test keeps passing with the new C.
- Acceptance criteria: SC-001 to SC-005.

### Documentation (architecture-docs, user-docs)

- Edit in place `docs/architecture/compiler.md` (the `patterns` and `lower` modules, the new types, ranges in `bounds`), `runtime.md` (traps `panic` and `contract`, checked arithmetic without trap, the error path, `fs.Error`) and `acceptance.md` (stage 3 and the extracted chapters).
- ADR-0014: "`std.fs` reports failures as `fs.Error` values, as the book shows", which changes the rule stage 2 shipped (trap `io` on open), with the alternative of keeping the trap until a later stage.
- ADR-0015: "Error unions are a tag and a union, `try` is lowered to statements, and the error path is a fixed ring in the runtime", with the alternatives of R7 and R10.
- Appendix C and Appendix E of the book list what the stage adds only if the book is missing something; any difference with the book goes to the author first.
- README: the features list says what stage 3 adds.

### CI, release and observability (devops-release)

No workflow change: the suite already runs on the three platforms with the sanitizers, and the extractor check picks up the new chapters. Version `0.3.0` (minor, a roadmap stage, ADR-0006), bumped on `dev` when the whole stage is complete. The only new runtime output is the error that reaches `main`, tested by the suite; no telemetry.

### Security, migration and rollback

No secrets, no stored data, no network. Migration: a stage 2 program that calls `fs.open`, `fs.create` or `fs.read_line` must now handle the error (`try` in a function that returns one, `is err`, or `try ... else`); ADR-0014 and the release notes say so. Every other stage 1 and 2 program keeps compiling. Rollback is reverting the merge on `dev`.

## Execution steps and milestones

1. **M1 Enums and `switch`** (FEAT-014): enum declarations, representations and `from`, payloads, methods, `switch` on enums, integers and text, patterns, `is`, `patterns.rs` with `E0601` and `E0603`; `command-parser` of Chapter 9.
2. **M2 Optionals** (FEAT-015): `T?`, `none`, `is some`, `else`, `switch` on `some`/`none`, `E0602`, `str?` as a null pointer; Chapter 10 complete.
3. **M3 Error unions** (FEAT-015): `T!E`, `try`, `try ... else`, wrap, `is err`, `switch` on `ok`/`err`, `E0604`, `E0605`, `main` returning an error with the error path, `lower.rs`; `std.fs` errors with ADR-0014 and the stage 2 cases; `config-reader` of Chapter 11.
4. **M4 `defer`, `checked` and `panic`** (FEAT-016): Chapter 12 up to "Erros que chegam à `main`".
5. **M5 Contracts and ranged types** (FEAT-017): `where`, `E0214`, trap `contract`, `type X = T in a..b`, `X(x)`, `X.sat(x)`, intervals in `bounds`; Chapter 12 complete.
6. **M6 Book, editors and docs**: extractor for Chapters 9 to 12 in four languages, grammar and highlighting checks, architecture pages, ADR-0014, ADR-0015, README, the backlog item for the trap handler.
