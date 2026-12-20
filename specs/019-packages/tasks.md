# Tasks: Packages

**Input**: `specs/019-packages/spec.md`, `plan.md`, `research.md`, `data-model.md`, `contracts/`

The book changes first in every phase (ADR-0004). Then the cases are written, and seen failing on `dev`, before the code that makes them pass. An existing case is never changed to make it pass. At the end of every phase:

- `cargo test` (with the sanitizers), `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` pass.
- `python docs/tools/check_grammar.py` and `python docs/tools/extract_cases.py --check` pass.
- The milestone's pull request carries the `bench/run.py` table against `dev`.

## Phase 1: Setup

- [x] T001 `tests/suite.rs` and `tests/README.md`: a case may be a folder with `grizzly.toml`, built as a package, with sibling folders as its dependencies (`tests/etapa-5/<kind>/<case>/<pkg>/`); the package built is the one whose entry starts with the directives; `expect-error` takes a file, as `E0306 @ grizzly.toml:4`
- [x] T002 [P] `src/sha256.rs`: SHA-256 with unit tests from the FIPS 180-4 vectors (R5, FR-014)

## Phase 2: The project file and `src/` (US1, P1, M1, FEAT-024)

- [x] T003 [US1] `docs/src/ch14-modulos.md` and `docs/src/ch34-comando.md`: the fields of this release, the later fields refused with their release, `build/`; `docs/src/ap-c-erros.md`: `E0306`. Translations in `docs/po/`
- [x] T004 [P] [US1] `src/project.rs`: the TOML subset with positions (R1); unit tests for every form the book writes and the line of each malformed one (FR-014)
- [x] T005 [P] [US1] `tests/etapa-5/`: a program and a library with `src/`, a nested module `util.text` named `src/util/text.grz` in a message; `fail`: an unknown field, `[build] targets`, a missing `version`, a `version` that is not `X.Y.Z` (`E0306`, one diagnostic each)
- [x] T006 [US1] `src/project.rs`: `[package]`, `[dependencies]`, `[mirror]`, the refused later fields (FR-001)
- [x] T007 [US1] `src/modules.rs`: `load` takes a `Package` with its `src` folder; paths in messages from the package root (FR-002, FR-013)
- [x] T008 [US1] `src/driver.rs`: find the package from the folder given or the current folder upward; `build/` for a package's output; `run` of a library says it has no `main` (FR-010)
- [x] T009 [US1] `src/driver.rs`: `grizzly new` with `--lib` and `--container`, `git init` only outside a repository; a test that runs `new`, then `run`, `test` and `build` in the new folder (FR-003)

## Phase 3: Folder dependencies (US2, P1, M2, FEAT-024)

- [x] T010 [US2] `docs/src/ch14-modulos.md`: the search order, `import ansi;` as the dependency's `lib.grz`, the errors of a dependency; `docs/src/ap-c-erros.md`: `E0307`. Translations in `docs/po/`
- [x] T011 [P] [US2] `tests/etapa-5/`: the `probe` of Chapter 13 with `ansi` of Chapter 14 (SC-001); the package's own module winning over a dependency; `fail`: a private item of `ansi` (`E0302`), a missing folder, no `lib.grz`, a program as a dependency, a cycle, a dependency named `std` (`E0307`)
- [x] T012 [US2] `src/deps.rs`: resolve folder dependencies into a `Package` graph; cycles; the C names of a dependency prefixed by its package (R2)
- [x] T013 [US2] `src/modules.rs`: look a path up in the package, then the dependencies, then `std` (FR-004)
- [x] T014 [US2] `src/project.rs` and `src/driver.rs`: `grizzly add --path` and `grizzly remove`, editing only the entry's lines; tests that compare the file before and after (FR-005)
- [x] T015 [US2] `src/deps.rs`: the lock for folder dependencies, with their source and version, written on the first build and when they change (R5, FR-006)
- [x] T015a [US2] `import ... as` (Chapter 14, Appendix E), in `src/parser.rs`; distinct C names for items of modules whose prefixes meet (R2b); cases in `tests/etapa-5/`

## Phase 4: Git dependencies and the lock (US3, US4, P2, M3, FEAT-024, FEAT-025)

- [x] T016 [US3] `docs/src/ch14-modulos.md`: the version rule, the lock check, the mirror, `vendor`; `docs/src/ch34-comando.md`: `add --git`, `update`, `vendor`; `docs/src/ap-c-erros.md`: `E0308`, `E0309`. Translations in `docs/po/` (FR-012)
- [x] T017 [P] [US3] `src/deps.rs`: the version rule (R4) with unit tests, `0.x` included
- [x] T018 [P] [US3] `tests/packages.rs`: an integration test that makes local Git repositories with tags and builds through `file://` URLs: the newest accepted tag, the lock kept after a new tag, `update`, two incompatible requirements (`E0308`), a changed hash (`E0309`), no `git` on the `PATH` (`E0307`), the mirror used when the original is gone and refused when its hash differs
- [x] T019 [US3] `src/deps.rs`: Git through the installed `git`, argument lists only, into `$GRIZZLY_HOME/cache` (R3, FR-007)
- [x] T020 [US3] `src/deps.rs` and `src/driver.rs`: the lock for Git dependencies, `grizzly add --git`, `grizzly update` (FR-005, FR-006)
- [x] T021 [US3] `src/deps.rs`: `[mirror]` (FR-008)
- [x] T022 [US4] `src/driver.rs` and `src/deps.rs`: `grizzly vendor`; a build with `vendor/` checks each copy against the lock and needs no `git`; a dependency missing from `vendor/` asks for `grizzly vendor` again; cases in `tests/packages.rs` with `git` hidden (FR-009, SC-004)

## Phase 5: Incremental and parallel builds (US5, P3, M4, FEAT-030)

- [x] T023 [US5] Measure the front end against the C compiler before choosing what to save (R7: 3 ms against 425 ms); the facts that cross modules stay in the whole-program check, so none goes into the summary
- [x] T024 [US5] `docs/src/ch14-modulos.md` and `docs/src/ch34-comando.md`: what a change recompiles, only where the book does not say it yet. Translations in `docs/po/`
- [x] T025 [P] [US5] `tests/packages.rs`: a package of 10 modules; an unchanged second build checks and compiles nothing; a body change checks and compiles one module; a public signature change reaches its importers; another compiler version or profile ignores the summaries; the executable runs like a clean build's (SC-003)
- [x] T026 [US5] `src/cache.rs`: the fingerprint, the interface text, its hash, the summary file with `format`, `compiler`, `profile`, `source`, `imports`, `interface` and `changes`; written so a concurrent build never reads half a file (R7, FR-011)
- [x] T027 [US5] `src/emit.rs` already writes one C file per module and one shared header: kept as it is, so the C of a program does not change
- [x] T028 [US5] `src/driver.rs`: nothing to do when the fingerprint matches; compile the changed C files in parallel with `std::thread::scope`; link only when an object changed; threads of the standard library only (FR-014). Skipping the check of unchanged modules moves to IMP-052 (R7)

## Phase 6: Docs and installers (M5)

- [ ] T029 `docs/adr/0031-packages.md` (the TOML subset, Git through the installed `git`, one version per package, the lock with content hashes) and `docs/adr/0032-incremental-builds.md` (interface summaries, per-module work, the facts of stage 6)
- [ ] T030 [P] `docs/architecture/compiler.md` (the package before the pipeline, the cache around it), `docs/architecture/distribution.md` (the Git cache, `GRIZZLY_HOME`), `tests/architecture.rs` (the new modules and their place), edited in place
- [ ] T031 [P] `README.md`: a "Packages" section with `grizzly new` and a dependency
- [ ] T032 [P] `installer/test/` and `tests/MANUAL_TESTS.md`: `grizzly new` and a package build after installing, run by the `installer` and Candidate workflows on the three systems
- [ ] T033 `constitution generate`, then `constitution check`; the generated `.specify/memory/constitution.md` committed

## Phase 7: Close

- [ ] T034 `architecture-docs build_index`, `architecture-docs check_docs`, `user-docs check_readme`, `software-design check_design`, `quality-assurance manual_tests validate`: zero errors
- [ ] T035 IMP-006 back to `open` in the backlog for v0.6.0 (moved on approval, 2026-12-20); `backlog close FEAT-024 FEAT-025 FEAT-030` with the pull requests, on merge; the plan's milestones checked

## Dependencies

Phase 1 before all. Phase 2 before 3, 3 before 4. Phase 5 needs Phase 2 only and may follow Phase 3. Phase 6 after the code it documents. `[P]` tasks touch different files and may run together.
