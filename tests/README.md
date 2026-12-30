# Acceptance suite

The runner is `tests/suite.rs`: `cargo test` runs every case, once with the C compiler's warnings as errors, once more as an optimized build (`grizzly build --release`, also with warnings as errors) and, on Linux and macOS, once more with `-fsanitize=address,undefined`. `cargo test --test suite -- <filter>` runs only the cases whose path contains the filter, and `GRIZZLY_SKIP_SANITIZERS=1` skips the second run.

Each case is a `.grz` file, or a directory with `main.grz` when the case uses several modules. The directives are comments at the top of the entry file.

## Folders

- `pass/`: the program compiles and runs. Checks the exit code and the standard output.
- `trap/`: the program compiles and ends with a run-time trap.
- `fail/`: the compiler refuses the program with the given error.
- `build/`: the program only has to compile (with warnings as errors and the sanitizers); it is not run. Used for book programs that wait for input or never end.
- `test/`: `grizzly test` runs the program's tests, once in the development build and once with `--release`, with warnings as errors; the runner turns the sanitizers on by itself on Linux and macOS. Checks the exit code and the runner's standard output, where the folder of the case does not count and, in the release build, the lines of an error path do not either. An `expect-error` checks the compiler's errors as in `fail/`, for what only `grizzly test` reads, such as the files of a package's `tests/` folder (`tests/inputs/` of a case holds the saved inputs of its tests that receive bytes).
- `fix/`: `grizzly fix` runs on a copy of the program, which must then equal `<case>.fixed` (a file for a program of one file, a folder of the same files otherwise); without a `.fixed`, no file may change. The exit code is 0 unless `expect-exit` says otherwise. One case per code `fix` knows (Chapter 34) and one where nothing is fixed.

## Cases from the book

`tests/book/` is generated from the complete programs of the book's chapters by `python3 docs/tools/extract_cases.py`; do not edit it by hand. The expected output and errors come from the console blocks that follow each program. CI runs the script with `--check` and fails when the folder is out of date with the book. `tests/book-en/`, `tests/book-fr/` and `tests/book-es/` hold the same programs from the translated books, with their strings and output in that language; `python3 docs/tools/book.py cases` writes them (it needs mdbook and mdbook-i18n-helpers).

## Directives

| Directive | Meaning |
| --- | --- |
| `// expect-exit: N` | The process exits with code `N` |
| `// expect-stdout:` | The following `// text` lines are the expected standard output, one per line. The block ends at the first blank line or line that is not a comment. Spaces at the end of a line and newlines at the very end of the output do not count, so a program that ends at a prompt matches the book's last line |
| `// expect-any-order` | The lines of `expect-stdout` may come in any order, because tasks write them; each one comes whole and as many times as it is there |
| `// file: name` | The following `// text` lines are a file of the folder the program runs in, as `sample.txt` of Chapter 21 |
| `// args: a "" b` | The arguments the program receives, one per word; `""` is an empty one |
| `// stdin:` | The following `// text` lines are written to standard input, one per line |
| `// expect-stderr:` | The following `// text` lines are the expected standard error, as for `expect-stdout`. A place is written without the folder of the case (`p07.grz:12`). In the release build, which keeps no error path, the lines that start with `  at ` or `  ... ` do not count |
| `// expect-trap: kind` | Exit code 101 and standard error contains `trap: kind`; `kind @ LINE` also asks for the line; `assert` stands for a false `assert`, whose standard error starts with `assert failed at` |
| `// test-args: ...` | In a `test/` case, the arguments after the file: a filter, `--list` |
| `// only-on: os` | The case runs only on that system (`linux`, `macos`, `windows`), for behavior that needs something of that system, such as `/dev/full` |
| `// target: esp32s3, atmega328p` | The case is for these chips, and not for the computer. In `fail/` the errors are the ones of `--target`. In `pass/` and `trap/` it runs in the emulator of each, in both kinds of build, when `GRIZZLY_BOARDS` names the folder with their toolchains (`GRIZZLY_BOARDS_REQUIRED=1` makes a missing one a failure), and is only checked otherwise |
| `// expect-error: E0000 @ L` | The compiler exits with code 1 and reports `E0000` on line `L` of the file |
| `// expect-build-error: CODE @ LINE` | In a `fail/` case, an error that only the build finds, as the stack of a task past the size it declares: `check` accepts the program, and `build` refuses it with and without `--release` |
| `// expect-errors: N` | In a `fail/` case, the compiler reports exactly `N` errors in all, so a refusal does not bring other errors in cascade |
| `// expect-no-check: kind @ L` | The C of the case (`grizzly emit-c`) has no check of that kind for line `L`: `bounds` (an index or a slice), `overflow` (`+`, `-`, `*`, negation) or `handle` (`Name[id]` of a pool). `L` may be `file.grz:L` for another module of a folder case. Checked before the case is built |
| `// expect-check: kind @ L` | The same check is in the C: the near miss that shows a proof needs its facts |

In a `fail/` case without `expect-errors`, the compiler may report additional errors, but the expected error must appear, and the C compiler must not be called (except with `expect-build-error`).

## Other runs

- `GRIZZLY_BIN=<path>` makes the suite and `tests/debugger.rs` use that `grizzly` instead of the one Cargo builds (the Candidate workflow runs them with the installed candidate). `GRIZZLY_DEBUGGER_REQUIRED=1` makes a missing debugger a failure.
- `tests/explain/<code>/` holds, for every error code, a program that gives it (`fail/`) and the same program fixed (`pass/`); a project file stands in for the program in the codes of packages. `tests/help.rs` checks them, and `python3 docs/tools/explain.py` turns them, with the line of Appendix C, into the text of `grizzly help <code>`. A `NOT_RUN` file names why an example is only shown (it needs a Git repository).
- `tests/lines.rs`, `tests/args.rs` and `tests/pipe.rs` hold what a case cannot: lines that are not valid UTF-8; the arguments `grizzly run` hands over, many, long and not valid, and paths with accents; and the command in a pipe whose reader went away.
- `tests/text_functions.rs` compares the functions of texts with the ones of Rust over generated texts, asks every letter of Unicode what it is, and searches the texts made to be slow.
- `tests/json.rs` runs every `fail/` case with `--format json` and holds it to the codes and lines of the text form; `tests/traps.rs` holds `grizzly check --traps` to the counts of `bench/evaluate.py`. `tests/watch.rs` edits a file under `grizzly check --watch` and waits for the second check. `tests/lsp.rs` talks to `grizzly lsp` through the protocol and checks each request the book names. `tests/editor.rs` asks the server about the names of every right program of the suite, the book, `bench/` and the integration program: each has a hover and a declaration, is offered where it is written (as the program is, with the rest of the line missing and right after the `.`) and is renamed with no error left; cut programs never stop the server, and the `fail/` cases give the errors of `grizzly check`. No failure is accepted. `cargo test` asks about one name in twelve; `GRIZZLY_EDITOR_ALL=1`, used by the `language-server` job of CI and by the integration round, asks about all, in about a minute with `--release`. `tests/editor_time.rs` times the server on a file of thousands of lines, alone, because `cargo test` runs the files one after the other. The three share the client in `tests/lsp_client/`. `tests/doc.rs` holds `grizzly doc --list` to the listing of Chapter 33, reads the pages it writes and the places of `W0001`.
- `tests/integration/pass/` holds the integration program, a case like any other: `inventory/app`, a program package, and `inventory/stock`, the library package it depends on, each with its `tests/` folder; `python3 tests/integration/round.py --save <version>` runs the integration round of a stage and writes `tests/integration/results/<version>-round-<N>.md` and `.json`. `tests/integration/load.py` keeps the service of `tests/integration/service/` busy with requests, some of which trap the task that takes them, and holds it to its answers, its memory, its threads and its end; `python3 tests/integration/load.py --seconds 60 --seed 1` runs it alone.
- `tests/initial_value.rs` writes the line `E0209` suggests in the place of the one with the error, for each kind of type, and compiles it; it does the same with the value `E0201` and `E0205` suggest for one of another type.
- `tests/fuzz.rs` holds `grizzly test --fuzz` to the book's example of Chapter 20, a hang and `--seconds`; its searches run only when the C compiler is Clang. `tests/fuzz/fuzz.py` is the compiler fuzzer of the integration round (IMP-044), and `python -m unittest discover -s tests/fuzz -p 'test_*.py'` tests its oracles. `tests/fuzz/drops.py` writes programs of moves, `take` and early exits, and compares when each value ends with a model of the rules of `Drop`; the round runs 10,000 of them. `tests/fuzz/owners.py` mixes owners and references at random, takes out what the compiler refuses and holds the rest to the sanitizers, to the release build and to the order in which a line is computed; `python3 tests/fuzz/owners.py --seconds 60 --seed 1` runs it alone.
- `tests/place.rs` runs a program that prints `process.executable()` through a link, from another folder, by a name with spaces and accents, and deletes or replaces its file while it runs. `tests/toolchain.rs` holds the search of the C compiler and `grizzly toolchain` to Chapter 34, with stand-in compilers and a folder in the place of the release (Linux and macOS; the installers' workflow does the real download on the three systems).
- `GRIZZLY_BOARD_SUITE=1`, which the suite sets for the cases of a chip, lets `main` end or give an error there and `std.io` write to the serial port (on the Arduino Uno it writes nothing, so a case says what it did with `assert`), and leaves the stack of `main` unchecked: a case can then say what it did. A program never sets it. `tests/boards.rs` holds what is not a case: the texts of numbers of the chips against the ones of the computer, a program that never ends answering in the emulator, and the size of the programs of `tests/boards/uno` against the same ones in C.
- `GRIZZLY_SUITE_TARGET=esp32s3` (or `atmega328p`) runs on that chip the `pass/`, `trap/` and `build/` cases written for the computer, in place of the suite: in the emulator of the ESP32-S3, with the output that the case has, and only compiled for the Arduino Uno. A case that asks for what the chip does not have (files, the heap, tasks, more memory) is left out, and the end of the run says how many are.
- `tests/schedules.rs` holds `grizzly test --schedules` and `--seed` to the tests of `tests/schedules/`: the ones that some order makes fail do, each seed repeats its order, the same on every system, and a test without tasks runs once.
- `tests/console.rs` runs `tests/console/ask.grz` in a real Windows console through `tests/console/console.ps1`, which types accented answers into it and reads the screen: the text shows as written and the console gets its code page back (BUG-024). It runs only on Windows, and uses `GRIZZLY_BIN` as the suite does.
- `tests/candidate/` holds the checks of the Candidate workflow (`.github/workflows/candidate.yml`), started on demand for a release candidate; `python -m unittest discover -s tests/candidate -p 'test_*.py'` tests them.

## Rules

- Tests check the code and line of the error, never the text of the message.
- An existing test is not changed to make it pass. If it is wrong, it is fixed together with the matching requirement.
- Every new rule of the language comes with a case in `pass/` and one in `fail/`.
- `tests/tasks/run.py` builds the runtime of the tasks (`src/rt/grz_sched.c`) with a C program of its own and runs each of its cases: tasks that answer each other, long loops, `select`, sleep, stop, the end of a stack and a deadlock. The `Tasks` workflow runs it on the three systems, on x86-64 and arm64, and with the sanitizers of addresses and of threads, when the runtime changes.
- `tests/tasks/repeat.py` runs each program of tasks of the suite many times in a row and compares every result; the same workflow runs it 1,000 times on Linux and 100 on macOS and Windows. `tests/tasks/fail_everywhere.py` puts the `main` of each program in a task of a supervised group and traps at each check it passes, one run for each: the task must end alone and leave nothing behind. The workflow runs it on Linux over the programs of stage 7. `tests/tasks/speed.py` times tasks and channels beside the same work in Go, and measures the memory of 10,000 tasks asleep.
