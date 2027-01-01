# Performance suite

The same programs written in Grizzly, C, C++, Rust, Go and Blood, built and timed the same way, so every milestone and every release of Grizzly has its numbers. How it works: [docs/architecture/benchmarks.md](../docs/architecture/benchmarks.md); why: [ADR-0014](../docs/adr/0014-performance-is-measured-against-c-rust-and-go-outside-the-cr.md).

## Running

Needs Python 3.12 and Clang; C++ (`$CXX`, else `clang++`, else `g++`), Rust (`rustc`), Go and Blood are measured when installed. Blood is measured only at the version `run.py` pins (`BLOOD_VERSION`), on Linux and macOS: it is pre-alpha and breaks compatibility between versions, so its programs are written for one ([ADR-0051](../docs/adr/0051-blood-joins-the-performance-suite-and-the-safety-set-at-a-pi.md)). The Bench workflow installs it on demand (`blood: true`), and always for the evaluation of a stage (`evaluate: true`) and for a release.

```
python3 bench/run.py                         # build, check outputs, time 30 runs each
python3 bench/run.py --quick                 # build and check outputs only
python3 bench/run.py --only probe --runs 10
python3 bench/run.py --compare bench/results/v0.3.0-base.json
python3 bench/run.py --save v0.3.0
python3 bench/flags.py -- "-falign-loops=32"   # compare flags of the C compiler
python3 bench/places.py                      # Grizzly, C and Rust with the code at four places (Linux)
python3 bench/places.py --against <grizzly>  # a candidate and the previous release, in turns (Linux)
```

The time of a small loop can change by a fifth with the address where the linker puts it, and any change to a program or a compiler moves it. A difference that small between two versions is settled with `places.py`, which compares the means of four places, not with one build of each.

`--grizzly PATH` measures another build of the compiler; by default `target/release/grizzly` is used, and built when missing.

Each row reports the median time and its interquartile range, the ratio to C, the spread (the slowest run over the median), the peak resident memory, the size of the executable as built, the median of three builds from a clean folder and the lines of code (not blank and not only a comment). On Linux and macOS every run goes through `measure.c`, a small launcher built with `$CC` that times the program and reads its peak memory; Windows has no peak column.

| Row | Built with |
| --- | --- |
| `c` | `$CC -std=c11 -O2`, the reference of every ratio |
| `grizzly` | `grizzly build --release` (every check on), with the same `$CC` |
| `grizzly-exact` | the same, for the second Grizzly source of a program (`<name>.exact.grz`): only `task_idle` has one |
| `cpp` | `$CXX -std=c++20 -O2` (`clang++`, else `g++`) |
| `rust` | `rustc -C opt-level=3 -C overflow-checks=off`, Rust's default release mode |
| `rust-checked` | the same with `overflow-checks=on`, the closest to Grizzly's guarantees |
| `go` | `go build` |
| `blood` | `blood build`, its release mode with overflow checks on, for the same CPU as C (`BLOOD_CPU=generic`) |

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
| `registry` | the registry of Chapter 15 without prompts: a `List<Entry, 32>` of fixed texts, looked up by name for every line read |
| `generic_queue` | the generic queue of Chapter 17 with two element types: one copy of the code per type |
| `list_ops` | a `List<u32>` on the heap: growing, reading every position and taking from the middle |
| `text_build` | a `Text` on the heap built from words and numbers written with `format` |
| `iter_chain` | a chain of iterators over an array, with `filter`, `map`, `skip` and `limit`; C and Go write the loop by hand |
| `letters` | walking the letters of a text in several languages; C and C++ read each one by hand |
| `map_lookup` | a `Map<u32, u32>` on the heap: putting, looking up present and missing keys, and removing |
| `text_parts` | a text of settings in several languages, cut in lines and parts, trimmed, searched and changed with the functions of the library; C and C++ write the ones they do not have |
| `graph` | a graph in a pool that grows (Chapter 24): nodes that point to others by handle, walked, removed and walked again; the other languages write the handles by hand |
| `c_calls` | a function of C, in a file of its own, called for each number: what the call costs |
| `c_callbacks` | a function of the program that C calls for each number. Grizzly checks at each entry that the thread is the one of the program (Chapter 30) |
| `vector_dot` | the product of two slices of `f32`, in 8 lanes with a fixed order of the sum |
| `vector_sum` | the sum of vectors of `i32`: Grizzly and Blood check every lane, C does not |
| `quant_dot` | the product of two slices of `i8`, the step of a quantized network |

`c_calls` and `c_callbacks` have a folder `foreign` with the C that every version calls, compiled once for each with the same options, and `src/main.grz` in a package. They stay out of `places.py`, which builds each version by itself.

### The programs of tasks

`tasks/` holds programs that start tasks, written in Grizzly, Go and Blood: C has no tasks, so Go is the reference of their ratio (`/ Go`) and they have a table of their own, which `run.py` prints after the first one. They need Go, and are left out with a line that says so when it is not installed. A program there has `<name>.go`, `<name>.blood` (or `blood.missing`), `input.py` and `<name>.grz` or a `main.grz`.

| Program | Measures |
| --- | --- |
| `task_start` | starting short tasks and waiting for their results |
| `task_ping` | two tasks that pass a value back and forth through channels |
| `task_workers` | work shared by a few tasks through one channel |
| `task_idle` | many tasks asleep at the same time: the memory of each. Two Grizzly rows: `grizzly` with `task.group()`, where each task has a stack that grows and so a page at least, and `grizzly-exact` with `task.group_in(mem.heap)`, where each stack has the size the compiler added up (Chapter 26). The second is a choice the program makes, not what a group does by itself |
| `sensor_pipeline` | the pipeline of sensors of the book, without its pauses |
| `counter_server` | the counter server of the book: a task reads the commands, another holds the values |

## The evaluation of a stage

At the end of every stage, before its release candidate, the evaluation runs on Linux ([ADR-0022](../docs/adr/0022-every-stage-ends-with-an-evaluation-against-c-rust-c-and-go.md)):

```
python3 bench/evaluate.py --save v0.3.0      # writes bench/results/v0.3.0-evaluation.md and .json
python3 bench/evaluate.py --quick            # builds, checks outputs and classifies the safety set
python3 bench/evaluate.py --quick --show rust   # and prints what one version printed for each defect
python3 bench/safety.py                      # the safety table alone
```

The README's section "How Grizzly compares" shows the speed and safety tables of the latest evaluation as they are and is updated with each one ([ADR-0050](../docs/adr/0050-every-claim-of-the-message-has-a-public-number.md)).

It runs this suite, then the safety set: `safety/<defect>/` holds a program per language with one classic defect (overflow, index, use_after_free, null, uninitialized, div_zero, narrowing, data_race), each line of the defect marked `// defect`, built with the language's release settings and run with a limit of 10 seconds. Each version is `compile` (`compile, other line` when the first line the compiler names is not marked), `run, line` (stopped at run time, naming a marked line), `run` (stopped without naming it) or `silent`. `safety/many_errors/` holds three mistakes a compiler can see, and the report counts how many marked lines each compiler names in one build. It also times the incremental development build: `modules` built again after a change to its second module, in each language's way of building only what changed (Grizzly's package build, the step's object at `-O0 -g` and the link for C and C++, `rustc -C opt-level=0 -g -C incremental`, `go build` with its cache). The evaluation also counts the checks left in the C that Grizzly generates, per kind, and compares each program's ratio to C with the target of `docs/product/TECH_SPEC.md`.

The report ends with weak points, found by a fixed rule: Grizzly worse than C, or than the best of the other languages, by more than 5% and the noise; a defect Grizzly does not stop at compile time or at its line; a mistake it does not name; a program over its target; a program of tasks slower, or with a higher peak of memory, than Go or than the best of the others, which has no target. The session that runs it writes a cause and a proposal for each, and the owner decides which become backlog items. A weakness that comes from a deliberate choice is answered by proving more and checking less, never by dropping a check.

To add a defect, make a folder in `safety/` with `<name>.grz`, `<name>.c`, `<name>.cpp`, `<name>.rs`, `<name>.go`, `<name>.blood` and `input.py`. Write each the way an ordinary programmer of the language would, read the value that triggers the defect from standard input unless the defect is in the program's shape, and mark every line that holds it.

## The same code, side by side

`pairs/` holds the pieces that the site shows in Grizzly beside C, C++, Rust, Go and Blood ([the site](../docs/architecture/site.md)). `pairs/pairs.toml` names them in order, and eight of them are the defects of `safety/`.

```
python3 bench/pairs.py --check                 # builds and runs each piece and compares with outcomes.json
python3 bench/pairs.py --save                  # keeps what happened, after a change or a new compiler
python3 bench/pairs.py --check --only swap --partial   # one piece, with the compilers that are installed
```

To add one, make `pairs/<name>/` with a file for each language, at most 25 lines each, give it a title and a text in `pairs.toml`, mark the lines that differ with `// here` and the line of a defect with `// defect`, and run `--save`. Write each one as who uses the language writes. A language that cannot say it has the reason in `missing`.

## Before a milestone's pull request

Run the suite on `dev` and on the branch, on the same machine, and put the branch's table, compared with `dev`'s (`--save` on `dev`, `--compare` on the branch), in the pull request. Rows marked `slower` are explained or fixed.

## Adding a program

Make a folder in `programs/` named after the program, with `<name>.grz`, `<name>.c`, `<name>.cpp`, `<name>.rs`, `<name>.go` and `input.py`, which prints the input every version reads on standard input. A program made of several files keeps them in the same folder: every `.c`, `.cpp` and `.go` file there is built into its language's version, Rust finds its modules from `<name>.rs`, and a Grizzly program with a `main.grz` is built as a folder (see `programs/modules/`). The Blood version, `<name>.blood`, starts with `namespace <name>` and is built as the `main` of a package the runner makes. A program Blood cannot express has a `blood.missing` file instead, one line with the reason, which the run prints; no other language may be missing. Write each version the way an ordinary programmer of that language would, with the same algorithm and integer widths, and the same output. Each version should run for at least 100 ms. Add a program only when the compiler supports everything it uses.
