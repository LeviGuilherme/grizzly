---
title: Performance Suite
summary: The programs that measure Grizzly against C, Rust and Go, and the runner that builds, checks and times them.
code: [bench]
---

# Performance Suite

The programs that measure Grizzly against C, Rust and Go, and the runner that builds, checks and times them.

## Responsibilities

Measures how fast the programs Grizzly builds run, against the same programs written in C, Rust and Go, so every milestone and every release has its numbers. It does not change the compiler and is never a required check of a pull request.

## Structure

- `bench/programs/<name>/`: one folder per program, with `<name>.grz`, `<name>.c`, `<name>.rs`, `<name>.go` and `input.py`, which prints the standard input every version reads. The first five come from the risk prototype: hailstone, probe, ring_buffer, loop_proven and loop_runtime.
- `bench/run.py`: the runner, standard-library Python.
- `bench/test_run.py`: unit tests of the runner's statistics, regression rule and table.
- `bench/results/<version>.{md,json}`: saved reports.
- `.github/workflows/bench.yml`: the measurement in CI, run by hand and called by `release.yml`.

## Behavior

`python3 bench/run.py` builds every version of every program once: Grizzly with `grizzly build --release`, C with `-std=c11 -O2`, Rust with `rustc -C opt-level=3` twice (overflow checks on and off), Go with `go build`. A language that is not installed is left out with a message. Before any timing, every version runs once and its output must equal the C version's; otherwise the run stops with exit code 1. Then the versions run alternately `--runs` times (30 by default), timed around the process, and the table shows the median, the interquartile range and the ratio to C; a median under 100 ms gets a warning. `--quick` stops after the output check, with a small input. `--save VERSION` writes the report with the machine and the tool versions; `--compare FILE` marks a Grizzly row whose ratio to C grew by more than 5% and more than the spread of both runs, and refuses a report measured with another C compiler. Regressions never change the exit code.

## Interfaces

Uses the `grizzly` binary (`--grizzly PATH`, or `target/release/grizzly`, built when missing), `CC` (Clang by default), `rustc` and `go`. CI's lint job runs the unit tests and `--quick`; `bench.yml` runs the full measurement and uploads the report as an artifact.

## Decisions

- [ADR-0014](../adr/0014-performance-is-measured-against-c-rust-and-go-outside-the-cr.md): the suite lives outside the crate, measures against C, Rust and Go, runs per milestone locally and per release in CI, and never gates a pull request.
