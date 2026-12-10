# Tasks: Syntax highlighting in editors and in the book

**Input**: `specs/005-editor-highlighting/spec.md` and `plan.md`

## Phase 1: Tests first

- [X] T001 [P] Samples in `editors/test/samples/` for every token class and edge case of the spec; runner `editors/test/run.mjs` with `vscode-textmate` and `vscode-oniguruma` (FR-010)
- [X] T002 [P] `docs/tools/check_highlighting.py`: keywords of `grizzly.lark` against the TextMate grammar and the highlight.js definition (FR-009, SC-003)

## Phase 2: Editors

- [X] T003 [US1] `editors/grizzly.tmLanguage.json` (FR-001 to FR-003); snapshots reviewed and committed
- [X] T004 [US1] `editors/vscode/`: manifest, language configuration, README, LICENSE, PUBLISHING.md (FR-004, FR-006)
- [X] T005 [US3] `editors/README.md`: VS Code, Sublime Text, JetBrains

## Phase 3: Book

- [X] T006 [US2] Retag Grizzly blocks of `docs/src/` as `c,grizzly`; `check_grammar.py` and `extract_cases.py` read them; translation catalogs unchanged; extracted cases unchanged (FR-007)
- [X] T007 [US2] `docs/theme/grizzly-highlight.js` and `book.toml` (FR-008, SC-001)

## Phase 4: CI, release and documentation

- [X] T008 `ci.yml` job `editors`; `book.yml` runs the sync check
- [X] T009 `release.yml` attaches `grizzly-<version>.vsix` and lists it in `SHA256SUMS`; `version_files` (FR-005, SC-002)
- [X] T010 README section "Editors", MT-EDIT-001 in `tests/MANUAL_TESTS.md`, `docs/architecture` page for editors

## Dependencies

T001 and T002 before T003 and T007; T006 before T007; merged into `dev` after v0.1.0 is merged into `main`.
