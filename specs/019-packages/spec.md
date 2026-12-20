# Feature Specification: Packages

**Feature Branch**: `feat/019-packages`

**Created**: 2026-12-20

**Status**: Approved

**Input**: The second of the four plans of stage 5 of the roadmap (`specs/roteiro.md`), release v0.5.0, in the order the owner chose on 2026-12-20: packages as Chapter 14 and Chapter 34 of the book describe them. FEAT-024 (`grizzly.toml`, dependencies and `grizzly.lock`), FEAT-025 (`grizzly vendor`), FEAT-030 (incremental builds from module interfaces) and IMP-006 (module interfaces carry pool sets and stored `fn` types). The stage's program that must run is "the Chapter 13 program as a package": the `probe` of Chapter 13 with a project file, its code in `src/` and a dependency, as Chapter 14 shows it. The book in `docs/src/` stays the source of truth (ADR-0004); where the book does not say enough for a program to be written, the rule is written in the book first.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| A folder with `main.grz` is a program; `grizzly run probe` | Ch. 13 | Works |
| `grizzly.toml` with `[package]` (`name`, `version`) at the root of a package | Ch. 14, 34 | Not read |
| With a project file, the modules live in `src/`, and paths of `import` and of messages count from there | Ch. 14 | No |
| A library has `lib.grz` and is used by other packages | Ch. 14 | No |
| `grizzly new name`, `--lib`, `--container`: the folder, `.git`, `.gitignore`, `README.md`, `grizzly.toml`, `grizzly.lock`, `src/main.grz`, `tests/example.grz` | Ch. 14, 34 | No |
| `[dependencies]` from a `path` or a `git` repository with a `version` | Ch. 14, 34 | No |
| `grizzly add`, `remove`, `update`, `vendor` | Ch. 14, 34 | No |
| `grizzly.lock` with the exact versions; every build uses them | Ch. 14 | No |
| `[mirror]` with a `url`; what comes from it is checked against the lock | Ch. 14, 34 | No |
| Only `pub` items of a dependency are visible; the path of `import` is looked up in the package, then the dependencies, then `std` | Ch. 14 | Only the package and `std` |
| `build/` at the root of the package holds what the build makes | Ch. 34 | The executable goes beside the file |
| A field of the project file that the command does not know is an error | Ch. 34 | No |
| A summary of each module's public interface; a change inside a function recompiles only its module; modules compiled in parallel | Ch. 14, 34 | Every build is whole and sequential |
| A module's interface records the pools each public function changes and the `fn` types it stores (IMP-006) | Risk prototype, change 5 | Pools and `fn` types arrive in stage 6 |

## Clarifications

### Session 2026-12-20

- Q: How is stage 5 split? → A: Four plans in sequence; this is the second (owner, 2026-12-20).
- Q: How does the command fetch a `git` dependency, given the compiler has no third-party dependencies (ADR-0002)? → A (owner, 2026-12-20): with the `git` installed on the machine, into a cache in the user's folder; a missing `git` is an error that says so. The compiler never speaks HTTPS itself.
- Q: Which versions does `version = "1.2"` accept, and how many versions of one package can a build have? → A (owner, 2026-12-20): the tags `v1.2.0` and later with the same major version (the book's "any 1.x from 1.2"); the newest that fits is chosen; one version of each package per build, and two requirements no single version meets are an error.
- Q: What does the lock record, and how is content checked? → A (owner, 2026-12-20): per dependency, its source, the exact version and commit, and a SHA-256 of its files, computed by the compiler; a vendored copy or a mirror's copy whose hash differs is refused.
- Q: Which fields of the project file come in this plan? → A (owner, 2026-12-20): `[package]` (`name`, `version`, `description`, `license`, `repository`), `[dependencies]` (`path`, `git`, `version`) and `[mirror]`. The fields whose features belong to later stages (`[build]`, `[options]`, `options` of a dependency, `unsafe`, `forbid`; `publish`) are known to the command and refused with a message that names the release that brings them.
- Q: What happens to IMP-006 before pools and `fn` types exist? → A (owner, 2026-12-20): the interface summary of FEAT-030 is built with a version number and room for those two facts, and IMP-006 moves to v0.6.0, where pools and `fn` types arrive and fill it.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A package with a project file (Priority: P1)

A programmer runs `grizzly new ranger` and gets a folder that compiles, runs and tests at once, ready to be kept in Git. With `--lib` they get a library. The code lives in `src/`, the project file at the root, and the build writes into `build/`.

**Why this priority**: every other story needs the project file and the `src` folder.

**Independent Test**: `grizzly new` in an empty folder, then `grizzly run`, `grizzly test` and `grizzly build` in it, all with exit code 0; the layout is the book's, line by line.

**Acceptance Scenarios**:

1. **Given** an empty folder, **When** `grizzly new ranger` runs, **Then** `ranger/` holds `.git/`, `.gitignore`, `README.md`, `grizzly.toml`, `grizzly.lock`, `src/main.grz` and `tests/example.grz`, and `grizzly run ranger` prints the first program's line.
2. **Given** a folder already inside a Git repository, **When** `grizzly new` runs in it, **Then** no new repository is created.
3. **Given** `--lib`, **Then** `src/lib.grz` replaces `src/main.grz`, `grizzly build` checks it and `grizzly run` says a library has no `main`.
4. **Given** `--container`, **Then** `.devcontainer/Dockerfile` and `.devcontainer/devcontainer.json` are added, and the image they describe installs `grizzly` with the project's installer.
5. **Given** a package with `src/util/text.grz`, **When** it is imported, **Then** it is the module `util.text`, and a message about it names `src/util/text.grz`.
6. **Given** a field the command does not know, or a later stage's field such as `[build] targets`, **When** any command runs, **Then** an error with the file, the line and the field; for a later field, the release that brings it.
7. **Given** a folder without `grizzly.toml`, **Then** it still works as in Chapter 13, with the modules directly in it.

---

### User Story 2 - A dependency from a folder (Priority: P1)

A programmer keeps the `ansi` library beside `probe` and declares it with `grizzly add ansi --path ../ansi`. `probe` imports `ansi.color` and sees only what is `pub`.

**Why this priority**: it is the program of the stage (Chapter 13's `probe` as a package, Chapter 14's `ansi`), and it needs no network.

**Independent Test**: a suite case with two packages: `probe` builds and runs with `ansi`, and a use of a private item of `ansi` stops with `E0302`.

**Acceptance Scenarios**:

1. **Given** `grizzly add ansi --path ../ansi`, **Then** `[dependencies]` gains `ansi = { path = "../ansi" }` and the lock records it.
2. **Given** `import ansi.color;`, **When** `probe` builds, **Then** `color.red("atenção")` calls the function of `ansi/src/color.grz`.
3. **Given** a module of `probe` and a dependency with the same first name, **Then** the package's own module wins, as Chapter 14 orders the search.
4. **Given** `grizzly remove ansi`, **Then** the entry leaves the project file and the lock, and a build that still imports it stops with `E0301`.
5. **Given** a dependency whose folder has no `lib.grz`, or that is a program, **Then** an error that names it.
6. **Given** two packages that depend on each other, **Then** an error that names the cycle.

---

### User Story 3 - A dependency from Git, locked (Priority: P2)

A programmer adds `crc = { git = "https://example.com/crc.git", version = "2.1" }`. The first build fetches it, chooses the newest `2.x` tag from `v2.1.0` and writes the exact version, commit and hash to the lock. Every later build, on any machine, uses the same version until `grizzly update`.

**Why this priority**: it is what makes a build reproducible, but it needs Git and the network, so it comes after folders.

**Independent Test**: suite and unit cases with local Git repositories (a `file://` URL), with tags; no network.

**Acceptance Scenarios**:

1. **Given** tags `v2.0.0`, `v2.1.0`, `v2.3.1` and `v3.0.0`, **When** the first build runs with `version = "2.1"`, **Then** `v2.3.1` is used and locked.
2. **Given** a lock, **When** a tag `v2.4.0` is added, **Then** the build still uses `v2.3.1`; after `grizzly update` it uses `v2.4.0`.
3. **Given** two dependencies that require `crc` `1.x` and `2.x`, **Then** an error naming both requirements.
4. **Given** a lock whose hash does not match the fetched content, **Then** the build stops and names the dependency.
5. **Given** no `git` on the `PATH`, **Then** an error that says `git` is needed for `git` dependencies; folder dependencies still work.
6. **Given** `[mirror] url`, **When** the original repository is not reachable, **Then** the content comes from the mirror and is accepted only if its hash matches the lock.

---

### User Story 4 - Building without the network (Priority: P2)

A programmer runs `grizzly vendor`. The code of every dependency is copied into `vendor/`, and from then on the build needs no network and no Git.

**Why this priority**: the book's protection against a repository going away.

**Independent Test**: after `grizzly vendor`, the build succeeds with `git` removed from the `PATH` and the cache empty.

**Acceptance Scenarios**:

1. **Given** `grizzly vendor`, **Then** `vendor/<name>/` holds each dependency at its locked version.
2. **Given** a `vendor/` folder, **When** the build runs, **Then** it uses `vendor/` and checks each copy against the lock; a file changed by hand stops the build with its name.
3. **Given** a dependency added after vendoring, **When** the build runs, **Then** an error that asks for `grizzly vendor` again.

---

### User Story 5 - A change inside a function recompiles one module (Priority: P3)

A programmer changes the body of a function in one module of a large package. The next `grizzly build` checks and compiles only that module; the modules that import it are not touched. A change to a public signature recompiles its dependents. Modules are checked and compiled in parallel.

**Why this priority**: Chapter 14 and Chapter 34 promise it, and the tools of the next plan (`--watch`, the language server) need it, but nothing is wrong without it.

**Independent Test**: a test that builds a package of several modules, changes one body, builds again, and reads from the build folder which modules were checked and compiled again; the executable is the same as a clean build's.

**Acceptance Scenarios**:

1. **Given** a built package, **When** nothing changes, **Then** the second build checks and compiles nothing and the executable is not linked again.
2. **Given** a change inside a function body, **Then** only its module is checked and compiled again, and the result runs like a clean build.
3. **Given** a change to a public signature, a public struct or a public constant, **Then** the module and every module that imports it are checked and compiled again.
4. **Given** a different compiler version, or a release build after a development one, **Then** the stored summaries are not used.
5. **Given** a summary in the build folder, **Then** it has a format version and two empty sets, the pools each public function changes and the `fn` types the module stores, which stage 6 fills (IMP-006).

### Edge Cases

- A `version` field that is not three numbers in `[package]`: an error at its line.
- A `path` that does not exist, or that points at the package itself.
- A dependency named `std`, or a name that is not a valid module name: refused.
- `import ansi;` when `ansi` is a dependency: the dependency's `lib.grz` as a module, as Chapter 14 shows for a module imported by its last name.
- A Git tag that is not `vX.Y.Z`: ignored for version selection.
- A lock edited by hand into an invalid state: an error that names the line, never a silent rewrite.
- `grizzly add` of a name already present: replaces the entry, as editing by hand would.
- Two builds of the same package at the same time: the build folder is written so that one never reads half of the other's summary.
- Windows paths in `path = "..\\ansi"` and `path = "../ansi"`: both accepted.
- A program of one file (`grizzly run hello-world.grz`): unchanged, its executable beside the file, as Chapter 34 says.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The command MUST read `grizzly.toml` at the root of a package: `[package]` with `name` and `version` required and `description`, `license`, `repository` optional; `[dependencies]` with `path`, or `git` with `version`; `[mirror]` with `url`. Any other field is an error at its line; a field of a later stage names the release that brings it.
- **FR-002**: With a project file, the modules MUST be read from `src/`, `main.grz` for a program and `lib.grz` for a library, and every path in a message MUST be the file's path under the package (`src/util/text.grz`, after the folder the command was given, as before packages).
- **FR-003**: `grizzly new <name>` MUST create the layout of Chapter 14 (with `--lib` and `--container`), a first program that runs and a first test that passes, and a Git repository unless the folder is already inside one.
- **FR-004**: `import a.b` MUST be looked up in the package, then in the dependencies by their declared name, then in `std`; only `pub` items of a dependency are visible (`E0302`), as between modules.
- **FR-005**: `grizzly add <name> --path <p>` and `--git <url> [--version <v>]`, and `grizzly remove <name>`, MUST edit `[dependencies]` keeping the rest of the file as written, and update the lock.
- **FR-006**: The first build with a new dependency MUST write `grizzly.lock`, with, for each dependency, its source and version, and for Git also its commit and a SHA-256 of its files; every later build MUST use exactly what the lock records for Git, and only `grizzly update` changes it. A folder dependency is used as it is in its folder.
- **FR-007**: A `git` dependency MUST be fetched with the `git` on the `PATH` into a cache in the user's folder, choosing the newest tag `vX.Y.Z` with the requested major version and at least the requested minor; incompatible requirements are an error.
- **FR-008**: `[mirror] url` MUST be tried when the original source fails, and its content MUST be accepted only when its hash matches the lock.
- **FR-009**: `grizzly vendor` MUST copy every dependency at its locked version into `vendor/`; a build with `vendor/` MUST use it, check it against the lock, and need neither the network nor `git`.
- **FR-010**: The build of a package MUST write into `build/` at the package root; the `.gitignore` of `grizzly new` ignores it.
- **FR-011**: The build MUST store a summary of each module's public interface, with a format version and room for the pools each public function changes and the `fn` types the module stores; it MUST check and compile again only the modules whose source or whose imported interfaces changed, and do the per-module work in parallel.
- **FR-012**: The errors of the project file, the lock and dependencies MUST have codes listed in Appendix C, and the book MUST state the rules this plan decides where Chapter 14 does not yet (the version rule, the lock check, the errors).
- **FR-013**: A folder without a project file and a program of one file MUST behave exactly as today.
- **FR-014**: The compiler MUST stay a single crate with no third-party dependencies and no `unsafe` (ADR-0002): the TOML subset, SHA-256 and the parallel work are written in the crate.

### Key Entities

- **Package**: a folder with a project file; a program (`src/main.grz`) or a library (`src/lib.grz`); a name and a version.
- **Dependency**: a name used in `import`, and a source: a folder, or a Git repository with a version requirement.
- **Lock entry**: a dependency's resolved source, version, commit and content hash.
- **Module interface summary**: per module, the public items with their signatures, a hash of them, the format version, and the two sets of IMP-006.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The `probe` of Chapter 13 with the project file and the `ansi` dependency of Chapter 14 builds and runs as the book shows, as a case of the stage 5 suite.
- **SC-002**: Every example of Chapter 14 and of the project-file sections of Chapter 34 that the book shows as a program or a transcript is a passing case.
- **SC-003**: A second `grizzly build` of an unchanged package of 10 modules does no checking and no C compilation; after a change in one function body it checks and compiles one module.
- **SC-004**: With `vendor/`, a build succeeds with no network and no `git`.
- **SC-005**: The full suite passes on Linux, macOS and Windows in CI, and `bench/run.py` shows no program slower than on `dev`.

## Assumptions

- Chapter 13's folder without a project file stays valid, as Chapter 14 says.
- `grizzly publish` (Chapter 33) belongs to stage 9; this plan only makes the `version` of `[package]` required and checked.
- The `tests/` folder of a package is read by `grizzly test` in plan 4 of this stage (integration tests); here `grizzly new` only creates it with a test that `grizzly test` already runs.
- The Dockerfile of `--container` installs the released `grizzly` with `install.sh`; its image is not built in CI in this plan.
- The cache for Git dependencies lives in the user's folder (`~/.grizzly/cache`, `%LOCALAPPDATA%\grizzly\cache` on Windows), and a `GRIZZLY_HOME` variable moves it.
