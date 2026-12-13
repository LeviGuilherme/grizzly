# Quickstart: reproduce the risk prototype

Prerequisites: Linux, Rust stable, Python 3.12, Clang 18; for the size measurement `sudo apt-get install gcc-avr avr-libc binutils-avr`.

1. Build the compiler at the measured commit: `cargo build --release`.
2. Cost of the checks: `python3 prototype/risk/cost/measure.py --runs 30`. Expected: for each program, "outputs match", then a row with median time, spread, `.text` size and ratio; the table is written to `prototype/risk/results/cost.md`, with the check counts per kind.
3. Analyzer: `cd prototype/risk/analyzer && cargo test`. Expected: every case passes. Then `cargo run --release -- cases/` prints one line per expectation and `cases/scale-*.case` prints the time for each size.
4. Arduino Uno: `python3 prototype/risk/avr/measure.py`. Expected: program and working memory of the four builds against 32 KB and 2 KB, written to `prototype/risk/results/avr.md`.
5. A second run of step 2 gives medians within the spread the report states (SC-002).
6. The compiler is untouched: `cargo test` at the repository root passes.
