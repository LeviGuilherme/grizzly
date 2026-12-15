# Quickstart: checking generics and collections

Prerequisites: stable Rust, the Clang of the installation or `clang` on the `PATH`, Python 3.12; on Linux the sanitizer runtime.

1. `cargo test` runs `tests/etapa-1/` to `tests/etapa-4/` and `tests/book*/`, with warnings as errors and the sanitizers; every case passes on Linux, macOS and Windows in CI.
2. `grizzly test src/std` runs the library's own tests.
3. `python3 docs/tools/extract_cases.py --check` reports the cases of Chapters 1 to 18 up to date; `python3 docs/tools/check_grammar.py` parses every block of Chapters 15 to 18; `python3 docs/tools/check_highlighting.py` passes.
4. The `registry` of Chapter 15 prints the book's output for the book's input, with capacity 32 and with capacity 4 (SC-001).
5. `grizzly run wire` in the folder of Chapter 17 prints the book's output; `grizzly emit-c wire` shows one `push` per instance and no `void *` (SC-001, SC-004).
6. A program with two sensor types and `log(ref dyn Sensor)` shows one `log` and two tables in its C (SC-005).
7. `python3 bench/run.py` with the five new programs puts `List` push and index, the generic queue and the arena within 5% of C (SC-004); `performance.md` has one note per feature.
