# Tasks: Closures, iterators and runes

**Input**: `specs/024-closures-iterators-and-runes/spec.md`, `plan.md` and `research.md`

## Phase 1: The book (M1)
- [x] T001 `docs/src/ch22-closures-iteradores.md`: what rules 2, 3, 6, 9, 10, 11, 15, 16 and 18 add; a section on the letters of a text (FR-001)
- [x] T002 `ch06-dono-unico.md`, `ch16-colecoes.md`, `ch18-generics.md`, `ch21-hex-dump.md` and Appendices A, B, C, D and F (FR-001)
- [x] T003 Appendix E, `docs/tools/check_grammar.py` and `extract_cases.py`: `rune`, the literals, the formats, methods with parameters; the cases that now run

## Phase 2: Functions as values (M2)
- [x] T004 Cases of rules 1 to 6 in `tests/etapa-6/`, seen failing
- [x] T005 `src/parser.rs`, `src/ast.rs`, `src/types.rs`, `src/sigs.rs`: the type and the compatibility of a function (FR-002)
- [x] T006 `src/check.rs`, `src/borrow.rs`, `src/emit.rs`: the value, the call, constant tables (R1)

## Phase 3: Closures (M3)
- [x] T007 Cases of rules 7 to 9 and 13 and the attack cases, seen failing
- [x] T008 `src/parser.rs`, `src/check.rs`, `src/tast.rs`: the forms, the types from the place, the captures (R2)
- [x] T009 `src/borrow.rs`: the loans of a closure and of its call (R3)
- [x] T010 `src/emit.rs`: the function and the struct, with the lines for the debugger
- [x] T011 `src/sigs.rs`, `src/check.rs`: the bound by a `fn` type and the deduction (rule 13)

## Phase 4: Closures that are kept (M4)
- [x] T012 Cases of rules 10 to 12, seen failing; `src/std/closure.grz`, `src/check.rs`, `src/emit.rs`, `src/rt/grz_rt.h` (R4)

## Phase 5: Interfaces (M5)
- [x] T013 Cases of rules 14 to 16, seen failing
- [x] T014 `src/parser.rs`, `src/sigs.rs`, `src/ifaces.rs`, `src/check.rs`: methods with parameters, interfaces with parameters, functions with a body, `dyn` (R5)

## Phase 6: Iterators (M6)
- [x] T015 Cases of rules 17 to 19, seen failing
- [x] T016 `src/check.rs`, `src/modules.rs`, `src/std/iter.grz`, `src/std/list.grz`: `for`, the methods, `iter`, `add_all` (R6)
- [x] T017 The chain against the loop written by hand in `bench/`, and its C read for indirect calls (SC-002)

## Phase 7: Runes (M7)
- [x] T018 Cases of rules 20 to 24, seen failing; the test over every number
- [x] T019 `src/lexer.rs`, `src/types.rs`, `src/check.rs`, `src/emit.rs`, `src/std/text.grz`, `src/rt/grz_rt.h` (R7)
- [x] T020 `runes()` against `chars()` of Rust in `bench/` (SC-005)

## Phase 8: hex-dump (M8)
- [x] T021 Cases of rules 25 to 27, seen failing; `src/check.rs`, `src/emit.rs`, `src/rt/grz_rt.h` (R8)
- [x] T022 `hex-dump` as a case, with the sizes of story 4, on the three systems (SC-001)

## Phase 9: Docs and close (M9)
- [x] T023 `src/fmt.rs`, `src/uses.rs`, `src/complete.rs`, `src/docs.rs`, `src/std/decl/`, the debugger's scripts, `editors/` (FR-008)
- [x] T024 Translations; `tests/book-*/`; `src/explain/`
- [x] T025 ADR-0039 to ADR-0041, the constitution, architecture pages, README, `tests/fuzz/`
- [x] T026 `bench/` against `dev` (SC-003), `cargo test`, protocol checks, pull request into `dev`
