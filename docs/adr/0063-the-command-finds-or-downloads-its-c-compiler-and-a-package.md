---
id: 63
title: The command finds or downloads its C compiler, and a package names the Grizzly it needs
status: accepted
date: '2026-12-28'
version: v0.7.0
subsystems: [compiler, runtime, distribution, acceptance]
supersedes: []
superseded_by: []
amends: [9, 21, 31]
amended_by: [66]
---

# ADR-0063: The command finds or downloads its C compiler, and a package names the Grizzly it needs

## Context

ADR-0021 looks for `CC`, the Clang of the installation and `clang`, and stops there. When the download of the Clang failed during the installation, the only way out was the installer again, and a machine with only GCC built nothing, though the suite passes with GCC. A project written for another version of Grizzly showed the errors of whatever changed in the language, never the reason (ADR-0031 has no field for it).

## Decision

- **`gcc` and then `cc` on the `PATH` come last in the search**, without support: each build warns, as with `CC`. A `CC` that does not run is an error, and nothing takes its place. With no compiler, the error lists the places that were looked in.
- **`grizzly toolchain` downloads the Clang of this version of Grizzly** into its installation, with the same files and checks as the installers: the hash comes from `SHA256SUMS` of the release on Linux and macOS, and is written in the compiler for Windows. The system's `curl` or `wget`, and `tar`, do the work, so the crate still has no dependencies (ADR-0002). The new Clang runs before it takes the place of the old one. A folder `toolchain` without the marker of Grizzly is not touched.
- **A build that finds no compiler asks, only in a terminal**, whether to run it. A script never waits for an answer.
- **`grizzly` in `[package]` is the version the package needs**, a requirement like the one of a dependency, and optional. Another version is `E0310`, the only error of that project file, read before the other fields, which may belong to a version this one does not know. The field of a dependency counts too. `grizzly new` writes it.
- **`process.executable()` asks the operating system**, once, in a C file of its own (`src/rt/grz_exe.c`) that is only in the build of a program that calls it.

## Alternatives Considered

- **Download without asking**: a hundred megabytes that nobody asked for, and a network call inside a build.
- **An HTTP client in the compiler**: a third-party crate, or TLS of our own.
- **The version of the package as a warning**: the errors of the language would still hide it.
- **The name the program was called by**, as `args[0]` of C: the caller chooses it, and it may not be a path.

## Consequences

The versions and the hash of the archives are in `src/toolchain.rs` as well as in `installer/`, and a unit test fails when they differ. GCC is found and stays unsupported; CI runs the suite on a machine where it is the only one. Checked by `tests/toolchain.rs`, `tests/place.rs`, `tests/packages.rs` and by the installers' workflow, which removes the Clang of an installation and downloads it again on the three systems.
