---
id: 36
title: Integration tests are dependents of the package, and the fuzzing search is our own engine on Clang's coverage
status: accepted
date: '2026-12-20'
version: v0.5.0
subsystems: [compiler, runtime, tools, acceptance]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0036: Integration tests are dependents of the package, and the fuzzing search is our own engine on Clang's coverage

## Context

Chapter 20 promised three things that `grizzly test` did not do: the files of a package's `tests/` folder, which `grizzly new` already wrote, were never read; a test that receives bytes was `E0217`; and there was no `--fuzz` to look for the input that breaks such a test (FEAT-026). ADR-0030 also asked every integration round to attack the guarantees with fuzzing of the compiler and of the programs it makes, which was listed as not covered (IMP-044). The compiler stays one crate without dependencies (ADR-0002), and the three systems are supported from the first release (ADR-0005).

## Decision

- **Integration tests** (`modules`): under `grizzly test`, each `.grz` file of `tests/` is a module of its own package (`modules::TESTS`), named after its file, that imports the package by its name as a dependent would (`import wire.queue;`, and `import wire;` for a library's `lib.grz`), so it sees only what is `pub`; it also imports the package's own dependencies, the ones its `grizzly.toml` lists, and not theirs (BUG-022). Its tests are named `<file>.<function>` and run with the unit tests. A file named as a module of the package, or as the package, is `E0102`. `build`, `run` and `check` never read the folder.
- **A test that receives bytes** (`sigs`, `emit`): `@test` accepts one parameter list besides none, `(const u8[] data)`; any other is `E0217`, and so is `@trap` on such a test. The test program calls it through one function of a slice. Without `--fuzz`, the runner runs it with the empty input and with each file of `tests/inputs/<function>/`, in the order of their names, each in its own process with the sanitizers and one second of time, and stops at the first that fails, naming its file.
- **The search** (`rt/grz_fuzz.h`, `fuzz`): an engine of our own, in C under MIT-0, compiled only into the test program that `--fuzz` builds, with Clang's `-fsanitize-coverage=trace-pc-guard,trace-cmp`, the sanitizers outside Windows and optimization. It counts the hits of each edge in one byte, keeps an input when it reaches a bucket of an edge never seen (1, 2, 3, 4-7, 8-15, 16-31, 32-127, 128 and more), and changes inputs of the corpus with bit and byte changes, arithmetic, interesting values, insertions, deletions, copies, splices and the operands of the comparisons the runs made. The corpus starts with the empty input and the saved ones; inputs are at most `--max-len` bytes (4096). Before each run the input is copied into a file mapped in memory; `grizzly` supervises, and when the program stops (a trap, a false `assert`, a returned error, a report of the sanitizers) or makes no progress for a second (a hang), that input is the finding. It is run again alone, reduced by removing pieces of halving size while it fails the same way (the same trap and place, the same kind of report, or a hang), and saved as the next `NNN` of the test's folder. The command exits with 1 on a finding, 0 when `--seconds` pass first, and 2 on a usage error, also with a C compiler that is not Clang.
- **Fuzzing the compiler** (`tests/fuzz/fuzz.py`): the round's fourth front generates programs from a seed, centred on references (results, locals, `ref?`, slices, `&` arguments, an origin changed while a reference to it lives, loops, `break`, `defer`, `try`, lists and maps of both forms), and mutates the book's programs line by line. Four oracles: the compiler ends with 0 or 1 within ten seconds; an accepted program builds with warnings as errors; it runs under the address and undefined-behaviour sanitizers with no report (a trap is an answer); its development and release builds print the same and end the same way. A finding is reduced by deleting lines while it breaks the same oracle the same way, and is reported once per kind with its seed. The budget, 600 seconds by default, and the seed are written in the report.

## Alternatives Considered

- **Each file of `tests/` as a program of its own**: the package would be built once per file.
- **libFuzzer (`-fsanitize=fuzzer`)**: Apple's Clang does not ship it, and it brings its own `main`.
- **AFL++**: a third-party tool to install on every machine.
- **Random inputs without coverage**: they do not find the three bytes of the book's example in seconds.
- **The compiler fuzzer in Rust inside `tests/`**: it would weigh on every `cargo test`; Python is what the round already uses.

## Consequences

The book's example of Chapter 20 is found and reduced to its three bytes in under a second on Linux, and a hang is found and saved too. The first runs of the compiler fuzzer found two defects, BUG-020 (a value read through a reference refused with `E0509`) and BUG-021 (`x = x;` failing in the C compiler with warnings as errors), both fixed with their cases. `--fuzz` needs Clang; the saved inputs run with any C compiler. On Windows the search runs without the sanitizers, as every test does there.
