---
id: 6
title: One release per roadmap stage
status: accepted
date: '2026-12-10'
version: null
subsystems: []
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0006: One release per roadmap stage

## Context

`specs/roteiro.md` splits the implementation into nine stages, each ending with a usable language and its own acceptance suite, plus a throwaway risk prototype after stage 2.

## Decision

Each stage of the roadmap is one release: stage 1 is `v0.1.0`, and so on up to stage 9 in `v0.9.0`. The risk prototype is an item of `v0.2.0`. `v1.0.0` is released when every practice program and example of the book behaves as the book says. The rewrite of the compiler in Grizzly is an epic in the backlog without a release.

## Alternatives Considered

- **Release only at the end**: no feedback from users for a long time.
- **Time-based releases**: the scope of a release would not match a usable language.

## Consequences

Each release has a clear acceptance criterion (its stage's suite and book programs). Versions below `v1.0.0` may change the language as the book changes.
