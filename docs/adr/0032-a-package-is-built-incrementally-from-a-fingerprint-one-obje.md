---
id: 32
title: A package is built incrementally from a fingerprint, one object per module and interface summaries
status: accepted
date: '2026-12-20'
version: v0.5.0
subsystems: [compiler]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0032: A package is built incrementally from a fingerprint, one object per module and interface summaries

## Context

Chapter 14 promises that a package builds again only what changed, and in parallel. Measured on a package of 11 modules with the release binary of the compiler, the whole front end (reading, signatures, bodies, ownership, proofs and emission) takes 3 ms and compiling and linking the C takes 425 ms: the C compiler is 99% of a build. The compiler already writes one C file per module and one shared header (ADR-0001, ADR-0003); the release build compiles a single unit so that Clang can inline across modules.

## Decision

- A package's program builds into `build/<name>` through `build/cache/development` or `build/cache/release`, by `src/cache.rs` and the driver.
- **Fingerprint**: a SHA-256 of the compiler version, the profile, `GRIZZLY_CFLAGS`, `CC`, the project files, the locks and every file of every package's `src`. When it matches the last build's and the executable exists, the build does nothing.
- **One object per module**: in the development build each module's C is compiled on its own with `clang -c`, as many at a time as the machine has threads (`std::thread::scope`), and only when the key of its object changes: the hash of the compiler, the flags, the shared headers and the module's C. Objects are written through a temporary file renamed into place. The program is linked only when an object changed or the executable is missing. The release build stays one unit, `grz_unit.c`, cached the same way.
- **Summaries**: each module gets `summaries/<module>.sum` with the format, the compiler, the profile, the hash of its source, the hash of its interface (its tokens without the bodies of functions that are not generic, so spaces, comments and bodies do not change it), its imports with their interface hashes, and `changes`, empty until stage 6 fills it (IMP-006). They are the starting point for checking only what changed.
- The front end still checks the whole program on every build that is not up to date; checking modules in parallel and skipping unchanged ones is IMP-056.
- A build with `-o`, a folder without a project file, a single file, `grizzly test` and `emit-c` are not cached and build as before.

## Alternatives Considered

- **Caching the checks first**: saves at most the 3 ms of the front end, while the C compiler costs 425 ms.
- **One unit for the development build too**: one change compiles the whole program again and nothing runs in parallel.
- **Timestamps instead of hashes**: a checkout, a copy or a clock change can make a stale object look current; a hash cannot.
- **Calling an external build tool (make, ninja)**: a dependency on the user's machine, and the compiler already knows what each object depends on.

## Consequences

Measured on the same 11 modules: a clean build 133 ms (425 ms before), an unchanged build 2 ms, a change inside one body 68 ms. A change to a public signature changes the shared header and compiles every module again; splitting the header per module would cut that and is not needed yet. `build/cache` can be removed at any time. The decision is held by the incremental test of `tests/packages.rs`: an unchanged build changes nothing, a change in a body compiles one object again and keeps its interface hash, a change in a signature changes the interface, and the release build uses one object.
