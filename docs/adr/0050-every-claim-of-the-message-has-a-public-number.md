---
id: 50
title: Every claim of the message has a public number
status: accepted
date: '2026-12-26'
version: v0.7.0
subsystems: [benchmarks]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0050: Every claim of the message has a public number

## Context

The message says "as fast and light as C and as safe and robust as Rust" (ADR-0049). A sentence like that is common and rarely checked. Grizzly already measures itself at the end of every stage against C, C++, Rust and Go on speed, memory, size and a set of classic defects (ADR-0014, ADR-0022), and the reports are committed in `bench/results/`. At v0.6.0 Grizzly is at or under C's time in 11 of 16 programs and behind in 5, and its executables are 1 to 10 KB larger than C's.

## Decision

- Each claim of the message points to the stage evaluation: "fast" to the time of every program against C, "light" to peak memory, executable size and start-up, "safe" to the safety set, "robust" to the located traps and the diagnostics table.
- The README has a section, "How Grizzly compares", with the speed and safety tables of the latest evaluation as they are, including the programs where Grizzly is behind, and a link to the full report and to the way to run it again. The section is updated with the evaluation of every stage.
- No claim about another language is made that the suite does not reproduce. What another project says about itself is quoted as its own statement.
- A program where Grizzly is behind is a weak point with a cause and a proposal (ADR-0022), never a row left out.

## Alternatives Considered

- **A message with no numbers attached**: reads the same on the first day and cannot be told from any other language's claim.
- **Only the favourable programs in the README**: a reader who runs the suite finds the rest, and the claim loses its value.

## Consequences

The README changes at every stage. A stage that makes a program slower shows it in public the same day, which is the pressure the performance goal needs (ADR-0017). The suite's method (`bench/README.md`) is part of what the project publishes and must stay runnable by anyone with the compilers installed.
