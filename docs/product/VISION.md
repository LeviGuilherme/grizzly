# Grizzly

Grizzly is a systems and embedded programming language that is written like C and checked like Rust, for people who write firmware, long-running services and system tools. Programs keep the look and the cost of C, and the compiler proves before they run that they do not use freed memory, do not leave the bounds of an array and have no data races.

## Problem

People who program close to the hardware have to choose. C gives full control, a small language and a compiler on every chip, but memory defects (use after free, out-of-bounds access, data races between tasks and interrupts) are found only by long testing and careful review, and they often surface weeks after release. Rust removes those defects, but it is a large language that is hard to learn, its lifetime annotations spread through the code, and it does not reach every chip that has a C compiler. Go makes concurrency natural, but its garbage collector and runtime rule it out for firmware and for programs with a fixed memory budget.

Teams cope today by writing C with sanitizers, static analyzers and coding standards, or by moving the parts they can to Rust and keeping C for the rest.

## Target Users

- **Embedded and firmware developers (primary).** They build products on microcontrollers such as the ESP32-S3 and the Arduino Uno. They want memory with a known size, the stack of each task checked, and no data shared without protection between tasks and interrupts. What gets in their way: defects that reset a board without explanation, and toolchains that need Makefiles, headers and vendor tools.
- **Hobbyists programming a board.** They want one command to build and flash, logic tested on the computer before it goes to the board, and an error message with file and line.
- **Systems and service developers.** They write command-line tools, long-running services and programs that coordinate tools and network services. They want no collector pauses, no memory defect that appears after weeks, and one small executable.
- **Teams maintaining C code.** They want to replace one module at a time, with the rest untouched and no adaptation layer.
- **Students.** They want a small language with error messages that teach how a computer works.

## Value Proposition

- The syntax, the control over every byte and the reach of C: the compiler emits readable C11, so Grizzly runs wherever a C compiler exists.
- The memory and concurrency guarantees of Rust, proved at compile time, without lifetime annotations: a single owner, references with two rules, and pools with handles.
- Tasks and channels as the natural way to split work, as in Go, and one command for everything (`build`, `run`, `test`, `fmt`, `emit-c`).
- Checks that are never turned off: a runtime check exists only where the proof is impossible, it stops the program with a located trap, and it can always be seen and avoided.
- Gradual adoption: a Grizzly module calls and is called by existing C code, with no cost at run time.

## Business Model

Open source with no revenue for now. The compiler is licensed under FSL-1.1-ALv2 and the runtime that is embedded in compiled programs under MIT-0, with a trademark policy and a contributor agreement. A future source of revenue (support, commercial licences or services) is an open question.

## Success Metrics

- Every practice program of the book runs as the book shows, line by line, and every example is accepted or refused with the error code and line the book shows: one stage of the implementation roadmap per release, all nine by v1.0.0.
- The acceptance suite of each stage passes, also with the C compiler's memory error detectors on.
- The C emitted compiles without warnings under `-Wall -Wextra`, and no undefined behaviour is reachable from a program that compiles.
- The cost of the always-on checks, measured on the programs of stages 1 and 2 against the same code in C, stays within the target the risk prototype sets.
- A blink program and a serial echo for the Arduino Uno fit the chip, with a size close to the same program in C.

## Scope

The complete language and toolchain described by the book *The Grizzly Language* (`docs/src/`), delivered in the nine stages of `specs/roteiro.md`:

1. **Core**: primitive types, arrays, structs, functions, control flow, modules of a simple program, `std.io`, located traps, `wrap` and `sat` arithmetic, C emission with `#line`.
2. **References and single owner**: slices, `str`, `ref` and `const ref`, moves, methods, named arguments.
3. **Cases and errors**: enums with data, exhaustive `switch`, optionals, error unions, `try`, `defer`, contracts, ranged types, `@test`, `grizzly test` and `grizzly fmt`.
4. **Generics and collections**: generics, interfaces, `dyn`, `List`, `Text`, `Map`, arenas and `mem.heap`.
5. **Packages and tools**: `grizzly.toml`, dependencies and lock file, `vendor`, integration tests, fuzzing, `grizzly doc`, `grizzly lsp`, `grizzly fix`, `--watch`.
6. **Closures and pools**: function types, closures, iterators, pools and handles, `Drop`, `Linear`.
7. **Tasks**: task groups, channels, `select`, atomics, mutexes with lock order, stack analysis, the `deadlock` trap, supervised groups.
8. **Hardware and C**: ESP32-S3 and Arduino Uno targets, `unsafe`, `std.hardware`, `import c`, `@export`, compile-time functions, type reflection.
9. **Library and publishing**: `grizzly publish`, benchmarks, `std.net`, `std.tls`, `std.http`, `std.process`, `std.serial`, `std.crypto`, `std.json`.

Around the language: the book in four languages, a self-hosted compiler rewritten in Grizzly after stage 6, and the three-piece system the book builds (the `probe` bench instrument, the `wire` protocol and the `ranger` conductor).

## Non-Goals

- No garbage collector and no mandatory runtime; the heap is optional and every allocator is passed explicitly.
- No macros.
- No lifetime annotations; what pools and single ownership cannot express is left to Rust or to `unsafe`.
- No native code generator: the compiler emits C11 and relies on an existing C compiler.
- Not aimed at operating system kernels, allocators or chips without a complete C11 compiler.
- No way to turn the always-on checks off in a section of code.

## Risks and Assumptions

- **The cost of always-on checks is acceptable.** Reduced by range analysis that removes checks the compiler can prove; measured by the risk prototype after stage 2.
- **The pools each function changes can be inferred**, including through `fn` values and interfaces. Checked by the risk prototype before stage 6; if not, chapters 24 and 26 change.
- **Programs fit small chips.** Checked by the prototype on the Arduino Uno before stage 8.
- **Stack analysis closes** with recursion and indirect calls. Checked by the prototype before stage 7.
- **The book and the compiler stay in step.** The book's code blocks are extracted as acceptance cases and checked against the grammar in CI, so a difference shows up the same day.
- **A single maintainer.** The scope is large; the stages keep each release usable on its own.

## Open Questions

- How the project will be funded or earn revenue, if at all.
