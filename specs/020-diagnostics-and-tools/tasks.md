# Tasks: Diagnostics for tools, and the tools of the command

**Input**: `specs/020-diagnostics-and-tools/spec.md`, `plan.md`, `research.md`, `contracts/`

The book changes first in every phase (ADR-0004). Then the cases are written, and seen failing on `dev`, before the code that makes them pass. An existing case is never changed to make it pass. At the end of every phase:

- `cargo test` (with the sanitizers), `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` pass.
- `python docs/tools/check_grammar.py` and `python docs/tools/extract_cases.py --check` pass.
- The milestone's pull request carries the `bench/run.py` table against `dev`.

## Phase 1: Diagnostics as data (US1, US2, US3, P1, M1: IMP-046, FEAT-084, FEAT-091)

- [x] T001 [P] `src/json.rs`: write and read JSON, unit tests from RFC 8259; its phase in `tests/architecture.rs`
- [x] T002 [US1] `src/diag.rs`: `Edit` and `Diagnostic.edits`; the JSON form of `contracts/json.md`; `src/driver.rs`: `--format json` on `check`, `build`, `run` and `test`, traps read from the runtime's line
- [x] T003 [US1] `tests/json.rs`: every `fail/` case of the suite through `--format json` gives the codes and lines of the text form (SC-001); a trap through `run --format json`
- [x] T004 [US2] `docs/src/ap-c-erros.md` and `docs/src/ch34-comando.md`: `grizzly help <code>`; the four codes the compiler gives that the appendix lacked (`E0001`, `E0003`, `E0101`, `E0201`); translations
- [x] T005 [US2] `docs/tools/explain.py` (with `--check`), `tests/explain.toml`, `src/explain.rs` and `src/explain/`: `grizzly help <code>` and `grizzly help <subcommand>`; `tests/help.rs`: every code the compiler emits has an explanation, and its examples give that code and compile (SC-002)
- [x] T006 [US3] `docs/src/ch12-erros.md`: the listing of `--traps` as the compiler prints it; translations
- [x] T007 [US3] `src/emit.rs` records each check left with span, kind and source text; `src/bounds.rs` counts the ones removed; `src/driver.rs`: `check --traps`, text and JSON
- [x] T008 [US3] `tests/etapa-5/`: `--traps` cases (a bounds, an overflow, a panic, none left); a test that the counts equal `bench/evaluate.py`'s for `bench/programs` (SC-003)

## Phase 2: Fix and watch (US4, P2, M2: FEAT-029)

- [ ] T009 [US4] `docs/src/ch34-comando.md`: the codes `fix` knows and its listing; translations
- [ ] T010 [P] [US4] `tests/suite.rs`: a `fix/` kind of case, a program and its `.fixed` result; one case per code of R3 (`E0002`, `E0210`, `E0205`, `E0302`, `E0505`, `E0603`) and one where nothing is fixed (`E0601`)
- [ ] T011 [US4] edits on those diagnostics in `src/parser.rs`, `src/check.rs`, `src/sigs.rs`, `src/borrow.rs`, `src/patterns.rs`
- [ ] T012 [US4] `src/fix.rs`: apply, check again, at most ten rounds, never a file that does not parse; `--dry-run`; the listing
- [ ] T013 [US4] `src/watch.rs`: modification times every 250 ms, 100 ms of quiet, `--watch` on `check`, `run` and `test`; unit test of the debounce; an integration test that edits a file and sees the second build

## Phase 3: Documentation (US5, P2, M3: FEAT-027)

- [ ] T014 [US5] `docs/src/ch33-biblioteca.md` and `ch34-comando.md`: what `grizzly doc` writes, `W0001`, the name of a doc test; Appendix C opens the warnings; translations
- [ ] T015 [US5] `src/lexer.rs` and `src/parser.rs`: `///` and `//!` kept and attached to items; `grizzly fmt` keeps them
- [ ] T016 [P] [US5] `src/markdown.rs`: the subset of R4, escaping, unit tests
- [ ] T017 [US5] `src/doc.rs`: `--list` in the book's form, the pages in `build/doc`, `--open`
- [ ] T018 [US5] examples as tests in `grizzly test` (`<module>.<item> (doc)`); `check --docs` with `W0001`
- [ ] T019 [US5] `tests/etapa-5/`: the `wire` library of Chapter 33 (its `--list`, its doc test), a failing example, `W0001`

## Phase 4: Language server (US6, P2, M4: FEAT-028)

- [ ] T020 [US6] `docs/src/ch02-primeiros-passos.md`: what the editor does with `grizzly lsp`; translations
- [ ] T021 [US6] `src/names.rs`: declarations and uses with spans, from the typed tree and the signatures
- [ ] T022 [US6] `src/lsp.rs`: framing, `initialize`, `shutdown`, `exit`, the text sync, diagnostics after 150 ms of quiet, `completion`, `definition`, `hover`, `rename`, `codeAction`, `formatting`; UTF-16 positions
- [ ] T023 [US6] `tests/lsp.rs`: each request on a package of the suite, the answer time (SC-004), a file that does not parse
- [ ] T024 [US6] `editors/vscode/`: `vscode-languageclient`, the `grizzly.path` setting, colors kept when the server cannot start; its tests start the server

## Phase 5: Debugger, Tree-sitter and skill (US7, US8, P3, M5 and M6: FEAT-058, FEAT-057, IMP-047)

- [ ] T025 [US7] `src/emit.rs`: Grizzly type names in the development build; temporaries in the innermost block; `src/rt/debug/grizzly_gdb.py` and `grizzly_lldb.py`; the `.debug_gdb_scripts` entry
- [ ] T026 [US7] `tests/debugger.rs`: `u8`, `str`, a slice, an optional, an error union and an enum shown as Grizzly in GDB and LLDB; temporaries hidden in GDB
- [ ] T027 [US7] the installers and the release archives bring `share/grizzly/debug/`; the extension's debug configuration loads the LLDB script
- [ ] T028 [P] [US8] `editors/tree-sitter/`: the grammar, highlight queries, the generated parser; a CI job that parses every code block of the book (SC-005) and checks the committed parser
- [ ] T029 [P] [US8] `docs/tools/skill.py` and `editors/skill/grizzly/`; `--check` in CI; the release attaches the skill

## Phase 6: Docs and close (M7)

- [ ] T030 ADR-0033 (the JSON form) and ADR-0034 (the language server is the compiler, and the debugger's formatters)
- [ ] T031 [P] `docs/architecture/tools.md` (new), `compiler.md`, `editors.md`, `runtime.md`, `tests/architecture.rs`, edited in place
- [ ] T032 [P] `README.md`: the new commands, the editor and the debugger
- [ ] T033 [P] `tests/MANUAL_TESTS.md` and the Candidate workflow: the new commands with the installed `grizzly`; the screenshots of the pages and of VS Code
- [ ] T034 `constitution generate`, then `constitution check`
- [ ] T035 `architecture-docs build_index`, `check_docs`, `user-docs check_readme`, `software-design check_design`, `quality-assurance manual_tests validate`: zero errors
- [ ] T036 IMP-048 moved to v1.0.0 on approval (2026-12-20); `backlog close` of the plan's items with the pull requests, on merge; the plan's milestones checked
