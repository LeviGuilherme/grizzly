# Implementation roadmap

The language is defined by the book, in `docs/src/`. This roadmap says in what order the compiler reaches it. There are nine stages. Each one covers a block of chapters and ends with a usable language.

## When a stage is done

A stage is done when three conditions hold:

1. **The practice programs of the block run as the book shows.** The terminal output is the book's, line by line.
2. **The examples of the block are accepted or refused as the book says.** An ordinary example compiles. An example marked "Não compila" (does not compile) is refused with the error code the book shows, on the line it shows. An example marked "Gera trap" (raises a trap) stops with the trap it shows.
3. **The stage's suite passes,** in `tests/etapa-N/`, also with the C compiler's memory error detectors on.

## The book is the test

The code blocks and terminal outputs of the book are extracted by a program and become acceptance cases. If the compiler and the book disagree, one of them is wrong, and the difference shows up the same day. The extractor arrives in stage 1, next to `docs/tools/check_grammar.py`, which already checks the shape of every block against the grammar of Appendix E.

When the difference shows a defect in the book, the book is fixed. When it shows a rule that cannot be met, the decision goes back to the author before any change.

## The stages

| Stage | Chapters | What comes in | Programs that must run |
| --- | --- | --- | --- |
| 1. Core | 1 to 4 | Primitive types, arrays, structs without methods, functions, control flow, modules of a simple program, `std.io`, traps `overflow`, `bounds`, `convert`, `div` and `shift`, `wrap` and `sat`, C emission with `#line` | `hello-world`, `hailstone` |
| 2. References and single owner | 5 to 8 | Slices, `str`, `ref` and `const ref`, the two rules of references, single owner and move, methods, named arguments, `rotl` and `rotr` | `probe`, `ring-buffer` |
| 3. Cases and errors | 9 to 12 | `enum` with data, exhaustive `switch`, `T?`, `T!E`, `try`, `defer`, `checked`, contracts with `where`, ranged types, `panic`. `@test`, `grizzly test` and `grizzly fmt` | `command-parser`, `config-reader` |
| 4. Generics and collections | 15 to 18 | Generics, interfaces, `extend`, `dyn`, `from`, `List`, `Text`, `Map`, arenas and `mem.heap`, text-to-number conversion | `registry`, and the `wire` queue |
| 5. Packages and tools | 13, 14, 19 and 20 | `grizzly.toml`, the `src` folder, dependencies and `grizzly.lock`, `vendor`, integration tests, `--fuzz`, `grizzly doc`, `grizzly lsp`, `grizzly fix`, `--watch` | The Chapter 13 program as a package, and the Chapter 19 tests |
| 6. Closures and pools | 21 to 24 | `fn` types, closures, `Closure<F, N>`, iterators, module pools, growing pools and struct pools, handles, `Drop`, `Linear` | `hex-dump`, `task-graph` |
| 7. Tasks | 25 to 28 | Groups, `spawn` and `start`, channels, `select`, `Atomic`, `Mutex`, lock order, stack analysis, trap `deadlock`, supervised groups, `--schedules` | `sensor-pipeline`, `counter-server` |
| 8. Hardware and C | 29 to 32 | ESP32-S3 and Arduino Uno targets, `unsafe`, `std.hardware`, format attributes, `import c` and the `.bind.toml` file, `@export`, several targets, functions that run at compile time, type reflection, `[options]`, `forbid`, `check --traps` | `uart-driver`, `heartbeat` |
| 9. Library and publishing | 33 and 34 | `grizzly publish`, `@deprecated`, `grizzly bench`, `std.net`, `std.tls`, `std.http`, `std.process`, `std.serial`, `std.crypto`, `std.vector`, `std.json` | The published `wire`, a network server, the `ranger` of Chapter 27 driving the `counter-server`, and the Chapter 33 demonstration on the board |

The book's practices build a system in three pieces: the bench instrument (`probe`), the protocol (`wire`) and the conductor (`ranger`), which operates the instrument at the request of a language model. The `ranger` uses `std.process` and `std.json`, so it only runs in full in stage 9, although the book introduces it in Chapter 27.

Chapters 13 and 14 appear in two stages. The modules of a simple program, with `import` and `pub`, belong to stage 1. Packages, with a project file and dependencies, belong to stage 5.

## Why this order

**The single owner comes early.** The book teaches it in Chapter 6, and almost everything after depends on it. Postponing it would mean redoing C emission.

**Generics before packages.** The book presents collections before generics, but `List<T, N>` is a generic underneath. So stage 4 groups Chapters 15 to 18, and packages are left to stage 5.

**Tests in stage 3.** `@test` does not depend on packages, and from stage 3 on the standard library is written in Grizzly and must be tested in Grizzly.

**Tools together with what they serve.** The language server and `grizzly fix` arrive in stage 5, when there is enough language for them to be worth it, and they grow with the following stages.

## The risk prototype

Some promises of the book can only be proved by the finished compiler. Four of them support late stages, and finding a blocker in stage 7 would be expensive. So, right after stage 2, there is a short, throwaway prototype that answers four questions:

| Question | How it is answered | What happens if the answer is bad |
| --- | --- | --- |
| How much do the always-on checks cost? | Measure programs of stages 1 and 2 against the same code in C | Review what range-based check elimination must reach |
| Can the pools each function changes be inferred? | A small analyzer over a subset with pools and calls, including through `fn` and interfaces | Review the rule of Chapters 24 and 26, before stage 6 |
| How much space does a program take on a small chip? | A blinking LED and a serial echo for the Arduino Uno, compared with the same program in C | Review what Chapter 30 promises about small chips |
| Does the stack analysis close? | The same analyzer, with recursion and indirect calls | Review what Chapter 26 promises about trap `stack` |

Another promise, trap `deadlock`, depends on the scheduler and can only be measured in stage 7.

The prototype does not become part of the compiler. What it delivers is a short report with the four answers, and the changes to the book they call for, decided by the author.

## After stage 9

v1.0.0 follows stage 9: the complete language, built by the compiler written in Rust, on the C output.

Then come five stages that change nothing in the language. They translate the compiler to Grizzly and bring programs to the speed of C and Rust, and tasks to the level of Go. The compiler is rewritten in Grizzly as a stress test of the language: a large program, with trees, tables and many modules, that shows whether pools and collections deliver what they promise.

| Stage | Release | What comes in | Done when |
| --- | --- | --- | --- |
| 10. The compiler in Grizzly | v1.1.0 | Every module of the compiler translated faithfully | It emits the same C and diagnostics as the Rust compiler for every case, and builds itself to a fixed point |
| 11. Intermediate representation | v1.2.0 | A representation between the typed tree and emission, with every check written out; the Rust compiler is removed | Every suite passes with unchanged outputs and traps, and no program is slower |
| 12. Range analysis | v1.3.0 | Checks proven impossible are removed, and the ones left are listed with the reason | The verification build finds no wrong removal, and the step of the goal is measured |
| 13. LLVM IR path | v1.4.0 | A second output, LLVM IR as text, compiled by a pinned Clang | Every suite passes on both paths with the same outputs and traps |
| 14. Task runtime performance | v1.5.0 | The scheduler of stage 7 measured against Go and tuned | The task programs reach Go's throughput, latency and memory |

The detail of each stage, the goal with its measured steps, and what stages 3 to 9 do on the way are in [performance-path.md](performance-path.md).

## Where everything is

- Stage 1 is detailed in `specs/001-nucleo/`, with the acceptance suite in `tests/etapa-1/`.
- The following stages get their own folder in `specs/` when their turn comes.
- The stages after the ninth are detailed in `specs/performance-path.md`.
- The earlier roadmap, written before the book, is in `docs/archive/roteiro.md`.
