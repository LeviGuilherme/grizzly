# Tasks: References to one value, and a faster Map

**Input**: `specs/021-references-to-values/spec.md`, `plan.md` and `research.md`

The book changes first in every phase (ADR-0004). Then the cases are written, and seen failing on `dev`, before the code that makes them pass. An existing case is never changed to make it pass.

At the end of every phase:

- `cargo test` (with the sanitizers), `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` pass.
- `python docs/tools/check_grammar.py`, `python docs/tools/check_tree_sitter.py`, `python docs/tools/extract_cases.py --check` and `python docs/tools/skill.py --check` pass.

## Phase 1: The book (M1)

- [x] T001 `docs/src/ch06-dono-unico.md`: a section on references to one value as results and locals, with the nine rules in the book's words and their `E0501`, `E0504` and `E0505` examples
- [x] T002 `docs/src/ch10-enums.md`: `const ref? T` and `ref? T`, and why the `?` comes after `ref`
- [x] T003 `docs/src/ch16-colecoes.md`: `find` and `edit` in the table, an example with a value that is not copied, and the `E0501` of a `put` while a `find` result is in use
- [x] T004 `docs/src/ch24-pools.md`: `Tasks.find(id)` and `Tasks.edit(id)` next to `Tasks[id]` and `has`
- [x] T005 `docs/grammar/grizzly.lark` and `docs/src/ap-e-gramatica.md`: `ref?` in a type; `check_grammar.py`; translations of the four chapters and the appendix

## Phase 2: References as results and locals (US2, M2)

- [x] T006 [US2] `tests/etapa-5/`: one `pass/` and one `fail/` case per rule (1 to 9), seen failing on `dev`
- [x] T007 [US2] `src/ast.rs`, `src/parser.rs`, `src/fmt.rs`: the forms of rule 1 in results and locals
- [x] T008 [US2] `src/types.rs`, `src/sigs.rs`, `src/check.rs`, `src/tast.rs`: `Ty::Ref`, `E0201` elsewhere, reading and writing through a reference, `is some`, `else` and `switch` on the optional form
- [x] T009 [US2] `src/borrow.rs`: loans of reference locals and results, including `E0501`, `E0502`, `E0503`, `E0504`, `E0505` and `E0506`
- [x] T010 [US2] `src/emit.rs`: pointers, and `NULL` for `none`; a `tests/debugger.rs` case for a reference's value
- [x] T011 [US2] the adversarial cases of the spec's Edge Cases, under the sanitizers

## Phase 3: Map (US1, US3, M3)

- [x] T012 [US1] `src/std/map.grz`: `find` and `edit` on both forms, with `from(map)`; the book's Chapter 16 cases; the map adversarial cases (a `put` that grows, two `edit`s, a `remove`)
- [x] T013 [US3] `src/std/map.grz`: `remove` by backward-shift deletion and renumbering, and one hash per `put`; `src/emit.rs` and `src/rt/grz_rt.h`: the one-step integer hash; a case that removes and puts across a wrapped cluster
- [x] T014 [US3] `bench/run.py --only map_lookup` against `dev` (SC-002) and the whole `bench/run.py` against `dev` (SC-003)

## Phase 4: Tools and records (M4)

- [x] T015 `editors/tree-sitter/grammar.js` with `ref?`, regenerated; `python docs/tools/skill.py`
- [x] T016 ADR-0035; `docs/architecture/compiler.md` and `runtime.md`; the README's feature list
- [x] T017 `constitution generate` and `check`, `architecture-docs build_index` and `check_docs`, `user-docs check_readme`, `software-design check_design` and `quality-assurance manual_tests validate`
- [x] T018 Close FEAT-089 and IMP-052 on merge, and check the plan's milestones
