---
id: 51
title: Blood joins the performance suite and the safety set at a pinned version
status: accepted
date: '2026-12-26'
version: v0.7.0
subsystems: [benchmarks, repository]
supersedes: []
superseded_by: []
amends: [14, 22]
amended_by: []
---

# ADR-0051: Blood joins the performance suite and the safety set at a pinned version

## Context

The suite measures Grizzly against C, Rust and Go (ADR-0014) and the evaluation of a stage adds C++ and the safety set (ADR-0022). Blood makes the promise Grizzly makes: ownership checked at compile time, no garbage collector, no lifetime parameters. Grizzly names it among the languages it takes on (ADR-0049), and a claim about another language needs a number the suite reproduces (ADR-0050). Blood is in early pre-alpha, changes its syntax and library between versions, and publishes binaries only for Linux and macOS (Windows is experimental).

## Decision

- Blood is a row of the suite and a column of the safety set, written and measured by the same rules as the other languages: the same algorithm and integer widths, written as an ordinary programmer of the language would, the output compared with C's.
- The row exists only when `blood` is installed at the version `bench/run.py` pins, on Linux and macOS. Another version is left out with a message. Moving the pin is a change of its own, with the programs fixed for the new version.
- Blood is built in its release mode, which keeps overflow checks, for the same CPU as the C compiler's default (`BLOOD_CPU=generic`), not Blood's own default, which assumes AVX2.
- A program Blood cannot express is not left out in silence: its folder has `blood.missing` with the reason, and the report shows the cell empty. No other language may be missing.
- The evaluation of a stage gets its Blood column on a hosted runner: the Bench workflow, started on demand, installs Blood with its own installer, which checks the archive against the release's SHA-256 list. The whole evaluation then comes from one machine.
- Rattle stays out until it can build the suite's programs: it asks for a written proof per function and runs on one platform. It is added the same way when it can.

## Alternatives Considered

- **Blood's latest version, not a pinned one**: the suite would break at any release of Blood, and a number could not be reproduced.
- **Quoting Blood's own benchmarks**: they measure other programs on other machines, and ADR-0050 refuses a claim the suite does not reproduce.
- **Blood's default CPU**: it would compare vector instructions the C build was not allowed to use.
- **A required row**: a session or a contributor without Blood could not run the suite.

## Consequences

A stage evaluation run where Blood is not installed has no Blood column, and says so; the published one is the workflow's. The Blood programs are one more set to keep in step when a program of the suite changes. The Bench workflow downloads a third-party toolchain, only when asked to and never in the checks of a pull request.
