---
id: 2
title: Compiler written in Rust with no dependencies
status: accepted
date: '2026-12-10'
version: null
subsystems: [compiler]
supersedes: []
superseded_by: []
amends: []
amended_by: [19]
---

# ADR-0002: Compiler written in Rust with no dependencies

## Context

The first compiler must be written in an existing language until Grizzly can compile itself. The book and the archive notes name Rust. The project values a small, auditable code base and builds on Linux, macOS and Windows.

## Decision

The compiler is written in stable Rust (2021 edition), as a single crate, with no `unsafe` and no third-party dependencies. The lexer and the parser are written by hand, with recursive descent and Pratt parsing for expressions. Formatting and lints are `cargo fmt` and `cargo clippy -- -D warnings`. After stage 9 the compiler is rewritten in Grizzly.

## Alternatives Considered

- **C**: the same language as the output, but it would carry the memory defects Grizzly exists to remove.
- **Parser generators or crates such as `logos`, `chumsky` or `clap`**: less code, but dependencies to audit and keep up to date, and error recovery and messages are harder to control.
- **Writing the compiler in Grizzly from the start**: impossible before the language exists.

## Consequences

Builds are reproducible with only `cargo`. Hand-written parsing gives full control over error recovery and over the diagnostics the book shows. Command-line parsing and other conveniences are written in the crate.
