# Grizzly

Grizzly is a C-like systems programming language, as fast and light as C and as safe and robust as Rust, for people who write system tools, long-running services, firmware and the infrastructure of AI systems. Programs keep the look and the cost of C, and the compiler proves before they run that they do not use freed memory, do not leave the bounds of an array and have no data races.

## Problem

People who program close to the hardware have to choose. C gives full control, a small language and a compiler on every chip, but memory defects (use after free, out-of-bounds access, data races between tasks and interrupts) are found only by long testing and careful review, and they often surface weeks after release. Rust removes those defects, but it is a large language that is hard to learn, its lifetime annotations spread through the code, and it does not reach every chip that has a C compiler. C++ adds abstractions that cost nothing at run time, but it keeps every memory defect of C and has grown into one of the largest languages in use. Go makes concurrency natural, but its garbage collector and runtime rule it out for firmware and for programs with a fixed memory budget.

Teams cope today by writing C with sanitizers, static analyzers and coding standards, or by moving the parts they can to Rust and keeping C for the rest.

More and more of this code is now written by coding agents. An agent writes fast and makes mistakes, and in C its mistakes are memory defects that nobody may read closely enough to find. One answer is to prove every program in full: Rattle, a research language published in December 2026, asks for a written proof of what each function does and checks it down to the bytes of the executable, at the price of a proof language few people write, one platform and a heavy toolchain. Between full proofs and no guarantee at all there is room for a language whose compiler proves memory and concurrency safety by itself, and stops at a located trap whatever it cannot prove.

Grizzly is not alone in that room. Blood, a systems language published by Anomaly in December 2026, makes the same promise (ownership checked at compile time, no garbage collector, no lifetime parameters) and comes with a wide library and tools made for coding agents. It is in early pre-alpha: by its own account its ownership checker still accepts unsafe programs, part of its ownership rules and all of its contracts are checked only at run time, and it builds through LLVM for desktop, mobile and WebAssembly targets, with no microcontroller.

Grizzly does not look for a corner where the others are absent ([ADR-0049](../adr/0049-grizzly-is-a-general-systems-language-and-competes-head-on.md)). It is a general systems language that takes on C, C++, Rust, Go, Blood, Rattle and whoever comes next on speed, size, safety and robustness, and every claim it makes has a public number that anyone can run again ([ADR-0050](../adr/0050-every-claim-of-the-message-has-a-public-number.md)).

## Target Users

- **Systems and service developers (primary).** They write command-line tools, long-running services and programs that coordinate tools and network services, today in C, C++, Rust or Go. They want no collector pauses, no memory defect that appears after weeks, the speed of C and one small executable.
- **Embedded and firmware developers (primary).** They build products on microcontrollers such as the ESP32-S3 and the Arduino Uno. They want memory with a known size, the stack of each task checked, and no data shared without protection between tasks and interrupts. What gets in their way: defects that reset a board without explanation, and toolchains that need Makefiles, headers and vendor tools.
- **Hobbyists programming a board.** They want one command to build and flash, logic tested on the computer before it goes to the board, and an error message with file and line.
- **Teams maintaining C code, and programmers of any C-like language.** The teams want to replace one module at a time, with the rest untouched and no adaptation layer. The programmers want to be productive in days, with the syntax they already read.
- **Students.** They want a small language with error messages that teach how a computer works.
- **People who build AI systems.** They write the infrastructure under models (inference on servers and on small chips, model servers, tools for agents) in C, C++, Rust and Go, and they run code that coding agents write. They want that code to be safe to run without anyone writing proofs, and errors a tool can read and act on.

## Value Proposition

- The syntax, the control over every byte and the reach of C: the compiler emits readable C11, so Grizzly runs wherever a C compiler exists.
- The memory and concurrency guarantees of Rust, proved at compile time, without lifetime annotations: a single owner, references with two rules, and pools with handles.
- Tasks and channels as the natural way to split work, as in Go, and one command for everything (`build`, `run`, `test`, `fmt`, `emit-c`).
- Checks that are never turned off: a runtime check exists only where the proof is impossible, it stops the program with a located trap, and it can always be seen and avoided.
- The speed of C and Rust with the checks on, and tasks that handle work as well as Go's: a goal reached in measured steps ([ADR-0017](../adr/0017-performance-equal-to-c-and-rust-and-tasks-equal-to-go-are-pr.md)), by proving checks away and telling the optimizer what the compiler proved, never by turning a check off.
- Measured in public: the same programs and the same classic defects in Grizzly, C, C++, Rust, Go and Blood, built and timed the same way at the end of every stage, with the results published as they are, including where Grizzly is behind.
- A short way in for anyone who writes a C-like language: declarations, operators, control flow, structs and functions are written as in C, with no macros and no headers, so a programmer of C, C++, C#, Java, Go or JavaScript reads Grizzly on the first day. The new rules are few (a single owner, references with two rules, pools), and every refusal of the compiler names the file, the line and the reason.
- An easy migration from C: a project moves one module at a time, with the rest untouched. A Grizzly module calls and is called by existing C code, with no adaptation layer and no cost at run time, and the output is readable C11 built by the project's own C compiler.
- A language that coding agents write safely: small and stable rules with no macros, diagnostics and traps with stable codes that a tool can read and apply, and a located trap as the net under whatever the compiler cannot prove. Grizzly aims to be a reference for AI systems on two fronts: code written by agents is safe to run without writing proofs, and Grizzly is a good language for the infrastructure of AI itself.

## Business Model

Source-available, with no revenue for now ([ADR-0056](../adr/0056-grizzly-is-source-available-and-does-not-call-itself-open-so.md)). The compiler is licensed under FSL-1.1-ALv2, which allows any use except a competing commercial product or service and turns each release into Apache-2.0 two years after it is published, and the runtime that is embedded in compiled programs under MIT-0, with a trademark policy and a contributor agreement. A future source of revenue (support, commercial licences or services) is an open question.

## Success Metrics

- Every practice program of the book runs as the book shows, line by line, and every example is accepted or refused with the error code and line the book shows: one stage of the implementation roadmap per release, all nine by v1.0.0.
- The acceptance suite of each stage passes, also with the C compiler's memory error detectors on.
- The C emitted compiles without warnings under `-Wall -Wextra`, and no undefined behaviour is reachable from a program that compiles.
- The cost of the always-on checks, measured on the programs of stages 1 and 2 against the same code in C, stays within the target the risk prototype sets.
- The performance suite reaches each step of ADR-0017 at its release: at v1.0.0 every program in at most 1.25 times the time of the same program in C; after the LLVM IR path every program in at most 1.03 times, with a geometric mean of at most 1.00, against C and against Rust; after the task runtime work, at least Go's throughput and at most its 99th percentile of latency and its memory per idle task.
- In the safety set of the stage evaluation Grizzly stops every defect at compile time or at its line, and no language of the suite stops more; in the performance suite no language of the suite is ahead of Grizzly by more than the noise once the performance path is complete. Blood is measured from v0.7.0 on (IMP-083).
- A public migration of an existing C project to Grizzly, one module at a time, with the lines changed, the time it took and the defects the compiler found published next to the performance suite (IMP-085); a guide in the book for people who come from C and from the other C-like languages (FEAT-111); and a public page with the same code in those languages and in Grizzly side by side, every pair built and checked in CI (FEAT-113).
- A blink program and a serial echo for the Arduino Uno fit the chip, with a size close to the same program in C.
- A public study measures the same set of tasks written by coding agents in Grizzly, C and Rust: how many programs compile at the first try, how many runs it takes to pass the tests, and how many memory defects reach run time. The method and the results are published next to the performance suite.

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

v1.0.0 is the complete language: the nine stages, built by the compiler written in Rust, on the C output.

After v1.0.0, the performance path of `specs/performance-path.md`, five stages that change nothing in the language ([ADR-0019](../adr/0019-finish-in-rust-translate-faithfully-to-grizzly-then-build-th.md)):

10. **The compiler in Grizzly**: a faithful translation, proven by emitting the same C as the Rust compiler and by building itself to a fixed point.
11. **Intermediate representation**: between the typed tree and emission, with every check written out.
12. **Range analysis**: checks proven impossible are removed; the ones left are listed with the reason.
13. **LLVM IR path**: a second output, as text, compiled by a pinned Clang, carrying what the compiler proved ([ADR-0018](../adr/0018-two-code-generation-paths-c-stays-and-llvm-ir-as-text-is-add.md)).
14. **Task runtime performance**: the scheduler measured against Go and brought to its level.

Around the language: the book in four languages and the three-piece system the book builds (the `probe` bench instrument, the `wire` protocol and the `ranger` conductor).

## Non-Goals

- No garbage collector and no mandatory runtime; the heap is optional and every allocator is passed explicitly.
- No macros.
- No lifetime annotations; what pools and single ownership cannot express is left to Rust or to `unsafe`.
- No native code generator and no optimizer of its own: the compiler emits C11, and after stage 13 also LLVM IR as text, and relies on an existing C compiler. LLVM is never linked into the compiler.
- No output in another safe language: the compiler does not emit Rust.
- No functions of a special kind for waiting, and no tasks compiled as state machines: a task is any function with its own stack (Chapter 26).
- Not aimed at operating system kernels, allocators or chips without a complete C11 compiler.
- No way to turn the always-on checks off in a section of code.

## Risks and Assumptions

- **The cost of always-on checks is acceptable.** Reduced by range analysis that removes checks the compiler can prove; measured by the risk prototype after stage 2.
- **The pools each function changes can be inferred**, including through `fn` values and interfaces. Checked by the risk prototype before stage 6; if not, chapters 24 and 26 change.
- **Programs fit small chips.** Checked by the prototype on the Arduino Uno before stage 8.
- **Stack analysis closes** with recursion and indirect calls. Checked by the prototype before stage 7.
- **The book and the compiler stay in step.** The book's code blocks are extracted as acceptance cases and checked against the grammar in CI, so a difference shows up the same day.
- **The performance goal is reachable.** Equal to C and Rust depends on proving checks away; a check on data the program reads cannot be proven, and where it dominates a loop the goal may be missed there. Equal to Go depends on a scheduler that Go has tuned for years. Each step is measured, and a missed step is reported with its reason and decided by the owner.
- **The translation to Grizzly is faithful.** Proven by identical output and a fixed point; if the language is hard to use for a program of that size, the book changes first.
- **A message that takes on every language is held to its numbers.** A claim the suite does not show is a claim against Grizzly. The README shows the latest evaluation as it is, and each weak point it lists gets a cause and a proposal (ADR-0022).
- **A single maintainer.** The scope is large; the stages keep each release usable on its own, and v1.0.0 does not wait for the performance path.

## Open Questions

- How the project will be funded or earn revenue, if at all.
- Whether the speed step of v1.0.0 moves towards equality with C (ADJ-018), and the order of the stage 9 library against what other languages already ship (ADJ-019).
