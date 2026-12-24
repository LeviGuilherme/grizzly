# Tasks: The promise of text, and the arguments of a program

**Input**: `specs/023-text-promise-and-program-arguments/spec.md`, `plan.md` and `research.md`

## Phase 1: The book (M1)
- [ ] T001 `docs/src/ch06-dono-unico.md`, `ch16-colecoes.md`: rules 1 to 4 and `is_utf8` (FR-001, FR-002)
- [ ] T002 `docs/src/ch08-structs.md`: rule 5, with its error (FR-003)
- [ ] T003 `docs/src/ch21-hex-dump.md`, `ch34-comando.md`, `ap-f-vindo-do-c.md`: rules 6 to 11 and `argc`/`argv` (FR-004 to FR-006)
- [ ] T004 `docs/tools/check_grammar.py` and `extract_cases.py`; the cases of the book that now run

## Phase 2: Text and empty values (M2)
- [ ] T005 Cases of `is_utf8` with every boundary of story 2, and the two programs of BUG-040, in `tests/etapa-6/pass/`, seen failing
- [ ] T006 `src/std/text.grz`, `src/check.rs`, `src/std/decl/language.grz`: `is_utf8` on `str` and `Text`; the messages and comments that promise valid UTF-8 (FR-001, FR-002)
- [ ] T007 Cases of rule 5 in `fail/` and `pass/`, seen failing; `src/check.rs`: `{}`, a field left out, `starting_value` (FR-003)

## Phase 3: The command (M3)
- [ ] T008 `tests/pipe.rs`: each command of story 4 with a reader that goes away, seen failing
- [ ] T009 `src/out.rs` and every `print` of `src/`; the clippy lints; the temporary folders (FR-007)
- [ ] T010 `src/main.rs`, `src/bin/grz.rs`, `src/driver.rs`: `args_os` and the usage error (FR-007), with its case in `tests/args.rs`

## Phase 4: Arguments (M4)
- [ ] T011 A case that creates and opens `ação.txt`, run on Windows in CI before the fix (BUG-041)
- [ ] T012 `tests/suite.rs`: the directive `// args:`; cases of the four forms of `main` and of the refused ones (FR-004)
- [ ] T013 `src/sigs.rs`, `src/emit.rs`, `src/rt/grz_rt.h`: the form of `main`, the entry point, `grz_args` on the three systems (FR-004, FR-005)
- [ ] T014 `src/driver.rs`, `src/watch.rs`: the split at `--` and the arguments of `run` for a file, a folder, a package and `--watch`; `tests/args.rs` with the edge cases (FR-006)
- [ ] T015 `src/rt/grz_rt.h`: paths on Windows (FR-008)
- [ ] T016 The C of `bench/` and of the suite compared with `dev` (SC-002)

## Phase 5: Docs and close (M5)
- [ ] T017 Translations in `docs/po/`; the books build and `tests/book-*/` are current
- [ ] T018 ADR-0037 and ADR-0038, then the constitution; `docs/architecture/`; `tests/README.md`; README; `src/explain/`; the Candidate workflow
- [ ] T019 Backlog: FEAT-096 gets the consequence of rule 1 for `runes`, and the item of the targets with no system gets the question of `main`; FR-009 goes to plan 2
- [ ] T020 `cargo test`, `bench/run.py` against `dev`, protocol checks, pull request into `dev`; the six items closed on merge
