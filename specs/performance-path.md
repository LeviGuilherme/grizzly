# The performance path

The order in which Grizzly reaches the speed of C and Rust, and tasks at the level of Go, with every check on. `specs/roteiro.md` says in what order the compiler reaches the language of the book; this document says what happens to performance on the way and after it. It was decided by the owner on 2026-12-13 and is recorded in three decisions:

- [ADR-0017](../docs/adr/0017-performance-equal-to-c-and-rust-and-tasks-equal-to-go-are-pr.md): the goal and its measured steps.
- [ADR-0018](../docs/adr/0018-two-code-generation-paths-c-stays-and-llvm-ir-as-text-is-add.md): the C output stays, and LLVM IR as text is added, compiled by a pinned Clang.
- [ADR-0019](../docs/adr/0019-finish-in-rust-translate-faithfully-to-grizzly-then-build-th.md): finish in Rust, translate faithfully to Grizzly, build the new parts in Grizzly.

## The sequence in one table

| Step | Release | What it is | Compiler written in | Output |
| --- | --- | --- | --- | --- |
| Stages 3 to 9 | v0.3.0 to v0.9.0, then v1.0.0 | The language of the book, measured at every stage | Rust | C |
| Stage 10 | v1.1.0 | The compiler translated faithfully to Grizzly | Grizzly (Rust frozen as the oracle) | C |
| Stage 11 | v1.2.0 | The intermediate representation; the Rust compiler is removed | Grizzly | C |
| Stage 12 | v1.3.0 | Range analysis: checks proven impossible are removed | Grizzly | C |
| Stage 13 | v1.4.0 | The LLVM IR path | Grizzly | C and LLVM IR |
| Stage 14 | v1.5.0 | Task runtime performance against Go | Grizzly | C and LLVM IR |

None of stages 10 to 14 changes the language. Each one ends with a report in `bench/results/`.

## Where Grizzly stands today

From `bench/results/v0.3.0-study.md`: the ratio of the time to C's, 30 runs, median, on Linux x86_64 with Clang 18.

| Program | Grizzly | Rust | Rust with overflow checks | Go |
| --- | --- | --- | --- | --- |
| hailstone | 1.52 | 1.07 | 1.98 | 1.51 |
| loop_proven | 1.01 | 0.99 | 1.00 | 2.68 |
| loop_runtime | 1.06 | 1.36 | 1.37 | 1.41 |
| probe | 0.75 | 0.73 | 0.82 | 0.69 |
| ring_buffer | 1.05 | 0.84 | 1.00 | 4.70 |

What the study found, and what answers it:

| Finding | Where | Answer |
| --- | --- | --- |
| A check that stays in a tight loop keeps a branch the processor cannot predict | hailstone | IMP-012 (the choice computed without a jump, with the checks of the side taken tested where the sides meet), then the range analysis of stage 12 |
| Checks that an earlier comparison already makes impossible are still emitted | ring_buffer | IMP-005 and IMP-013 (stage 4: the checks of `ring_buffer` fall from 8 to 2 and those of `generic_queue` from 11 to 6, and both run within 5% of C), then stage 12 |
| The C compiler does not know what the compiler proved | everywhere | IMP-014 on the C path, measured and left off (ADR-0029), then the LLVM IR path of stage 13 |
| Nothing yet measures several modules, heavy printing, collections, tasks or the network | the suite | The suite grows with each stage (A1) |

## The goal and its steps

A program is equal to C when the ratio of the medians is at most 1.03, the spread of a run. The suite is equal when the geometric mean of the ratios is at most 1.00. C at `-O2` and Rust in its default release mode are the references of every program; Go is the reference of the programs that use tasks, channels and the network.

| When | Every program against C | Geometric mean against C | Tasks against Go |
| --- | --- | --- | --- |
| Today's floor (ADJ-001) | at most 1.5; 1.05 for a loop with proven indexes | - | - |
| v1.0.0, the end of stage 9 | at most 1.25 | at most 1.10 | measured, no target |
| Stage 12 | at most 1.10 | at most 1.03 | measured, no target |
| Stage 13 | at most 1.03 | at most 1.00 | measured, no target |
| Stage 14 | at most 1.03 | at most 1.00 | at least Go's throughput; at most Go's 99th percentile of latency and memory per idle task |

Three rules hold at every step:

1. No check is turned off to reach a number. A check that depends on data the program reads cannot be proven away; where it dominates a loop the step may be missed, and the report says so with the reason.
2. A step gates its release, never a pull request (ADR-0014). A release that misses its step ships only with the owner's decision recorded in its report.
3. The owner revises a step when its report arrives.

## Why this order

**The language first.** v1.0.0 is the complete language on the compiler that exists. The performance path does not hold it back.

**Measure from now.** A rule of the language that costs speed is cheap to change before its chapter closes and expensive after. So every stage measures what it adds.

**Translate before redesigning.** A translation that changes nothing can be proven: the two compilers must emit the same C. A translation mixed with a new design cannot.

**The representation before the analysis and the LLVM path.** Both read it. Building either on the typed tree would mean building it twice.

**The analysis before the LLVM path.** What the LLVM path tells the optimizer is what the analysis proved. Without it the second path would only repeat the first.

**Tasks last.** The scheduler exists since stage 7 and is correct by the book. Its tuning against Go uses everything before it, and is the work with the least certain result.

## Part A. While the compiler is in Rust (stages 3 to 9)

- **A1. The suite grows with every stage** (ADR-0014: a program joins when the compiler supports it). Stage 3: `command-parser`, `config-reader`, and the two programs of IMP-018 (several modules; heavy printing). Stage 4: `registry` and the generic queue, plus one program per collection that indexes, grows and looks up. Stage 6: `hex-dump`, `task-graph`, and a program built on pools and handles. Stage 7: `sensor-pipeline`, `counter-server`, and four task programs written also in Go: start and join many tasks, two tasks exchanging through a channel, one producer with many workers, many idle tasks (memory) (`bench/tasks/`, with a table against Go). Stage 9: a network server measured under load. The runner gains what those need: requests per second, latency percentiles and peak memory.
- **A2. A performance note in every stage's specification**: for each new feature, the C it becomes, its cost against hand-written C, and the checks it adds. A feature whose cost is not understood does not close its chapter. This is how collections (index checks), generics (one copy per type against `dyn`), closures (no hidden allocation), handles (the generation check) and tasks keep the door open.
- **A3. The proofs on the typed tree**, as scheduled: IMP-012 (v0.3.0), IMP-005, IMP-013 and IMP-014 (v0.4.0). The step "end of stage 9" of the goal depends on them.
- **A4. Stage 7 decides how the scheduler is built**, in a decision record of its own, inside what Chapter 26 fixes: one run queue per thread with stealing; the switch between tasks (a few lines of assembly per target in the runtime, or the system's context functions); how a time slice ends on each system; how a task waiting for the network yields its thread (epoll, kqueue, completion ports); how the address range of a stack is reserved. Stage 7 is accepted by the book as always; its numbers against Go are measured and reported, without a target yet.
- **A5. Translation readiness.** The Rust compiler keeps to constructs with a direct Grizzly equivalent: structs, enums with data, `Vec`, `HashMap` and `String` used as `List`, `Map` and `Text`, plain functions and methods, explicit errors; no trait objects where an enum does, no lifetimes in data structures, no macros of its own. `tests/architecture.rs` keeps the phase table, which becomes the module order of the translation. Each stage's review checks this.
- **A6. A report per release** in `bench/results/`, as today, now with the step of the goal that applies and whether it was reached.

## Where v1.0.0 stands

v1.0.0 follows v0.9.0: the complete language of the book, built by the Rust compiler on the C path, with the first step of the goal measured and reported. Stages 10 to 14 are the releases after it, and none of them changes the language.

## Stage 10. The compiler in Grizzly (v1.1.0)

- **What comes in.** Every module of the compiler written in Grizzly, in phase order: `span`, `diag`, `types`; `lexer`, `ast`, `parser`, `modules`; `sigs`; `check`, `tast`, `patterns`, `borrow`, `bounds`; `emit`; `driver`. The runtime stays the C header. The tools around it (`fmt`, `test`, `doc`, `lsp`, `fix`) are translated in the same way.
- **How it is proven.**
  1. Equivalence: for every case of the acceptance suites of stages 1 to 9, the Grizzly-written compiler and the Rust compiler emit the same C, byte for byte, and the same diagnostics (code, file, line, column and text). A harness runs both and compares.
  2. Fixed point: the Rust compiler builds the Grizzly source (G1); G1 builds it again (G2); G2 builds it again (G3); the C of G2 and of G3 are identical.
  3. The suites of all stages pass with the Grizzly-written compiler on Linux, macOS and Windows, with the sanitizers.
  4. Compile time and peak memory against the Rust compiler are measured on the compiler's own source and recorded; the compiler becomes the largest program of the performance suite.
- **Bootstrap.** Each release publishes the compiler's generated C as a single unit. A build from source compiles that C, then compiles the source with the result, and checks the fixed point. CI does the same on the three systems.
- **Tests.** The acceptance suite runner and the unit tests move to `grizzly test`.
- **Rule.** No language change is made to ease the translation without going through the book first (ADR-0004). What the translation finds hard is the stress test EPIC-010 asks for, and is reported.
- **Done when**: the three proofs hold, the release is built by the Grizzly-written compiler, and the Rust compiler is frozen.

## Stage 11. The intermediate representation (v1.2.0)

- **What comes in.** A representation between the typed tree and emission, one function at a time, built after the ownership check (which stays on the typed tree, ADR-0011).
- **What it must have.** Types on every value; every check as an instruction of its own (`bounds`, `overflow`, `div`, `convert`, `shift`) with its source position, so an analysis can remove it; moves and clean-ups written out; the trap as an exit that never returns; what ownership proves attached to each reference (no aliasing, read-only, never null); a source position on every instruction; a text form with a stable print (`grizzly emit-ir`) and a verifier that runs in every test build.
- **Shape to decide in that stage's plan.** The recommended starting point is structured control flow (blocks, `if`, loops and `switch` as regions, not a free graph of jumps): the emitted C stays readable, with the names and the `#line` of ADR-0003, and LLVM IR is still simple to produce from it. The alternative, a graph of basic blocks in single-assignment form, suits the analyses better and the readable C worse. The choice is a decision record of stage 11.
- **Emission.** The C emitter reads the representation and no longer the typed tree. The emission profile, the left-to-right evaluation order and the debugger behaviour are kept.
- **How it is proven.** Every suite passes; the outputs and traps (kind, file and line) of every program are unchanged; the emitted C still compiles with `-Wall -Wextra -Werror` and the sanitizers; no row of the performance table is slower; the debugger test passes. Compile time is measured.
- **Rust compiler removed** in this release (ADR-0019).

## Stage 12. Range analysis over the representation (v1.3.0)

- **What comes in.** For each value, the range it can have and what it is known to be smaller than (an index below a length), through branches, loops with a counted variable, `% len`, earlier comparisons, ranged types and `where` contracts (stage 3, which give ranges at function boundaries for free), and a summary per function taken from the signature table, so the analysis stays local to a function (ADR-0001).
- **What it removes.** Every check proven impossible: index, overflow, division, conversion and shift. What it cannot remove it tries to move: out of the loop when the loop's bounds decide it.
- **What stays visible.** `grizzly check --traps` (FEAT-044) lists each check left and why the proof failed, so the promise "can always be seen and avoided" grows with the analysis.
- **How soundness is kept.** A removed check is a claim. A verification build keeps every removed check as a trap of a kind of its own and runs all suites: one that fires is a compiler defect. A differential fuzzer compares programs built with and without removal: same output, same trap, same line.
- **How it is proven.** The report counts the checks left in each program of the suite, before and after, and the step of the goal for stage 12.

## Stage 13. The LLVM IR path (v1.4.0)

- **What comes in.** A second emitter that writes LLVM IR as text from the representation, one module for the whole program in release builds, and the driver's option to choose the path. Clang compiles it with the runtime, which stays the same C header, compiled by the same Clang and optimized together with the program so its functions are inlined.
- **What it tells the optimizer.** No aliasing on references and owned values; never-null and the valid size of what a reference points to; read-only and pure functions (`@pure`, stage 6); the proven range of a value; arithmetic proven not to overflow marked as such, which is what lets loops be vectorized; the overflow operations of LLVM for the checks that stay; the trap as cold and never returning; no unwinding anywhere.
- **Debugging.** Debug information in Grizzly terms: types, variables and lines as written, which is FEAT-058.
- **The pinned Clang.** One version, named in the compiler. The installers download it on the three systems into the installation (ADR-0009 amended here; on macOS Apple's command line tools are still needed for the system libraries and the linker). With another Clang the driver uses the C path and says so. Moving to a newer version is a planned item that runs every suite and the performance suite.
- **How it is proven.** Every suite passes on both paths with the same outputs and traps; the sanitizers; the debugger test; a differential fuzzer between the two paths; the performance table with a row per path.
- **Which path is the default** is decided by the owner with that table: the recommendation is the LLVM path for release builds on the host systems once no program is slower than on the C path, and C for development builds, GCC, the microcontrollers and whenever the pinned Clang is absent.
- **Whether it is built** is decided by the owner with the report of stage 12 (decided on 2026-12-20): the path is built if that report leaves a gap to the goal that the C path cannot close. If the C path already reaches the step of this stage, the path is not built.
- **After it.** A build guided by a profile of a real run, as one command, is evaluated with numbers before it is promised.

## Stage 14. Task runtime performance (v1.5.0)

- **What comes in.** Work on the scheduler of stage 7, guided by the task programs of the suite against Go: the cost of starting and joining a task, of a channel exchange (handing the value straight to a waiting task), of waking a task from the network (asking the system for many events at once), of stealing work; the memory of an idle task, where the stack computed by the compiler is the advantage over a stack that grows; time slices that do not slow tight loops.
- **What Grizzly has in its favour.** No collector, so no pauses; no check at function entry for stack growth where the stack is computed; data races refused at compile time.
- **What it has against it.** Go's scheduler has years of tuning (the book says so in Chapter 26). The goal is reached by measuring, not by design alone.
- **How it is proven.** The last row of the goal: throughput at least Go's, 99th percentile and memory per idle task at most Go's, on the suite's task and network programs. Chapter 26's comparison table is revised only with these numbers.

## What each stage hands to the next

| From | To | What |
| --- | --- | --- |
| Stages 3 to 9 | Stage 10 | A compiler written only in constructs Grizzly has, the phase table as the module order, and acceptance suites that become the equivalence cases |
| Stage 10 | Stage 11 | A compiler that builds itself, with its own source as the largest program of the performance suite |
| Stage 11 | Stage 12 | Every check as an instruction with a position, and a verifier |
| Stage 12 | Stage 13 | The proven ranges, the checks that stay, and the verification build |
| Stage 13 | Stage 14 | Whole-program optimization of the scheduler and of the code that calls it |

## Risks

| Risk | Where it shows | What is done |
| --- | --- | --- |
| A step of the goal is not reached | Any report | Reported with the reason; the owner revises the step or schedules the work |
| The translation finds the language hard for a large program | Stage 10 | The finding goes to the book first; no private workaround in the compiler |
| The two compilers disagree on a case | Stage 10 | The equivalence harness names the case; the Rust compiler is the oracle |
| The representation makes the emitted C unreadable | Stage 11 | Structured control flow is the starting point; readability is part of the acceptance |
| A removed check was needed | Stage 12 | The verification build and the differential fuzzer; such a case is a compiler defect of the highest severity |
| LLVM IR as text changes between Clang versions | Stage 13 | One pinned version; a move to another is planned work that runs every suite |
| The two paths behave differently | Stage 13 | Every suite on both, and a differential fuzzer between them |
| Go's scheduler cannot be matched | Stage 14 | Measured since stage 7; the comparison in Chapter 26 changes only with numbers |
| One maintainer | Everywhere | v1.0.0 does not depend on this path, and each stage is a release that stands on its own |

## What this document does not decide

Each of these is decided in the plan of its stage, with a decision record:

- How the scheduler is built (stage 7).
- The shape of the intermediate representation (stage 11).
- The name of the option that chooses the path, and which path is the default (stage 13).
- The pinned version of Clang and where the installers download it from on Linux and macOS (stage 13).
- Whether a build guided by a profile becomes a command (after stage 13).

## What was considered and refused

- A native code generator, a rewrite of an existing optimizing compiler, LLVM linked into the compiler, Clang inside the Grizzly executable, and emitting Rust instead of C: ADR-0018.
- A mode without checks, and tasks compiled as state machines: ADR-0017.
- Building the new parts in Rust first, or translating and redesigning together: ADR-0019.
