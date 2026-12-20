# Implementation Plan: Packages

**Branch**: `feat/019-packages` | **Date**: 2026-12-20 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/019-packages/spec.md`

## Summary

The second of the four plans of stage 5. A folder with `grizzly.toml` becomes a package: its code in `src/`, its build in `build/`, its dependencies from a folder or a Git repository, locked in `grizzly.lock` and copied by `grizzly vendor`. `grizzly new`, `add`, `remove` and `update` manage it. The build keeps a summary of each module's public interface and compiles again only what a change reaches, in parallel. The stage's program, the `probe` of Chapter 13 as a package with Chapter 14's `ansi`, runs as the book shows.

- **Project file** (R1): a TOML subset read by a new module `project`, with the line of every error.
- **Packages in the loader** (R2): `modules::load` takes a package root, its `src/` and its resolved dependencies, and looks a path up in the package, then the dependencies, then `std`.
- **Dependencies and the lock** (R3, R4, R5): a new module `deps` resolves folders and Git repositories (with the installed `git`), chooses versions, hashes content with a SHA-256 written in the crate, and reads and writes the lock, the mirror and `vendor/`.
- **Commands** (R6): `new`, `add`, `remove`, `update`, `vendor` in the driver.
- **Incremental and parallel builds** (R7): a new module `cache` stores per-module interface summaries and C in `build/`; `check` and `emit` run per module on threads of the standard library.
- **Book** (R8): Chapter 14 and Chapter 34 state the version rule, the lock check and the new codes; Appendix C lists them.

## Technical Context

**Language/Version**: Rust, stable, edition of the crate (ADR-0002); the generated code is C11

**Primary Dependencies**: none in the crate; the `git` installed on the machine for `git` dependencies only

**Storage**: files: `grizzly.toml`, `grizzly.lock`, `vendor/`, `build/` in the package; the Git cache in the user's folder

**Testing**: `cargo test`: the acceptance suite with a new kind of case, a package folder with `grizzly.toml` (and its sibling dependencies), in `tests/etapa-5/`; unit tests of the TOML subset, the version rule, SHA-256 (the test vectors of FIPS 180-4), the lock and the interface summary; an integration test that builds local Git repositories through `file://` URLs. The install tests of the `installer` workflow gain `grizzly new` and a package build on the three systems.

**Target Platform**: Linux, macOS and Windows (ADR-0005)

**Project Type**: compiler (command-line tool)

**Performance Goals**: an unchanged second build of a 10-module package does no checking and no C compilation; one changed body checks and compiles one module; a clean build of the suite's programs no slower than today; generated C unchanged for a program without a project file.

**Constraints**: one crate, no third-party dependencies, no `unsafe`; tests check code and line, never text; the book first.

**Scale/Scope**: three new modules (`project`, `deps`, `cache`), changes in `modules` and `driver`, the SHA-256 and TOML subset in the crate; about 40 acceptance cases; Chapters 14 and 34 and Appendix C of the book.

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | Each new module has one job: `project` reads and writes the project file, `deps` resolves and locks dependencies, `cache` stores and compares interface summaries. The loader receives a resolved package and does not fetch anything. |
| II. Simplicity First | A TOML subset of what the book writes (tables, strings, numbers, booleans, inline tables), not all of TOML. Git through the installed `git`, not a protocol of our own. One version per package, no feature unification. |
| III. Architecture Style: pipeline | `project` and `deps` run before the pipeline and give it a package; `cache` sits around `check` and `emit` and never inside a phase. `tests/architecture.rs` gets the three modules and their place. |
| IV. Development Cycle | Each command and rule starts with a failing case; the book's examples become cases; bugs found go to the backlog with a case. |
| Product requirements (TECH_SPEC) | No network in the compiler; builds reproducible from the lock; Linux, macOS and Windows from the first build. |
| Architecture decisions | Follows ADR-0001 to ADR-0030. Adds ADR-0031 (packages: the project file subset, dependencies through the installed `git`, one version per package and the lock with content hashes) and ADR-0032 (incremental builds from interface summaries, per module and in parallel, with room for the facts of stage 6). |

Re-checked after the design: no violation.

## Project Structure

### Documentation (this feature)

```text
specs/019-packages/
├── plan.md
├── research.md
├── data-model.md          # the project file, the lock, the interface summary
├── contracts/
│   ├── commands.md        # new, add, remove, update, vendor, the build folder
│   └── diagnostics.md     # the new codes and where they point
├── quickstart.md
├── spec.md
└── tasks.md
```

### Source Code (repository root)

```text
src/toml.rs           # the TOML subset, with the place of every value
src/project.rs        # grizzly.toml: [package], [dependencies], [mirror]; editing an entry
src/deps.rs           # folders, Git, versions, SHA-256, grizzly.lock, mirror, vendor/
src/cache.rs          # interface summaries and per-module C in build/
src/modules.rs        # load a package: src/, dependencies, the search order
src/manage.rs         # new, add, remove, update, vendor
src/driver.rs         # the package of a folder; build/ for a package; parallel work
tests/suite.rs        # package cases
tests/etapa-5/package/  # one folder per case, with its sibling packages
tests/architecture.rs
docs/src/ch14-modulos.md, docs/src/ch34-comando.md, docs/src/ap-c-erros.md, docs/po/*.po
docs/adr/0031-*.md, docs/adr/0032-*.md
docs/architecture/compiler.md, docs/architecture/distribution.md
installer/test/      # grizzly new and a package build after installation
```

**Structure Decision**: the existing single crate; a new phase, packages (`toml`, `project`, `deps`), between the foundation and reading in `tests/architecture.rs`; `cache` around the pipeline; `manage` with the driver.

## Complexity Tracking

No violation to justify.

## Dev Cycle Protocol

### Backlog items and release

FEAT-024, FEAT-025 and FEAT-030, release v0.5.0 "Packages and tools". IMP-006 moves to v0.6.0 with the owner's agreement (spec, clarification 5): this plan builds the summary that carries its facts, and stage 6 fills it.

### Tests (quality-assurance)

- Acceptance: package cases for every scenario of the spec; the `probe` of Chapter 13 with `ansi` as the stage's program; the book's package examples extracted where they are programs.
- Unit: the TOML subset (every form the book writes, and the error line of each malformed one), the version rule, SHA-256 against the FIPS 180-4 vectors, the lock round trip, the interface summary and its hash.
- Integration: Git dependencies from local repositories made by the test (`git init`, tags, `file://`), the mirror as a second local repository, `vendor/` with `git` hidden from the `PATH`; incremental builds that count the modules compiled.
- Manual tests: `tests/MANUAL_TESTS.md` gains a test for `grizzly new` and a package build after installing the candidate, on the three systems, run by the Candidate workflow (ADR-0030).
- Acceptance criteria: the spec's success criteria.

### Documentation (architecture-docs, user-docs)

- `docs/architecture/compiler.md`: the package before the pipeline and the cache around it; `docs/architecture/distribution.md`: the Git cache and `GRIZZLY_HOME`.
- ADR-0031 and ADR-0032.
- README: a "Packages" section with `grizzly new` and a dependency, in English.
- The book: Chapter 14 (the version rule, the lock check, `vendor`), Chapter 34 (the fields of this release and the errors), Appendix C (the new codes); translations.

### CI, release and observability (devops-release)

- `ci.yml`: the package cases run on the three systems with the rest of the suite; the Git integration test needs `git`, which the hosted runners have.
- The `installer` workflow and the Candidate workflow run `grizzly new` and a package build.
- Version impact: minor, inside v0.5.0. Observability: every error of the project file, the lock and dependencies has a code and the file and line it points at.

### Security, migration and rollback

- Content of dependencies is checked against the lock's SHA-256; a mirror is never trusted.
- `git` is called with arguments only, never through a shell, and with the URL as written in the project file.
- No migration: folders without a project file and single files work as before. Rollback is reverting the merge.

## Milestones

1. **Project file and `src/`**: the TOML subset, `[package]`, `src/`, `build/`, libraries, `grizzly new`.
2. **Folder dependencies**: the search order, `add` and `remove` with `--path`, the lock for folders, the `probe` with `ansi`.
3. **Git dependencies and the lock**: Git, versions, hashes, `update`, the mirror, `vendor`.
4. **Incremental and parallel builds**: interface summaries, per-module work, threads.
5. **Docs and installers**: ADR-0031 and ADR-0032, the architecture pages, the README, the install and Candidate tests (the book changes first inside each milestone).
