# Quickstart: reproduce the risk prototype

The prototype's code was removed from the repository once the author decided the changes. To reproduce, check out commit d25e158 (`git checkout d25e158`), where `prototype/risk/` is still present; the results it wrote are kept in `results/` next to the report.

Prerequisites: Linux, Rust stable, Python 3.12, Clang 18; for the size measurement `sudo apt-get install gcc-avr avr-libc binutils-avr`.

1. Build the compiler at the measured commit: `cargo build --release`.
2. Cost of the checks: `python3 prototype/risk/cost/measure.py --runs 30`. Expected: for each program, "outputs match", then a row with the median time and spread of the Grizzly, cold-trap and C versions, the ratios and the `.text` sizes; the table is written to `prototype/risk/results/cost.md`, with the check counts per kind.
3. Analyzer: `cd prototype/risk/analyzer && cargo test`. Expected: every case passes. Then `cargo run --release -- cases/` prints one line per expectation, and the `cases/2*-scale-*.case` lines print the time for each size (as in `prototype/risk/results/analyzer.md`).
4. Arduino Uno: `python3 prototype/risk/avr/measure.py`. Expected: program and working memory of the four builds of plain C and the four steps of the Grizzly form against 32 KB and 2 KB, written to `prototype/risk/results/avr.md`.
5. A second run of step 2 gives medians within the spread the report states (SC-002).
6. The compiler is untouched: `cargo test` at the repository root passes.
