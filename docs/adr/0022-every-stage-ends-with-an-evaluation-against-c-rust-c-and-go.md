---
id: 22
title: Every stage ends with an evaluation against C, Rust, C++ and Go
status: accepted
date: '2026-12-15'
version: v0.3.0
subsystems: [benchmarks, repository]
supersedes: []
superseded_by: []
amends: [14]
amended_by: [51]
---

# ADR-0022: Every stage ends with an evaluation against C, Rust, C++ and Go

## Context

ADR-0014 measures the speed of every program against C, Rust and Go, and the speed is close to C's on most of them. Speed is only one of the reasons to choose a systems language: memory and size, start-up, what happens to a classic defect, how many mistakes a build names, the time it takes, how steady a run is and how much code it needs weigh as much for firmware, services and tools. C++ is the language most of those programmers would otherwise write, and it was not measured. Nothing gathered those measures in one place, and nothing said when to take them (IMP-025, `specs/013-stage-evaluation`).

## Decision

- At the end of every roadmap stage, after its last milestone and before its release candidate, the session that prepares the candidate runs `python3 bench/evaluate.py --save <version>` on Linux and keeps `bench/results/<version>-evaluation.md` and `.json`.
- The evaluation compares Grizzly with C, Rust, C++ and Go, in that order of priority, on speed, peak memory and executable size, start-up, safety, diagnostics, the cost of the checks, compile time, predictability and code size. Go is the reference for tasks and servers when they come, and secondary elsewhere.
- Safety is decided by running programs, never by a table written by hand: `bench/safety/` holds one program per classic defect and language, with the line of the defect marked, and each version is classified `compile`, `run, line`, `run` or `silent`. A program with three mistakes per language counts how many a build names.
- The cost of the checks is compared with the target of `TECH_SPEC.md` (ADJ-001), and the checks left in the generated C are counted per kind until `grizzly check --traps` exists.
- A measure joins when the stage can support it; until then the report lists it under "Not measured yet" with the stage that brings it.
- The report ends with the weak points a fixed rule finds (worse than C, or than the best of the other languages, by more than 5% and the noise; a defect Grizzly does not stop at compile time or at its line; a mistake it does not name; a program over its target; the spread is reported but judged only once latency under load is measured). The session writes a cause and a proposal for each, and the owner decides which become backlog items. A weakness that comes from a deliberate choice (checks in the optimized build, no collector) is answered by proving more and checking less, never by dropping the check.
- Like the suite, the evaluation never gates a pull request; `bench.yml` can run it by hand.

## Alternatives Considered

- **Speed only, as in ADR-0014**: says nothing about the guarantees that are the reason for the language.
- **A safety table written from each language's documentation**: cannot be checked again, and misses what compilers really do at `-O2` (a null read that the optimizer removes, for one).
- **External tools (`cloc`, `/usr/bin/time`, Valgrind)**: not on every system, and each adds a dependency to a suite that uses only the standard library of Python and the C compiler it already needs.
- **An evaluation at every milestone**: the milestone pull request keeps its speed table; the rest changes little within a stage and costs minutes.

## Consequences

Each stage closes with one report that shows where Grizzly stands and what to fix next, and the weak points reach the backlog with the measure that found them. Every program and defect is written in five languages, so adding one costs more. The memory column needs Linux or macOS. Incremental builds join in stage 5, data races and tasks against Go in stage 7, the checks proven in stage 8 and latency under load in stage 9. The decision holds while each release candidate has its evaluation in `bench/results/`.
