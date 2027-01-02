---
id: 31
title: Packages are folders with a project file, Git dependencies are fetched by the installed git and pinned by a lock with hashes
status: accepted
date: '2026-12-20'
version: v0.5.0
subsystems: [compiler, distribution]
supersedes: []
superseded_by: []
amends: []
amended_by: [63]
---

# ADR-0031: Packages are folders with a project file, Git dependencies are fetched by the installed git and pinned by a lock with hashes

## Context

Until v0.5.0 a program was a folder of `.grz` files and the standard library; there was no way to use code from another project but to copy it. Chapter 14 of the book describes packages: a project file `grizzly.toml`, dependencies on a folder or on a Git repository with a version, a lock, a mirror and `vendor/`, and Chapter 34 the commands `new`, `add`, `remove`, `update` and `vendor`. ADR-0002 forbids third-party crates, so there is no TOML reader, no HTTP or TLS client and no SHA-256 to reuse. Builds must be reproducible on Linux, macOS and Windows (ADR-0005), and code fetched from the network must not be trusted only because a server sent it.

## Decision

- **Project file**: `grizzly.toml` is read by `src/toml.rs`, a reader of the TOML subset the book writes (tables, bare and quoted keys, basic and literal strings, integers, booleans, arrays, inline tables, comments), with the line and column of every value; anything else is `E0306` at its position. `src/project.rs` gives the fields their meaning: `[package]` (`name`, `version` `X.Y.Z`), `[dependencies]` and `[mirror]`. The fields of later releases (`[build]`, `[options]`, `unsafe`, `forbid`, a dependency's `options`) are refused with `E0306` naming Grizzly v0.8.0. A package keeps its modules in `src/`, its program in `src/main.grz` or its library in `src/lib.grz`; a folder without a project file builds as before.
- **Names**: a module is known by its package and its path. A dependency's modules are named `<package>.<path>` and their C names start with `<package>_`; one build has one package of each name (`E0307`), and the name in `[dependencies]` is the name the package gives itself. The search for an import goes to the importing module's own package, then to the dependency of that name, then to `std`. `import a.b as c` gives a module another name. `grizzly test` runs only the tests of the package being built.
- **Git**: `src/git.rs` calls the installed `git` with argument lists, never a shell, with `GIT_TERMINAL_PROMPT=0`, `core.autocrlf=false` and `core.eol=lf`. Each URL has a bare copy in the cache, `$GRIZZLY_HOME/cache` (default `~/.grizzly/cache`, `%LOCALAPPDATA%\grizzly\cache` on Windows), and each version used is checked out once, through a temporary index into a temporary folder renamed into place. A missing `git` is `E0307` at the dependency.
- **Versions**: a requirement `X.Y` or `X.Y.Z` accepts the tags `vA.B.C` of the same major version and not older, and before 1.0 of the same minor version too; the newest accepted tag is chosen. A build has one version of each package; requirements that no tag meets, or no single tag meets together, are `E0308` with each requirement's line.
- **Lock**: `grizzly.lock`, written by the compiler and sorted by name, records for each Git dependency its source, version, commit and `hash = "sha256:<hex>"`, a SHA-256 (written in the crate, tested against the FIPS 180-4 vectors) of every file of the package, each as `path\0length\0content` in byte order of the paths. Nothing is left out, because the compiler can read whatever is there: the C of a package is often in its own `vendor/`. A link enters as a file whose content is its target, which is what Git writes on a system without links, so the hash is the same on the three systems; a link whose target is not in the package is refused, `E0309`. The commit is its whole name in hexadecimal, and another text is `E0306`. A folder dependency is recorded only by its source and version. A build keeps the locked versions; only `update`, `add` and `remove` change them. Content that does not match its hash, from the cache, a mirror or `vendor/`, is `E0309` at the dependency's line in the lock.
- **Mirror and vendor**: `[mirror] url` serves a dependency at `<url>/<name>.git`, fetched only when the repository itself fails and only for the locked commit, which must match its hash; a new version is always chosen from the repository. `grizzly vendor` copies what the hash covers of each Git dependency into `vendor/<name>`, and a build reads them from there without `git` and without the network, after checking their hashes.

## Alternatives Considered

- **A TOML crate, an HTTP client or a SHA-256 crate**: forbidden by ADR-0002; TLS without dependencies is not reasonable to write.
- **Full TOML 1.0**: a large reader for forms no project file needs, with worse positions in its errors.
- **Downloading archives over HTTP**: needs an HTTP and TLS client, and ignores the credentials, proxies and SSH keys the user has already given Git.
- **Several versions of one package in a build**: two copies of the same types that cannot be mixed, and C names that clash; the conflict is shown instead, with both lines.
- **A lock with commits only**: a mirror or a rewritten tag could serve other content under the same commit name in a shallow or tampered copy; the content hash checks what is built.
- **A hash without `build/`, `vendor/`, `.git/` and links** (the rule until v0.8.0): the compiler still read them, so a dependency could change with its lock valid. A lock of v0.7.0 or older for a package that has any of them needs `grizzly update <name>` once; for the others the hash is the same.
- **Refusing `build/` and `vendor/` in a dependency, or every link**: breaks the packages that keep C in `vendor/`, and repositories whose links are only in their documents or settings.
- **A hash for folder dependencies**: a folder dependency is code being worked on; a hash would rewrite the lock or stop the build at every edit.

## Consequences

A Grizzly project can use another one from a folder or a Git repository, reproducibly, and offline from `vendor/`. Builds of a package with Git dependencies need `git` on the `PATH`, except from `vendor/`. The cache grows with every version used and is never cleaned by the compiler; the folder can be removed at any time. A registry, the `[build]` and `[options]` fields and checked features of dependencies are later work (v0.8.0 for the fields). The decision is held by `tests/packages.rs` (versions, the lock, `update`, the mirror, `vendor` without `git`, every `E0307` to `E0309`) and by the cases of `tests/etapa-5`.
