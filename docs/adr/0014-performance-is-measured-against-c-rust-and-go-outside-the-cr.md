---
id: 14
title: Performance is measured against C, Rust and Go outside the crate and never gates a pull request
status: accepted
date: '2026-12-14'
version: v0.3.0
subsystems: [benchmarks, repository]
supersedes: []
superseded_by: []
amends: []
amended_by: [17, 22, 51]
---

# ADR-0014: Performance is measured against C, Rust and Go outside the crate and never gates a pull request

## Context

Grizzly promises C's control with every check on. The risk prototype (`specs/008-risk-prototype`) measured the cost of the checks once, and the performance analysis of 2026-12-13 measured the compiler against C, Rust and Go and filed the improvements IMP-009 to IMP-015. Those numbers were taken by hand, so nothing shows whether a later change undoes a gain. The owner wants every milestone of a stage measured before its pull request (IMP-015, `specs/010-performance-suite`).

## Decision

- A suite in `bench/`, outside the compiler crate, holds each benchmark program in Grizzly, C, Rust and Go, and a runner in standard-library Python (`bench/run.py`) builds them the same way (Grizzly with `--release`, C at `-O2`, Rust at `opt-level=3` with and without overflow checks, Go with `go build`), refuses to time versions whose outputs differ, runs them alternately and reports the median, the spread and the ratio to C.
- C is the reference of every ratio; Rust and Go give context.
- Every milestone pull request of a stage carries the table of a local run compared with `dev`; a release has its report saved in `bench/results/` and measured again by the `Bench` workflow, which `release.yml` calls and which can be run by hand.
- The timing never gates a pull request: the shared CI runners vary more than the regressions it should catch. CI only checks that every program builds and that the outputs agree (`bench/run.py --quick`), so the suite does not rot. A regression is marked in the table and decided by the owner.

## Alternatives Considered

- **Benchmarks inside the crate (`cargo bench`)**: needs nightly or a dependency (ADR-0002), and does not build Rust and Go programs.
- **Timing every pull request in CI and failing on a slowdown**: the noise of shared runners would fail good changes and hide small regressions.
- **Published benchmark programs (the Computer Language Benchmarks Game)**: tuned far beyond what the book teaches, so they would measure tuning, not the language.
- **Only C as the comparison**: says nothing about where Grizzly stands among the safe languages it is chosen against.

## Consequences

Each stage has numbers per release, and a milestone that slows Grizzly down is visible before it merges. Adding a benchmark means writing it four times; programs join only when the compiler supports their features. The suite needs Clang, and Rust and Go when available; a machine without them measures what it has.
