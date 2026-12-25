# Tasks: The promise of text, and the arguments of a program

**Input**: `specs/023-text-promise-and-program-arguments/spec.md`, `plan.md` and `research.md`

## Phase 1: The book (M1)
- [X] T001 `docs/src/ch06-dono-unico.md`: the type `str`, the cut, the examples that make a `str` from a buffer; `ch05-palavras.md`: the lines (FR-001, FR-010)
- [X] T002 `ch12-erros.md`, `ch16-colecoes.md`, `ch20-testes.md` and Appendices B and C: `NotText`, the functions, `E0402`, trap `utf8` (FR-002, FR-011)
- [X] T003 `ch08-structs.md`: rule 10, with its error (FR-003)
- [X] T004 `ch21-hex-dump.md`, `ch34-comando.md`, `ap-f-vindo-do-c.md`: rules 11 to 16 and `argc`/`argv` (FR-004 to FR-006)
- [X] T005 `docs/tools/check_grammar.py` and `extract_cases.py`; the cases of the book that now run; every block of the book that makes a `str` from bytes

## Phase 2: Text (M2)
- [X] T006 Cases of rules 1 to 3 in `tests/etapa-6/{pass,fail,trap}/`, seen failing
- [X] T007 `src/types.rs` and every place that names `Ty::Slice`: the case `Str`; `coerce` with `E0202`; the suite passes again, with the changed cases listed (SC-003)
- [X] T008 `src/check.rs`, `src/bounds.rs`, `src/emit.rs`, `src/traps.rs`, `src/rt/grz_rt.h`: the check of a cut, `E0402`, trap `utf8`
- [X] T009 Cases of the functions, with the boundaries and the texts of story 2, seen failing; `src/std/text.grz`, `src/std/decl/`, `src/check.rs`: `from_utf8`, `utf8_prefix`, `set_lossy`, `fit` (FR-002)
- [X] T010 `src/rt/grz_rt.h`, `src/check.rs`: the lines and `NotText`, with a file in Latin-1 and a buffer that cuts a letter (FR-010)
- [X] T011 `bench/` against `dev`, side by side (SC-005)

## Phase 3: Empty values (M3)
- [X] T012 Cases of rule 10 in `fail/` and `pass/`, seen failing; `src/check.rs`: `{}`, a field left out, `starting_value` (FR-003)

## Phase 4: The command (M4)
- [X] T013 `tests/pipe.rs`: each command of story 4 with a reader that goes away, seen failing
- [X] T014 `src/out.rs` and every `print` of `src/`; the clippy lints; the temporary folders (FR-007)
- [X] T015 `src/main.rs`, `src/bin/grz.rs`, `src/driver.rs`: `args_os` and the usage error (FR-007), with its case in `tests/args.rs`

## Phase 5: Arguments (M5)
- [X] T016 A case that creates and opens `ação.txt`, run on Windows in CI before the fix (BUG-041)
- [X] T017 `tests/suite.rs`: the directive `// args:`; cases of the four forms of `main` and of the refused ones (FR-004)
- [X] T018 `src/sigs.rs`, `src/emit.rs`, `src/rt/grz_rt.h`: the form of `main`, the entry point, `grz_args` on the three systems (FR-004, FR-005)
- [X] T019 `src/driver.rs`, `src/watch.rs`: the split at `--` and the arguments of `run` for a file, a folder, a package and `--watch`; `tests/args.rs` with the edge cases (FR-006)
- [X] T020 `src/rt/grz_rt.h`: paths on Windows (FR-008)
- [X] T021 The C of `bench/` and of the suite compared with `dev` (SC-002)

## Phase 6: Docs and close (M6)
- [X] T022 Translations in `docs/po/`; the books build and `tests/book-*/` are current
- [X] T023 ADR-0037 and ADR-0038, then the constitution; `docs/architecture/`; `tests/README.md`; README; `src/explain/`; the Candidate workflow
- [X] T024 Backlog: FEAT-096 and the item of the targets with no system get what this plan decides for them; `{b:c}` and FR-009 go to plan 2
- [X] T025 `cargo test`, protocol checks, pull request into `dev`; the six items closed on merge
