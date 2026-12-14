# Performance suite

The same programs written in Grizzly, C, Rust and Go, built and timed the same way, so every milestone and every release of Grizzly has its numbers. How it works: [docs/architecture/benchmarks.md](../docs/architecture/benchmarks.md); why: [ADR-0014](../docs/adr/0014-performance-is-measured-against-c-rust-and-go-outside-the-cr.md).

## Running

Needs Python 3.12 and Clang; Rust (`rustc`) and Go are measured when installed.

```
python3 bench/run.py                         # build, check outputs, time 30 runs each
python3 bench/run.py --quick                 # build and check outputs only
python3 bench/run.py --only probe --runs 10
python3 bench/run.py --compare bench/results/v0.3.0-base.json
python3 bench/run.py --save v0.3.0
```

`--grizzly PATH` measures another build of the compiler; by default `target/release/grizzly` is used, and built when missing.

| Row | Built with |
| --- | --- |
| `c` | `$CC -std=c11 -O2`, the reference of every ratio |
| `grizzly` | `grizzly build --release` (every check on), with the same `$CC` |
| `rust` | `rustc -C opt-level=3 -C overflow-checks=off`, Rust's default release mode |
| `rust-checked` | the same with `overflow-checks=on`, the closest to Grizzly's guarantees |
| `go` | `go build` |

## Before a milestone's pull request

Run the suite on `dev` and on the branch, on the same machine, and put the branch's table, compared with `dev`'s (`--save` on `dev`, `--compare` on the branch), in the pull request. Rows marked `slower` are explained or fixed.

## Adding a program

Make a folder in `programs/` named after the program, with `<name>.grz`, `<name>.c`, `<name>.rs`, `<name>.go` and `input.py`, which prints the input every version reads on standard input. Write each version the way an ordinary programmer of that language would, with the same algorithm and integer widths, and the same output. Each version should run for at least 100 ms. Add a program only when the compiler supports everything it uses.
