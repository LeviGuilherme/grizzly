---
id: 5
title: Linux, macOS and Windows from the first release
status: accepted
date: '2026-12-10'
version: null
subsystems: [compiler]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0005: Linux, macOS and Windows from the first release

## Context

The first plan for stage 1 targeted Linux and macOS with `cc` on the `PATH`. The owner develops on Windows, and the language promises to run wherever a C compiler exists.

## Decision

Linux, macOS and Windows are supported from the first release. The driver uses the C compiler named by the `CC` environment variable, otherwise the first of `cc`, `clang` and `gcc` on the `PATH`, with the same flags on every platform. On Windows the executable gets the `.exe` extension. CI runs the acceptance suite on the three systems; the sanitizer run (`-fsanitize=address,undefined`) is required on Linux and macOS only.

## Alternatives Considered

- **Linux and macOS first, Windows later**: simpler CI, but the owner could not run the compiler on their own machine, and path and process handling would be retrofitted.
- **Support MSVC (`cl.exe`)**: the most common Windows compiler, but different flags and weaker C11 support; it can be added later behind the same driver interface.

## Consequences

Path handling, process exit codes and output files must be portable from the start. Windows needs `clang` or MinGW `gcc` installed. Sanitizer coverage on Windows is weaker.
