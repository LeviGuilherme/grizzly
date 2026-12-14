# Quickstart: checking cases and errors

Prerequisites: stable Rust, Clang on the `PATH`, Python 3.12; on Linux the sanitizer runtime (`libclang-rt-*-dev`).

1. `cargo test` runs `tests/etapa-1/` to `tests/etapa-3/` and `tests/book*/`, with warnings as errors and the sanitizers; every case passes on Linux, macOS and Windows in CI.
2. `python3 docs/tools/extract_cases.py --check` reports the cases of Chapters 1 to 12 up to date; `python3 docs/tools/check_grammar.py` parses every block of Chapters 9 to 12; `python3 docs/tools/check_highlighting.py` passes.
3. The `command-parser` of Chapter 9, built with `grizzly build`, prints the book's output for the book's input (SC-001).
4. The `config-reader` of Chapter 11 does the same, and a line with an error does not change `settings`.
5. A `main` that returns `ConfigError.File(fs.Error.NotFound)` writes the three lines of `contracts/diagnostics.md` and exits with 1.
6. `grizzly emit-c` of a function with `where percent <= 100` shows no overflow check for `percent * 2`, and of `read(table, slot)` with `Slot = usize in 0..8` no bounds check (SC-005).
7. `grizzly emit-c` of an enum with data shows a tag and a union, and of a `try` an `if` and a `return` (SC-004).
