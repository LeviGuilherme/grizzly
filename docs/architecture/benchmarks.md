---
title: Performance Suite and Stage Evaluation
summary: The programs that measure Grizzly against C, C++, Rust and Go, the safety set, and the runners that build, check, time and classify them.
code: [bench]
---

# Performance Suite and Stage Evaluation

The programs that measure Grizzly against C, C++, Rust and Go, the safety set, and the runners that build, check, time and classify them.

## Responsibilities

Measures the programs Grizzly builds against the same programs written in C, C++, Rust and Go, so every milestone has its speed table and every stage ends with an evaluation: speed, peak memory, executable size, start-up, safety, diagnostics, the cost of the checks, compile time, predictability and code size, with the weak points found. It does not change the compiler and is never a required check of a pull request.

## Structure

- `bench/programs/<name>/`: one folder per program, with `<name>.grz`, `<name>.c`, `<name>.cpp`, `<name>.rs`, `<name>.go` and `input.py`, which prints the standard input every version reads. hailstone, probe, ring_buffer, loop_proven and loop_runtime come from the risk prototype; `modules` keeps the step of hailstone in a second module or file of each language (a Grizzly folder built from `main.grz`, two C and C++ translation units, a Rust module, a second Go file); `print_heavy` prints a line per start; `startup` does nothing. The programs of the collections (Chapters 15 to 18) put the standard library against each language's own: `generic_queue` instantiates one queue template with two element types and capacities, `list_ops` pushes, indexes and removes in the middle of a list on the heap, `text_build` fills a growing text and a fixed one with `format`, `map_lookup` stores, finds and removes keys in a map on the heap, and `registry` is the name counter of Chapter 15. `iter_chain` puts a chain of iterators (Chapter 22) against the iterators of Rust, the views of C++ and a loop by hand in C and Go, and `letters` puts `runes()` against `chars()` of Rust, the `range` of Go and a decoder by hand in C and C++. `text_parts` cuts a text of settings in lines, words and parts, trims, searches and changes it, against the functions of `str`, `string_view` and the package `strings`, and loops by hand in C.
- `bench/safety/<defect>/`: one folder per classic defect (overflow, index, use_after_free, null, uninitialized, div_zero, narrowing), a program per language with `// defect` at the end of each line that holds it, and `input.py`; `bench/safety/many_errors/` holds three mistakes a compiler can see.
- `bench/run.py`: the suite's runner, standard-library Python. `bench/measure.c`: the launcher that times each run and reads its peak memory on Linux and macOS.
- `bench/flags.py`: the programs of the suite with other flags of the C compiler, against the same build without them.
- `bench/places.py`: Grizzly, C and Rust, each linked four times with its functions 0, 16, 32 and 48 bytes further on, and the means compared. It takes away what the address of a loop does to its time, which one build of each version cannot tell from what the compiler does. With `--against`, it times the programs of this compiler and of the previous release's in turns, which is how a release candidate is judged (`MT-PERF-001`): the noise of the machine falls on both.
- `bench/safety.py`: builds, runs and classifies the safety set.
- `bench/evaluate.py`: the evaluation of a stage, on top of both.
- `bench/test_*.py`: unit tests of the statistics, the regression rule, the sources of each language, the line counter, the launcher, the safety classification, the count of checks, the weak point rule and the report.
- `bench/results/<version>.{md,json}` and `<version>-evaluation.{md,json}`: saved reports.
- `.github/workflows/bench.yml`: the measurement in CI, run by hand (with `evaluate` for the whole evaluation, with `installed` for the suite with the Clang of the installer, with `flags` for `bench/flags.py` on Linux, macOS and Windows, and with `places` for `bench/places.py` on x86_64, with the runner's Clang and with the installer's, and on arm64) and called by `release.yml`.

## Behavior

`python3 bench/run.py` builds every version of every program three times, each in a clean folder: Grizzly with `grizzly build --release`, C with `-std=c11 -O2`, C++ with `-std=c++20 -O2` (`$CXX`, else `clang++`, else `g++`), Rust with `rustc -C opt-level=3` twice (overflow checks on and off), Go with `go build` and an empty cache. A program of several files hands the compiler every file of its language in the folder. A language that is not installed is left out with a message. Before any timing, every version runs once and its output must equal the C version's; otherwise the run stops with exit code 1. Then the versions run alternately `--runs` times (30 by default). On Linux and macOS each run goes through `measure.c`, which forks the program, reaps it with `wait4` and reports its time, exit and peak resident memory; run straight from Python, a child would carry the interpreter's peak. The table shows the median, the interquartile range, the ratio to C, the spread (slowest run over median), the peak memory, the executable size, the build time and the lines of code (not blank, not only a comment); a median under 100 ms gets a warning, except for `startup`. `--quick` builds once and stops after the output check, with a small input. `--save VERSION` writes the report with the machine and the tool versions; `--compare FILE` marks a Grizzly row whose ratio to C grew by more than 5% and more than the spread of both runs, and refuses a report measured with another C compiler. Regressions never change the exit code.

`python3 bench/safety.py` builds each defect program in every language with its release settings and runs it with a limit of 10 seconds. A failed build is `compile`, and the report says whether the first line the compiler names is marked; a run that ends with an error or a signal is `run, line` when its standard error names a marked line, else `run`; a normal end is `silent`. For `many_errors` it counts the distinct marked lines the compiler names in one build.

`python3 bench/evaluate.py` runs the suite and the safety set, counts the checks left in each program's generated C (`grizzly emit-c`, the source lines that keep a check of each kind: overflow, bounds, conversion, division, shift, contract; a division by a nonzero constant is left out because the C compiler removes it), compares each program's ratio to C with the target it reads from `TECH_SPEC.md`, and times the incremental development build: `modules` built again after each of three changes to its second module, each adding an unused function, as each language builds only what changed (Grizzly's package build of ADR-0032, whose release build stays one unit; the step's object at `-O0 -g` and the link for C and C++; `rustc -C opt-level=0 -g -C incremental`; `go build` with its cache). Its report has the sections Speed, Memory and size, Start-up, Safety, Diagnostics, Cost of the checks, Compile time (clean and incremental), Predictability, Code size, Not measured yet (each with the stage that brings it) and Weak points. A weak point is Grizzly worse than C, or than the best of the other languages, on a measure by more than 5% and the noise; a defect Grizzly does not stop at compile time or at its line; a mistake it does not name; or a program over its target. `--save VERSION` writes `bench/results/VERSION-evaluation.md` and `.json`; `--quick` builds, checks and classifies and times nothing.

## Interfaces

Uses the `grizzly` binary (`--grizzly PATH`, or `target/release/grizzly`, built when missing), `CC` (Clang by default, also used to build `measure.c`), `CXX`, `rustc` and `go`. CI's lint job runs the unit tests and `evaluate.py --quick`; `bench.yml` runs the full measurement or the evaluation and uploads the report as an artifact.

## Decisions

- [ADR-0014](../adr/0014-performance-is-measured-against-c-rust-and-go-outside-the-cr.md): the suite lives outside the crate, measures against C, Rust and Go, runs per milestone locally and per release in CI, and never gates a pull request.
- [ADR-0022](../adr/0022-every-stage-ends-with-an-evaluation-against-c-rust-c-and-go.md): every stage ends with an evaluation against C, Rust, C++ and Go before its release candidate, and its weak points go to the owner.
