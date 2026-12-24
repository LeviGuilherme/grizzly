# Tasks: Text functions

**Input**: `specs/025-text-functions/spec.md`, `plan.md` and `research.md`

## Phase 1: The book (M1)
- [x] T001 `docs/src/ch16-colecoes.md`: a section on working with text, with the rule of the names (rules 5 to 15) (FR-001)
- [x] T002 `ch06-dono-unico.md`, `ch15-registry.md`, `ch22-closures-iteradores.md`, `ch33-biblioteca.md` and Appendices B and F (FR-001)

## Phase 2: Comparing (M2)
- [x] T003 Cases of rules 1 to 4, seen failing
- [x] T004 `src/check.rs`, `src/ifaces.rs`, `src/emit.rs`, `src/rt/grz_rt.h` (R2)

## Phase 3: Searching (M3)
- [x] T005 Cases of rules 5 to 8, seen failing, and the comparison with Rust over generated texts
- [x] T006 `src/rt/grz_rt.h`, `src/std/mem.grz`: the search and its linear form (R1)
- [x] T007 `src/check.rs`, `src/std/text.grz`: the table of names and the functions (R3)
- [x] T008 The measures of SC-002 and SC-003

## Phase 4: Spaces and case (M4)
- [x] T009 `mem.copy` in `src/std/mem.grz`, `text.grz` and `list.grz`, with `text_build` and `list_ops` before and after (R6)
- [x] T010 Cases of rules 9 to 12, seen failing; `src/std/text.grz`

## Phase 5: Replacing (M5)
- [x] T011 Cases of rules 13 to 15, seen failing; `src/std/text.grz` (R4)

## Phase 6: Walking (M6)
- [x] T012 Cases of rules 16 to 19, seen failing; the module of the walks and its loading in `src/modules.rs` (R3)

## Phase 7: Letters (M7)
- [x] T013 Cases of rules 20 to 22, seen failing; the test over every code point
- [x] T014 The tool that generates the tables, their module and the ten functions (R5), with the sizes of SC-005

## Phase 8: Docs and close (M8)
- [x] T015 `src/complete.rs`, `src/lsp.rs`, `src/std/decl/`, `editors/` (rule 24)
- [x] T016 Translations; `tests/book-*/`; `src/explain/`
- [x] T017 The new program of `bench/` in the five languages (SC-006); `tests/fuzz/`
- [x] T018 ADR-0045 and ADR-0046, the constitution, architecture pages, README
- [x] T019 `bench/` against `dev` (SC-004), `cargo test`, protocol checks, pull request into `dev`
