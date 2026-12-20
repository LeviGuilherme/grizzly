# Research: Packages

## R1. The project file: a TOML subset in the crate

- **Decision**: a reader of the TOML forms the book writes, in `src/toml.rs`, with the meaning of the fields in `src/project.rs`: `[table]` headers, `key = value` with bare and quoted keys, basic strings with the escapes `\\ \" \n \t \u`, integers, booleans, arrays of strings and inline tables `{ k = v, ... }`, and `#` comments. Every value keeps the line and column where it was written. Anything else (dates, multi-line strings, arrays of tables, dotted keys) is an error `E0306` at its line.
- **Rationale**: ADR-0002 forbids a TOML crate. The book's project files use only these forms (Chapters 14, 30, 32, 34), and a small reader gives better positions for errors than a general one.
- **Alternatives**: full TOML 1.0 (a large reader for forms no project file needs); a format of our own (the book already promises TOML).
- **Editing**: `add` and `remove` rewrite only the lines of the entry they touch, so comments and the order of the file stay as written.

## R2. Packages in the loader

- **Decision**: `modules::load` receives a `Package`: its root, its source folder (`src/` with a project file, the folder itself without one) and a map from dependency name to the resolved root of each dependency. A path `a.b.c` is looked up in the package, then in the dependency named `a` (`a.b.c` → `<dep>/src/b/c.grz`, `a` alone → `<dep>/src/lib.grz`), then in `std`. Each loaded module carries the package it belongs to; visibility is unchanged, so only `pub` items of a dependency are visible, as between modules today.
- **Rationale**: the loader stays a phase that reads files and never fetches; resolution happens before it.
- **Module names in C**: the package name prefixes the C names of a dependency's items, so two packages may have modules with the same name.

## R3. Git through the installed `git`

- **Decision**: `src/git.rs` calls `git` with `std::process::Command` and argument lists only (never a shell), with `GIT_TERMINAL_PROMPT=0` and `core.autocrlf=false`: `git init --bare` and `git fetch --tags <url>` into a bare copy per URL, `git for-each-ref refs/tags` for the versions (an annotated tag is followed to its commit), and `git checkout <commit> -- .` with a temporary index into a folder beside the destination, renamed into place, so a build never sees half of the files. The cache is `$GRIZZLY_HOME/cache` (default `~/.grizzly/cache`, `%LOCALAPPDATA%\grizzly\cache` on Windows): `git/<hash of the URL>` for the bare copies and `src/<name>-<version>-<commit>` for the files. A locked version already in the cache needs no `git` at all.
- **Mirror**: `[mirror] url` keeps a dependency at `<url>/<name>.git`; it is fetched only when the repository itself fails, and only for a version the lock records, whose commit and hash it must match (`E0309`); a new version is always chosen from the repository itself.
- **Rationale**: ADR-0002; Git already handles HTTPS, SSH, proxies and credentials the way the user configured them. A missing `git` is `E0307` with the dependency's line.
- **Alternatives**: an HTTP client in the crate (TLS without dependencies is not reasonable); tarball downloads (needs HTTP too).

## R4. Versions

- **Decision**: a requirement `"X.Y"` or `"X.Y.Z"` accepts the tags `vA.B.C` with `A == X` and `(B, C) >= (Y, Z)`; for `X == 0`, `B == Y` as well (a minor version is the breaking one before 1.0). The newest accepted tag is chosen. One version per package name per build; when two requirements accept no common version, `E0308` names both lines. Tags that are not `vX.Y.Z` are ignored.
- **Rationale**: the book says "any 1.x from 1.2"; this is the usual caret rule, small and predictable.

## R5. The lock and content hashes

- **Decision**: `grizzly.lock` is written by the command in the same TOML subset, one table per dependency, sorted by name: `[lock.<name>]` with `source` (`path:...` or `git:<url>`), `version`, `commit` (Git only) and `hash = "sha256:<hex>"`. The hash is a SHA-256 of the package's files under its root, except `build/`, `vendor/` and `.git/`, in byte order of their relative paths with `/`, each as `path\0length\0content`. SHA-256 is written in the crate and tested against the FIPS 180-4 vectors. A hash that differs, from the cache, a mirror or `vendor/`, is `E0309` with the dependency's name.
- **Rationale**: reproducible builds and a mirror that is never trusted. A folder dependency is the code being worked on: its entry records only its source and version, with no hash and no commit, so changing it never rewrites the lock or stops the build.
- **Line endings**: files are hashed as bytes; `git` is called with `core.autocrlf=false` so Windows and Linux see the same bytes.

## R2b. Names inside a build (found while building milestone 2)

- **Decision**: a module is known by its package and its path in the package, so `util` of the program and `util` of a dependency are two modules. A dependency's modules are named `<package>.<path>` in messages and tests, and their C names start with `<package>_`. The name in `[dependencies]` must be the name the package gives itself, and a build has one package of each name (`E0307`), which keeps those names apart. When two items would still get the same C name (`extra_who` of `tools` and `who` of `tools.extra`, a case that existed before packages), the module with the longer prefix takes another one.
- **`import ... as`**: Chapter 14 writes `import util.text as words;` and the grammar of Appendix E has it, but the compiler did not read it; packages make two modules with the same last name common, so it comes in this plan.
- **Tests of dependencies**: `grizzly test` runs the tests of the package being built only.

## R6. Commands

- **Decision**: `new`, `add`, `remove`, `update` and `vendor` join the commands, in `src/manage.rs`; `build`, `run`, `check`, `test` and `emit-c` without a folder find the package in the current folder or the nearest one above with a project file. `new` writes the files from templates in the crate (the first program, the first test, `.gitignore` with `build/`), and runs `git init` only when `git` exists and the folder is not inside a repository (`git rev-parse --is-inside-work-tree`). The build of a package writes `build/<name>` (and `build/<name>.exe` on Windows).
- **Rationale**: Chapter 14 and Chapter 34 describe them; the driver already dispatches by command name.

## R7. Incremental and parallel builds

- **Measured first**: on a package of 11 modules, the whole front end (reading, signatures, bodies, ownership, proofs and emission) takes 3 ms; compiling and linking the C takes 425 ms. The C compiler is 99% of a build, so the build saves its work there.
- **Decision**: a package's program builds into `build/<name>` through `build/cache/<profile>/`, with three pieces:
  - a **fingerprint**: a SHA-256 of the compiler version, the profile, `GRIZZLY_CFLAGS`, `CC`, the project files, the locks and every file of every package's `src`. When it matches the last build's and the executable is there, the build does nothing: no checking, no C, no link.
  - one **object per module**: each module's C (the compiler already writes one C file per module, with one shared header) is compiled on its own, `clang -c`, as many at a time as the machine has threads (`std::thread::scope`), and again only when the key of its object changes: the hash of the compiler, the flags, the headers and the module's C. A change inside a function body changes the C of its module only, so one object is compiled again and the program is linked; a change to a public signature changes the shared header, so every module is compiled again. The release build stays one unit that includes every module, so the C compiler can inline across them, kept while its C is the same.
  - a **summary** per module, `summaries/<module>.sum`: the format version, the compiler version, the profile, the hash of the source, the hash of the interface (the module's tokens without the bodies of functions that are not generic, so spaces, comments and bodies do not change it), the imported modules with their interface hashes, and `changes`, the pools each public function changes, empty until stage 6 fills it (IMP-006). The set of stored `fn` types first planned here is gone: the owner's decision of 2026-12-20 on calls through `fn` (an attribute `@changes(...)` beside `@pure`, ADJ-002 rewritten) needs no such set.
- **Measured after** (the same 11 modules, release binary of the compiler): clean build 133 ms (425 ms before, without the cache and one call of the C compiler), unchanged 2 ms, a change inside one body 68 ms.
- **What stays for later**: the front end still checks the whole program on every build that is not up to date. Checking the modules in parallel and skipping the check of a module whose summary is current, as Chapter 14 describes, matters once programs are large or the language server checks on every key; it is a backlog item (IMP-057), with the summary as its starting point.
- **Not cached**: a build with `-o`, a folder without a project file and a program of one file build as before, in a temporary folder (FR-013); so do `grizzly test` and `emit-c`.

## R8. Error codes

| Code | What it points at | Where |
| --- | --- | --- |
| `E0306` | A field or value of the project file or the lock that is not valid, or that belongs to a later release | the file, line and column |
| `E0307` | A dependency that cannot be used: a missing folder, no `lib.grz`, a program, a cycle, a name like `std`, no `git` | the dependency's line |
| `E0308` | Version requirements no tag meets, or that no single version meets together | the requirements' lines |
| `E0309` | Content that does not match its hash in the lock | the dependency's line in the lock |

They go in group E03 (modules) of Appendix C, with Chapter 14.
