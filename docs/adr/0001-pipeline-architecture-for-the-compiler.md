---
id: 1
title: Pipeline architecture for the compiler
status: accepted
date: '2026-12-10'
version: null
subsystems: [compiler]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0001: Pipeline architecture for the compiler

## Context

The compiler turns `.grz` files into C. The book promises fast, parallel and incremental compilation, and every check in the language is local to a function: a signature carries everything its callers need. Stage 1 (`specs/001-nucleo`) splits the work into reading, signatures, bodies and emission.

## Decision

The compiler follows the `pipeline` style. Four phases, each with one explicit input and output type:

1. Reading: text to an untyped syntax tree, one file at a time (`lexer`, `parser`).
2. Signatures: the syntax trees of all modules to an immutable signature table (`sigs`). It is the only global phase.
3. Bodies: one function at a time, with only the signature table, to a typed tree (`check`).
4. Emission: one C file per module, the internal header and the runtime (`emit`).

The driver runs the phases in order and calls the C compiler. Phases never call each other and share no mutable state. Diagnostics are collected per unit and do not stop the run.

## Alternatives Considered

- **A single pass that checks and emits together**: simpler at first, but it mixes type decisions into emission and cannot run in parallel.
- **A query-based, demand-driven compiler**: good for incremental work and the language server, but much more machinery than stage 1 needs. The phase boundaries leave room to move to it later.

## Consequences

Phases 1, 3 and 4 can later run in parallel over independent units. Each phase is tested on its own. A rule that needs information from another function's body breaks the design and must be refused in the language.
