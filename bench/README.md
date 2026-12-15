# Performance suite

The same programs written in Grizzly, C, C++, Rust and Go, built and timed the same way, so every milestone and every release of Grizzly has its numbers. How it works: [docs/architecture/benchmarks.md](../docs/architecture/benchmarks.md); why: [ADR-0014](../docs/adr/0014-performance-is-measured-against-c-rust-and-go-outside-the-cr.md).

## Running

Needs Python 3.12 and Clang; C++ (`$CXX`, else `clang++`, else `g++`), Rust (`rustc`) and Go are measured when installed.

```
python3 bench/run.py                         # build, check outputs, time 30 runs each
python3 bench/run.py --quick                 # build and check outputs only
python3 bench/run.py --only probe --runs 10
python3 bench/run.py --compare bench/results/v0.3.0-base.json
python3 bench/run.py --save v0.3.0
```

`--grizzly PATH` measures another build of the compiler; by default `target/release/grizzly` is used, and built when missing.

Each row reports the median time and its interquartile range, the ratio to C, the spread (the slowest run over the median), the peak resident memory, the size of the executable as built, the median of three builds from a clean folder and the lines of code (not blank and not only a comment). On Linux and macOS every run goes through `measure.c`, a small launcher built with `$CC` that times the program and reads its peak memory; Windows has no peak column.

| Row | Built with |
| --- | --- |
| `c` | `$CC -std=c11 -O2`, the reference of every ratio |
| `grizzly` | `grizzly build --release` (every check on), with the same `$CC` |
| `cpp` | `$CXX -std=c++20 -O2` (`clang++`, else `g++`) |
| `rust` | `rustc -C opt-level=3 -C overflow-checks=off`, Rust's default release mode |
| `rust-checked` | the same with `overflow-checks=on`, the closest to Grizzly's guarantees |
| `go` | `go build` |

## The programs

| Program | Measures |
| --- | --- |
| `hailstone` | integer arithmetic and its overflow checks |
| `loop_proven` | a loop whose positions the compiler proves, so its checks go away |
| `loop_runtime` | the same loop with positions known only at run time |
| `probe` | reading lines from a large input and counting their words |
| `ring_buffer` | a fixed-size buffer of bytes with wrapping positions |
| `modules` | hailstone with its step in a second module or file: what a program of several files costs |
| `print_heavy` | hailstone printing a line per start: formatting numbers and buffered output |
| `startup` | nothing: the cost of starting a process in each language, short on purpose |

## The evaluation of a stage

Outline, completed with the evaluation itself: at the end of every stage, `bench/evaluate.py` runs this suite with peak memory, size, build time and spread, the safety set (`bench/safety/`) and the diagnostics case, counts the checks left in the generated C, and writes a report with the weak points of the stage.

## Before a milestone's pull request

Run the suite on `dev` and on the branch, on the same machine, and put the branch's table, compared with `dev`'s (`--save` on `dev`, `--compare` on the branch), in the pull request. Rows marked `slower` are explained or fixed.

## Adding a program

Make a folder in `programs/` named after the program, with `<name>.grz`, `<name>.c`, `<name>.cpp`, `<name>.rs`, `<name>.go` and `input.py`, which prints the input every version reads on standard input. A program made of several files keeps them in the same folder: every `.c`, `.cpp` and `.go` file there is built into its language's version, Rust finds its modules from `<name>.rs`, and a Grizzly program with a `main.grz` is built as a folder (see `programs/modules/`). Write each version the way an ordinary programmer of that language would, with the same algorithm and integer widths, and the same output. Each version should run for at least 100 ms. Add a program only when the compiler supports everything it uses.
