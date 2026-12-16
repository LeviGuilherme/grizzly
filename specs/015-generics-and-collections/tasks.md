# Tasks: Generics and collections

**Input**: `specs/015-generics-and-collections/spec.md`, `plan.md`, `research.md`, `data-model.md`, `contracts/`, `quickstart.md`

Tests come first in every phase: the cases of `tests/etapa-4/` and the book cases of the chapter are written and fail before the code that makes them pass. `cargo test`, `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` pass at the end of every phase. A difference between a book example and the rules goes to the author before any code changes it. Every milestone pull request carries the `bench/run.py` table against `dev`, and is reviewed for IMP-021 (R20).

## Phase 1: Setup

- [x] T001 `tests/etapa-4/{pass,trap,fail}/` folders and the suite's discovery of them in `tests/suite.rs`
- [ ] T002 [P] `docs/tools/extract_cases.py`: `CHAPTERS` gains `ch15` to `ch18`, the `wire` queue as a folder case; regenerate `tests/book*/` and see the new cases fail (M1: folder cases and Chapter 17 up to its sixth section; the other chapters join with their milestones)
- [x] T003 [P] `tests/architecture.rs`: the phase of `ifaces` (signatures); instances need no module of their own (R1)

## Phase 2: Foundational

- [ ] T004 `src/lexer.rs`: `interface`, `extend`, `dyn`, `from`, `take`, `auto` as keywords; unit tests
- [ ] T005 `src/ast.rs`, `src/parser.rs`: generic parameters on structs and functions, generic arguments in types and calls, `where` with bounds and `+`, `interface` and `extend` declarations, `: I1, I2` and `: I if T: I` on structs, `dyn` types, `from(...)` clauses, `pub ref struct`; parser unit tests; `python3 docs/tools/check_grammar.py` still passes
- [ ] T006 `src/types.rs`: `Ty::Param`, `Ty::Inst`, `Ty::Dyn`, `ArrayLen` with constant expressions (data-model)
- [ ] T007 `src/sigs.rs`: `TemplateInfo`, value parameters in the constant evaluator, `StructInfo` with `is_ref`, `zero` and `attrs`, `FnInfo` with `generics`, `origins` and `stores` (data-model)
- [x] T008 The driver runs the signature and body phases in rounds until no new instance appears (R1)

## Phase 3: Write a type or a function once for every type (US1, P1, M1, FEAT-020)

- [x] T009 [P] [US1] `tests/etapa-4/` cases: generic structs with methods and `Self`, generic functions with deduction and with written arguments, value parameters in lengths and expressions, `where N > 0`, `take`, `: Zero` from another module, the same instance in two modules, a template never used; `fail/` for `E0205` with the note on `T`, `E0703`, `E0304`, `E0507`, an argument that cannot be deduced, the depth limit
- [x] T010 [US1] `src/check.rs`: bodies of templates with abstract parameters, `T` as the most restricted type, deduction (R2, R4), `take` (R14)
- [x] T011 [US1] `src/sigs.rs`: `where` over value parameters (`E0703`), `: Zero` with `E0304` and `pub ref struct` with `E0507` (R3, R15)
- [x] T012 [US1] `src/borrow.rs`, `src/bounds.rs`: `T` moved and dropped as a resource; value parameters as constants in intervals (a resource given to a field of `{ ... }` now moves, which stage 2 missed)
- [x] T013 [US1] `src/sigs.rs`, `src/driver.rs`: abstract and concrete instances, keys, C names, the depth limit (R1, R21); `grizzly fmt` keeps the angles of templates tight
- [x] T014 [US1] `src/emit.rs`: one struct and set of functions per instance, `#line` of the template (contracts/c-and-runtime.md)
- [x] T015 [US1] The `wire` queue of Chapter 17 up to "O que se pode fazer com um `T`" passes in `tests/book*/`; performance note for templates in `performance.md`

## Phase 4: Say what a template needs, and give it to a type (US2, P1, M2, FEAT-020)

- [x] T016 [P] [US2] `tests/etapa-4/` cases: interfaces with `Self`, declarations on structs, several interfaces, `extend` on `u32`, `Pair<T> : Show if T: Show`, bounds with `+`, `Task : Ord` with all four comparisons, derived `Eq`, `Hash`, `Copy`, `dyn` with two types and a list of `ref dyn`; `fail/` for `E0701`, `E0702`, `E0704`, `E0705`, `E0706`, a second implementation, `extend` in a third module (M2: all but the list of `ref dyn` and a map keyed by a derived `Hash`, which need M3's collections)
- [x] T017 [US2] `src/ifaces.rs`: the implementation table, derivation, conditional implementations, lookup (R5, R6); covered by the `tests/etapa-4/` cases, as the lookup needs a whole program
- [x] T018 [US2] The library interfaces (R6): built into `src/ifaces.rs` and found by name after the module's own, so no `core` module is needed
- [x] T019 [US2] `src/check.rs`: bounds, interface calls on `T`, operators as calls, `E0701`, `E0702`; `Show` in `{}` and `io.Writer` (R6, R7)
- [x] T020 [US2] `src/check.rs`, `src/emit.rs`: `dyn` conversion, calls through tables, one table per (type, interface) (R8)
- [ ] T021 [US2] `src/rt/grz_rt.h`: `grz_writer` for standard output, standard error and a text buffer (M2: `io.Writer` writes to standard output; M3: a `Text` through `grz_sink`, for `format`; standard error waits for a book example that needs it)
- [x] T022 [US2] Chapter 17 complete and Chapter 18 up to "Um alocador qualquer" pass in `tests/book*/`; performance notes for interfaces and `dyn`

## Phase 5: Keep a variable number of values with a limit in the type (US3, P1, M3, FEAT-021)

- [x] T023 [P] [US3] `tests/etapa-4/` cases: `List<T, N>` with every operation of Chapter 16, a list as a slice, `for` over a list, `rev` with `remove`, `sort` of numbers and of a `Task : Ord` (empty, one element, equal elements, already sorted, reversed), `Text<N>` with every operation, `Text` as `str`, `==` between `Text` and `str`, `auto` capacities, `Map` with every operation and its order, a list of `fs.File`; `trap/` for an index and a slice past `len` and `remove` of a missing position; `fail/` for `E0211`, `E0216`, `E0604` on `push`, `E0501` for a `push` inside a `for`, `E0702` for `sort` on a list of a type that is not `Ord` (M3: the ignored `push` is `E0210`, as Chapter 11 says and `etapa-3` tests, and Chapter 15 now shows it; also `E0702` for a map key that is not `Hash` and `E0201` for a list literal past its capacity)
- [x] T024 [US3] `src/modules.rs`: `src/std/` sources embedded with `include_str!`, loaded on import; the attributes of R9 accepted only there (`E0217` elsewhere); two forms per name (R10) (M3: the forms with a capacity; the second form of each name comes with the allocators in M5)
- [x] T024a [US3] The book first: Chapter 16's `List` table gains `xs.sort()` and the sentence that it is not stable, Chapter 18's sentence on sorting points to it; `docs/po/` follows (R18)
- [x] T025 [US3] `src/std/list.grz` (with `sort` as a heapsort, R18), `src/std/text.grz`, `src/std/map.grz`: the forms with a capacity, with `@test` cases run by `grizzly test src/std` (R9, R12) (M3: the library is tested through `tests/etapa-4/`, every operation and its traps; `grizzly test` takes a program, and the library files are modules of `std` that a program imports)
- [x] T026 [US3] `src/check.rs`, `src/borrow.rs`, `src/bounds.rs`, `src/emit.rs`: `@sequence` and `@text` (index and slice against `len`, `for`, the conversions, freezing), `auto`, `E0211`, `E0216` (R9, R13)
- [x] T027 [US3] The `registry` of Chapter 15 complete, both capacities, and Chapter 16 up to "Alocadores" pass in `tests/book*/`; performance notes for `List`, `Text` and `Map`

## Phase 6: Turn text into a number (US6, P2, M4, FEAT-023)

- [x] T028 [P] [US6] `tests/etapa-4/` cases: `parse` for every integer type at its limits, `parse_base` from 2 to 36, `f64.parse` and `f32.parse`, `bool.parse`, each `ParseError` variant with the inputs of the spec
- [x] T029 [US6] `src/std/text.grz`: integer parsing with `checked`, the float grammar check, `ParseError`; `src/rt/grz_rt.h`: `grz_parse_f64`; `src/check.rs`: `T.parse` reached through the type name with no import (R17) (M4: `std/text.grz` checks the float grammar and gives the text back; `src/modules.rs` loads `std.text` when a module calls `parse` or `parse_base`; naming `text.ParseError` needs the import, as `map.Error` does)
- [x] T030 [US6] Performance note for `parse`

## Phase 7: Take memory from an allocator (US4, P2, M5, FEAT-022)

- [x] T031 [P] [US4] `tests/etapa-4/` cases: arena over an array, several collections on one arena, `reset` in rounds, `reserve`, `arena.copy`, `mem.heap` with lists, texts and maps, `squares<A: mem.Allocator>` with both allocators, an allocation that fails; `fail/` for `E0504` on a returned list, `E0501` on `reset`
- [x] T032 [US4] `src/std/mem.grz`: `Allocator`, `Arena`, `Heap`, `mem.heap`, `mem.carve`, `@release` (R11)
- [x] T033 [US4] `src/std/list.grz`, `text.grz`, `map.grz`: the forms without a capacity as `pub ref struct`, growth by doubling, `reserve`
- [x] T034 [US4] `src/borrow.rs`, `src/emit.rs`: `ref` fields in library structs, `@release` at the owner's end; `src/rt/grz_rt.h`: `grz_sys_alloc`, `grz_sys_grow`, `grz_sys_free`
- [x] T035 [US4] Chapter 16 complete and "Um alocador qualquer" of Chapter 18 pass in `tests/book*/`; performance note for the arena and the heap
  - Note (M5): the extraction reads Chapters 15 and 16 whole and Chapter 18 up to "Quando a regra é cautelosa demais"; their allocator examples are pieces of programs, which the extraction skips, so `tests/etapa-4/` holds them as programs: `p38` to `p44` (the rounds of Chapter 16 in `p43`, `squares` in `p40`), `f49` (`make` of Chapter 15) and `f50`. `mem.carve` of T032 became `mem.renew`, `mem.discard`, `mem.drop_each` and `mem.pad` (R11, changed in M5).

## Phase 8: Say where a reference comes from (US5, P2, M6, FEAT-020)

- [x] T036 [P] [US5] `tests/etapa-4/` cases: `from(a)`, `from(a, b)`, `from(it.field)`, `from(dest: origin)` with a caller frozen against the origin, a `Queue<str, 4>` over a buffer; `fail/` for `E0501` without `from`, `E0506`, `E0508`
- [x] T037 [US5] `src/borrow.rs`: origins and stores in the body and at calls; the stores of the library's methods (R16)
- [x] T038 [US5] Chapter 18 complete passes in `tests/book*/`
  - The cases of "A origem das referências" are fragments, which `extract_cases.py` skips; `p46` and `f68` to `f72` run them as the book writes them. The extraction now covers the whole chapter.

## Phase 9: Polish and cross-cutting

- [x] T039 [P] `bench/programs/`: `registry`, `generic_queue`, `list_ops`, `text_build`, `map_lookup` in Grizzly, C, C++, Rust and Go (FR-036); `performance.md` complete (FR-035)
- [x] T040 [P] The book: Appendix C and Chapter 18 with the codes the author agrees to (`E0706`, `E0707`), Appendix E with the new forms; `docs/po/` updated; `python3 docs/tools/book.py cases`
  - Note (M7): the translations in `docs/po/` and `tests/book-<lang>/` are written by the book workflow, which commits them to the branch of the pull request.
- [x] T041 [P] `editors/`: the new keywords; `python3 docs/tools/check_highlighting.py`; the Stage-4 sample in the editor snapshots
- [x] T042 [P] `docs/architecture/compiler.md`, `runtime.md`, `benchmarks.md` (`acceptance.md` needed no change); ADR-0025, ADR-0026, ADR-0027; `architecture-docs build_index` and `check_docs`
- [x] T043 [P] README features up to Chapter 18, examples in English; `user-docs check_readme`
- [x] T044 Manual test MT-RUN-010 (`grizzly emit-c` of the `wire` queue; MT-RUN-008 was taken by the tests of Chapter 20); `quality-assurance manual_tests validate`
- [x] T045 Run `quickstart.md` end to end
  - Note (M7): step 2 now names the cases that check the library, since a file of `src/std/` is not a program. Step 7: `List` push and index and the arena are within 5% of C (the notes of M3 and M5); `generic_queue` is 1.85 times C, all of it in the checks of `push` and `pop` and the zero `take` leaves, which the proofs of the second plan (IMP-005, IMP-013) take up.

## Dependencies

- Phase 2 blocks everything. US1 (Phase 3) blocks US2; US2 blocks US3 (the library needs interfaces and `dyn` is used by the allocator forms); US3 blocks US6 and US4; US5 needs US3 and US4 for the stores of the library; Phase 9 runs at the end, its `[P]` tasks in parallel.
- Milestones of `docs/plans/grizzly_generics_and_collections.md`: M1 = Phase 3, M2 = Phase 4, M3 = Phase 5, M4 = Phase 6, M5 = Phase 7, M6 = Phase 8, M7 = Phase 9.
