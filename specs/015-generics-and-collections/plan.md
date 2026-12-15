# Implementation Plan: Generics and collections

**Branch**: `feat/015-generics-and-collections` | **Date**: 2026-12-15 | **Spec**: `specs/015-generics-and-collections/spec.md`

## Summary

The language part of stage 4 (release v0.4.0), Chapters 15 to 18 of the book. The compiler learns templates with type and value parameters, checked once at their definition and emitted once per use; interfaces declared on the struct or with `extend`, conditional implementations, bounds, the library interfaces behind the operators, `dyn` through a table of functions, and `from` on signatures. The standard library gains `std.list`, `std.text`, `std.map` and `std.mem`, written in Grizzly and embedded in the compiler, with `List`, `Text` and `Map` in their two forms, the arena and `mem.heap`, and `T.parse`. Two rules of Chapter 14 that stage 1 left out (`: Zero` with private fields, `pub ref struct`) arrive with them. The `registry` (Chapter 15) and the `wire` queue (Chapter 17) run as the book shows, and every new feature gets a performance note and programs in the performance suite.

## Technical Context

**Language/Version**: stable Rust (2021 edition), no `unsafe`; the standard library of the stage in Grizzly (`src/std/*.grz`)
**Primary Dependencies**: none (ADR-0002)
**Storage**: N/A
**Testing**: `cargo test`: unit tests per module, `tests/etapa-1/` to `tests/etapa-3/`, the new `tests/etapa-4/` and the cases extracted from Chapters 1 to 18 into `tests/book*/`; `bench/` for the performance notes
**Target Platform**: Linux, macOS and Windows, with the Clang of the installation (ADR-0021)
**Project Type**: compiler, a single crate
**Performance Goals**: a template costs what the same code written by hand for that type costs; a `List<T, N>` push or index and an arena allocation within 5% of hand-written C (SC-004); a `dyn` call costs one table read (SC-005)
**Constraints**: generated C with no warnings under `-Wall -Wextra -Werror`; no report under the address and undefined-behaviour sanitizers; C11 only; no generic pointer in the generated C except the value pointer of a `dyn` reference
**Scale/Scope**: programs of up to a few hundred lines with up to a few dozen instances; instantiation depth limited to 64 (R21)

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | One module per concern: `ifaces` (implementation table and derived interfaces, part of the signature phase), the instances in `sigs` (where the signatures are) and the rounds that find them in the driver, the library in Grizzly; no I/O in any of them, each unit-tested |
| II. Simplicity First | Value parameters are integers and `bool`; `dyn` only behind references; two-form names only in the standard library; no sorting, no iterators, no `Drop` for users (later stages); five attributes of the standard library instead of a general mechanism |
| III. Architecture Style: pipeline | No phase added: the driver runs the signature and body phases in rounds until no new instance appears (R1); `ifaces` is part of the signature phase; `tests/architecture.rs` gets the new module |
| IV. Development Cycle | `tests/etapa-4/` and the book cases come before each piece; gaps in the book are in `research.md` (marked **Book gap**) and go to the author at plan approval |
| Product requirements (TECH_SPEC) | Diagnostics in the book's format at the user's line; no hidden allocation (every allocator is an argument); checks kept in the optimized build; Linux, macOS and Windows in CI |
| Architecture decisions | Follows ADR-0001 to ADR-0024; adds ADR-0025 to ADR-0027 (below) |

Re-checked after the design: no violation.

## Project Structure

### Documentation (this feature)

```text
specs/015-generics-and-collections/
├── spec.md
├── plan.md              # this file
├── research.md          # decisions R1 to R21
├── data-model.md        # types, signatures, instances and the library
├── contracts/
│   ├── diagnostics.md   # codes and notes the user sees
│   └── c-and-runtime.md # C layout of instances, tables, collections and allocators
├── performance.md       # IMP-020: one note per feature, written as each chapter closes
├── quickstart.md        # how to check the feature end to end
├── tasks.md             # from /speckit-tasks
└── checklists/requirements.md
```

### Source Code (repository root)

```text
src/
├── lexer.rs        # interface, extend, dyn, from, take, auto; `<` `>` after a type name
├── ast.rs          # generic params and args, where with bounds, InterfaceDecl, ExtendDecl, `: I if T: I`, dyn types, from clauses, ref struct
├── parser.rs       # the forms above; `<` after a type name or before a call's parentheses opens arguments
├── types.rs        # Ty::Param, Ty::Inst (template and arguments), Ty::Dyn; array lengths as constant expressions in templates
├── modules.rs      # std.list, std.text, std.map and std.mem loaded from the embedded sources; the core interfaces
├── sigs.rs         # templates, interfaces, the implementation table, from on FnInfo, E0304, E0507, E0703 to E0706
├── ifaces.rs       # NEW: derived Eq, Hash, Copy; conditional implementations; lookup of an interface function for a type
├── check.rs        # bodies of templates with abstract parameters, deduction, bounds, operators as calls, take, auto, E0701, E0702, E0211, E0216
├── borrow.rs       # T treated as the most restricted type; from (E0506, E0508); collections as references to their source
├── bounds.rs       # value parameters as constants; indexes of @sequence types against len
├── emit.rs         # one C struct and set of functions per instance, tables for dyn, operator calls, @sequence and @text forms
├── std/            # NEW: list.grz, text.grz, map.grz, mem.grz, embedded with include_str!
└── rt/grz_rt.h     # system allocation, strtod for f64.parse, the io.Writer
tests/
├── etapa-4/{pass,trap,fail}/
├── architecture.rs # the phases of ifaces and inst
└── book*/          # regenerated with Chapters 15 to 18
bench/programs/     # registry, generic_queue, list_ops, text_build, map_lookup in five languages
docs/tools/extract_cases.py   # CHAPTERS gains ch15 to ch18
docs/grammar/                 # Appendix E grammar gains the new forms
editors/                      # the new keywords in the TextMate grammar
```

**Structure Decision**: the single crate of stages 1 to 3, with one new module (`ifaces`) and the first library sources in Grizzly (`src/std/`).

## Compiler phases

```text
AST ─ sigs (+ ifaces) ─▶ signatures, implementations ─ check ─▶ typed tree (templates once, abstract)
                                                        └ borrow ─▶ drop points, from
                                                          └ bounds ─▶ proven indexes and operations
                                                            └ inst ─▶ typed tree of instances only ─ emit ─▶ C
```

`check` and `borrow` see each template once, with its parameters abstract, so their errors are reported in the template's file (R1). Each concrete instance is checked again with its arguments known, without reporting, and that typed tree goes to `bounds` and `emit`; the rounds report nothing but the depth limit.

## Design decisions

The decisions and their alternatives are in `research.md` (R1 to R21). In short:

- **Templates** (R1 to R4): checked once on their own, instantiated in rounds; `T` is the most restricted type; value parameters are constants usable in lengths and proofs; deduction by unification without widening.
- **Interfaces** (R5 to R8): an implementation table keyed by (type, interface), filled from declarations, `extend`, conditional implementations and derivation; operators on non-primitive types are calls to `eq`, `less`, `add`, `sub`, `mul`; `Show` writes through `io.Writer`; `dyn` is a value pointer and a table.
- **Library** (R9 to R12): written in Grizzly in `src/std/`, with five attributes accepted only there; two forms per name; collections with an allocator hold a `const ref dyn mem.Allocator`, so Chapter 6 covers them; `Map` keeps insertion order with a hash table of positions.
- **Smaller rules** (R13 to R18): `auto`, `take`, `: Zero` with `E0304`, `pub ref struct` with `E0507`, `from`, `T.parse`, and `xs.sort()` for `T: Ord`, in place and not stable.
- **Process** (R19, R20): a performance note per feature, and the compiler code kept translatable.

## Contracts

`contracts/diagnostics.md` (codes `E0701` to `E0707`, `E0211`, `E0216`, `E0304`, `E0506`, `E0507`, `E0508`, and the notes of `E0501` and `E0205` the book shows) and `contracts/c-and-runtime.md` (C layout of instances, `dyn` tables, the collections and the allocators, and the runtime functions added).

## Validation

`quickstart.md`.

## Complexity Tracking

None: no constitution violation.

## Dev Cycle Protocol

### Backlog items and release

FEAT-020, FEAT-021, FEAT-022 and FEAT-023, with IMP-020 and IMP-021, in release `v0.4.0` (Generics and collections). IMP-005, IMP-013 and IMP-014 (the proofs on the typed tree) are the stage's second plan. Sorting a list (R18) is in this plan, as the owner decided; it is added to FEAT-021's description.

### Tests (quality-assurance)

- `tests/etapa-4/`: a `pass/` and a `fail/` (or `trap/`) case for each rule of FR-001 to FR-034, including the edge cases of the spec (a template never used still checked, a method with its own `where` absent from an instance, the same instance in two modules, the depth limit, `List<T, 0>`, `take` of a type without zero, a list of `fs.File`, a slice past `len`, `Map.put` of an existing key keeping its place, `f64.parse` of `1e400`, `mem.heap` failing).
- `tests/book*/`: Chapters 15 to 18 extracted, in the four languages; the `registry` with `// stdin:` input in both capacities, the `wire` queue as a folder case. Examples that use what later stages bring (`adc_read`, `fs.File` in a `Pair`) are extracted only where the book gives a complete program.
- Unit tests in `sigs.rs` and `fmt.rs` (instances, keys, angles), `ifaces.rs` (derivation, conditional implementations, duplicates), the library modules through `@test` in Grizzly (`grizzly test src/std`), and `bounds.rs` (value parameters in intervals).
- Manual suite: a new test for `grizzly emit-c` of the `wire` queue showing one function per instance (MT-RUN-008); MT-EDIT-001 and the debugger test still apply, and the debugger test steps into a method of a template.
- Acceptance criteria: SC-001 to SC-006.

### Documentation (architecture-docs, user-docs)

- Edit in place `docs/architecture/compiler.md` (the `ifaces` module, the rounds of instances, templates checked once, the library in Grizzly, IMP-021's rule), `runtime.md` (system allocation, `io.Writer`, `strtod`) and `acceptance.md` (stage 4 and the extracted chapters); `tests/architecture.rs` gets the phases of the new modules.
- ADR-0025: "Templates are checked once at their definition and emitted once per instance", with the alternatives of R1 and R8.
- ADR-0026: "The standard library is written in Grizzly and embedded in the compiler", with the attributes of R9 and the alternative of built-in types.
- ADR-0027: "A collection with an allocator is a reference to it", with R11's alternatives.
- The book: Chapter 18 and Appendix C gain the codes of the **Book gap** items once the author agrees (`E0706`, `E0707`), Chapter 16's `List` table gains `sort` before the code (R18), Appendix E lists the new forms; translations in `docs/po/` follow.
- README: the features list says what stage 4 adds; every example in English.

### CI, release and observability (devops-release)

No workflow change: the suite already runs on the three platforms with the sanitizers, and the extractor check picks up the new chapters. The library sources are part of the crate, so the release archives carry them inside the binary. Version `0.4.0` (minor, a roadmap stage, ADR-0006), bumped on `dev` when the whole stage is complete. At the end of the stage, after its last milestone and before its release candidate, `python3 bench/evaluate.py --save 0.4.0` and the weak points go to the owner (ADR-0022). Every milestone pull request carries the `bench/run.py` table against `dev`. No telemetry.

### Security, migration and rollback

No secrets, no stored data, no network. `mem.heap` is the first code that calls the system allocator; it never traps on failure (`mem.Error`), and the memory detectors run on every case that uses it. Migration: two rules of Chapter 14 start being enforced (`E0304`, `E0507`); a stage 1 to 3 program that creates a struct with private fields from another module with `{}`, or declares a `pub struct` holding a `str` without `ref`, stops compiling, as the book always said. The suite has no such program today; the release notes say so. `interface`, `extend`, `dyn`, `from`, `take` and `auto` become keywords. Rollback is reverting the merge on `dev`.

## Execution steps and milestones

1. **M1 Templates** (FEAT-020): generic structs and functions, value parameters, deduction, `where` on values (`E0703`), `take`, `: Zero` with `E0304`, `pub ref struct` with `E0507`, the rounds of instances; the `wire` queue of Chapter 17 without `contains`.
2. **M2 Interfaces and `dyn`** (FEAT-020): interfaces, declarations on structs, `extend`, conditional implementations, bounds, the library interfaces and operators, `Show` and `io.Writer`, derived `Eq`, `Hash`, `Copy`, `dyn`, `E0701`, `E0702`, `E0704` to `E0706`; Chapter 17 complete and Chapter 18 up to "Um alocador qualquer".
3. **M3 Collections with a capacity** (FEAT-021): `src/std/` with `list.grz`, `text.grz`, `map.grz`, the attributes of R9, `auto` with `E0216`, `E0211`, the conversions to slice and `str`, freezing while walked; the `registry` of Chapter 15 complete and Chapter 16 up to "Alocadores".
4. **M4 Text to number** (FEAT-023): `T.parse`, `T.parse_base`, `bool.parse`, `text.ParseError`.
5. **M5 Allocators** (FEAT-022): `mem.grz` with the arena, `mem.Allocator` and `mem.heap`, the forms without a capacity, `reserve`, `@release`; Chapter 16 complete and "Um alocador qualquer" of Chapter 18.
6. **M6 Origins of references** (FEAT-020): `from` in its four forms, `E0506`, `E0508`, the stores of the library's methods; Chapter 18 complete.
7. **M7 Book, editors, performance and docs** (IMP-020, IMP-021): extractor for Chapters 15 to 18 in four languages, grammar and highlighting checks, `performance.md` complete and the five programs in `bench/programs/`, architecture pages, ADR-0025 to ADR-0027, README, MT-RUN-008.
