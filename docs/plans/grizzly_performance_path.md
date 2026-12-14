---
plan_id: grizzly_performance_path
project: grizzly
title: Performance path
version: v0.3.0
status: completed
author: LeviGuilherme
created_at: '2026-12-14T02:42:49'
updated_at: '2026-12-14T03:25:00'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- FEAT-059
- EPIC-010
milestones:
- name: Decisions
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
- name: Product baseline
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
- name: Sequence
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
- name: Roadmap and backlog
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
- name: Checks and pull request
  done: true
  done_at: '2026-12-14'
  by: LeviGuilherme
status_log:
- at: '2026-12-14T02:42:49'
  by: LeviGuilherme
  status: draft
  note: Plan created
- at: '2026-12-14T03:14:13'
  by: LeviGuilherme
  status: draft
  note: Plan updated
- at: '2026-12-14T03:17:28'
  by: LeviGuilherme
  status: in_progress
  note: Approved by the owner on 2026-12-13; v1.0.0 is the end of stage 9.
- at: '2026-12-14T03:18:54'
  by: LeviGuilherme
  note: Milestone 'Decisions' completed
- at: '2026-12-14T03:20:49'
  by: LeviGuilherme
  note: Milestone 'Product baseline' completed
- at: '2026-12-14T03:20:50'
  by: LeviGuilherme
  note: Milestone 'Sequence' completed
- at: '2026-12-14T03:20:50'
  by: LeviGuilherme
  note: Milestone 'Roadmap and backlog' completed
- at: '2026-12-14T03:25:00'
  by: LeviGuilherme
  note: Milestone 'Checks and pull request' completed
- at: '2026-12-14T03:25:00'
  by: LeviGuilherme
  status: completed
  note: All milestones completed
---

# Performance path

Documentation plan. It records the owner's decision of 2026-12-13 about where Grizzly's performance comes from and in what order the work happens, and writes the sequence in full detail. It changes no code.

## 1. Goal and decisions

### Goal

Grizzly already promises C's control with every check on. The owner now sets a stronger goal: **programs as fast as the same program in C and in Rust, or faster, and tasks and request handling as good as Go's, or better**, with no check turned off. This plan writes that goal into the product baseline and documents the path to it:

1. Finish the compiler in Rust (stages 3 to 9), measuring every stage and keeping the door open for what comes after.
2. Translate that compiler faithfully to Grizzly.
3. Build, in Grizzly, the intermediate representation, the range analysis over it, the LLVM IR backend and the performance work on the task runtime.

### What the records already decide (found in discovery)

- **The suite exists.** `bench/` measures Grizzly against C, Rust and Go since ADR-0014, and every milestone carries its table. Today, after IMP-004, IMP-010, IMP-011 and IMP-017, Grizzly is between 0.75 and 1.52 times the time of C on the five programs, ahead of Rust with overflow checks on all of them (`bench/results/v0.3.0-study.md`).
- **The remaining gap is known.** A check that stays in a hot loop keeps a branch the processor cannot predict (hailstone, 1.52) and extra instructions (ring_buffer, 11% more). The answers are already backlog items: IMP-005 and IMP-013 (range proofs), IMP-012 (deferred traps), IMP-014 (pass proofs to the C compiler).
- **The concurrency model is defined by the book.** Chapter 26: a task is any function running with its own stack; tasks are spread over the threads of the operating system, many more tasks than threads; the scheduler switches tasks by time; the compiler computes the stack of each task, and where it cannot the stack grows inside a reserved address range. There are no functions of a special kind. So there is no model left to choose: what stage 7 decides is how the scheduler is built, and what this path adds is measuring it against Go.
- **The self-hosted compiler is already in the vision** (EPIC-010, after stage 9), and everything it needs arrives by stage 9: enums with data (3), `List`, `Text` and `Map` (4), pools (6), `std.fs` (2) and `std.process` (9).
- **FEAT-059** kept "LLVM IR as text" and "a native development backend" as ideas, with the note that the author stayed on C. This plan replaces that item: the LLVM IR path is now decided, and the native backend is dropped as a way to faster programs.

### Decisions to record

Each becomes a decision record (ADR-0017 to ADR-0019; the numbers follow ADR-0016 of the stage 3 branch).

**D1. Performance equal to C and Rust, and tasks equal to Go, are product goals (ADR-0017, amends ADR-0014).**

- "Equal" is measured by the suite of ADR-0014: a program is equal to C when the ratio of the medians is at most 1.03 (the spread of a run), and the suite is equal when the geometric mean of the ratios is at most 1.00.
- References: C at `-O2` and Rust in its default release mode for every program; Go for the programs that use tasks, channels and the network, where the measures are requests per second, the 99th percentile of the latency and the memory per idle task.
- The goal is reached in steps, each one measured and reported in `bench/results/`:

| When | Every program against C | Geometric mean against C | Tasks against Go |
| --- | --- | --- | --- |
| Today's floor (ADJ-001, from the risk prototype) | at most 1.5; 1.05 for a loop with proven indexes | - | - |
| v1.0.0: end of stage 9 (C backend, proofs of IMP-005, 012, 013, 014) | at most 1.25 | at most 1.10 | measured, no target |
| After the range analysis over the IR (stage 12, v1.3.0) | at most 1.10 | at most 1.03 | measured, no target |
| After the LLVM IR backend (stage 13, v1.4.0) | at most 1.03 | at most 1.00 | measured, no target |
| After the task runtime work (stage 14, v1.5.0) | at most 1.03 | at most 1.00 | at least Go's throughput, at most Go's 99th percentile and memory per idle task |

- No check is ever turned off to reach a number (VISION, Non-Goals). A check that depends on data the program reads cannot be proven away; where such a check dominates a loop the step may not be reached, the report says so with the reason, and the owner decides.
- The timing still never gates a pull request (ADR-0014). The steps gate a release: a release that misses its step ships only with the owner's decision recorded in its report.
- Alternatives: keep the ratio of ADJ-001 as the only target (does not match the owner's goal); allow an unchecked mode (breaks the vision); compare only against C (says nothing about Rust and Go, which the goal names).

**D2. Two code generation paths: C stays, LLVM IR as text is added; no native code generator (ADR-0018, amends ADR-0003 and ADR-0007).**

- The C11 output stays for good: GCC, the microcontrollers, `import c`, certified C compilers, and the bootstrap of the self-hosted compiler.
- A second path emits LLVM IR as text and hands it to Clang. It needs no library and no `unsafe`, keeps Clang's optimizer, and lets the compiler say what C cannot: no aliasing everywhere, proven ranges, arithmetic proven not to overflow, purity, and debug information in Grizzly terms (FEAT-058).
- The LLVM path works with one pinned version of Clang, because the text format changes between versions. The installers download that version on Linux, macOS and Windows into the Grizzly installation, where the driver already looks first; the person installs one thing and never calls Clang. Clang is downloaded at installation, not shipped inside the Grizzly executable or archive. ADR-0009 is amended when the path arrives; until then nothing changes in the installers.
- No native code generator, and LLVM's libraries are never linked into the compiler: a backend of our own would not match Clang's optimizer, and linking LLVM would end the build with only the language's own tools.
- Alternatives: a native backend emitting assembly (slower programs, three calling conventions to maintain); rewriting an existing optimizing compiler (millions of lines, no gain over using it); linking LLVM as a library (heavy dependency, C++ interoperability in the self-hosted compiler); staying on C only (cannot express what the compiler proves beyond `restrict` and assumptions).

**D3. The order: finish in Rust, translate faithfully, then build the new parts in Grizzly (ADR-0019, amends ADR-0002).**

- The Rust compiler is finished through stage 9 with the C backend only. The improvements already scheduled on the typed tree (IMP-005, IMP-012, IMP-013, IMP-014) stay in the Rust compiler, because they are translated with it.
- The translation changes nothing: the compiler written in Grizzly must emit the same C, byte for byte, and the same diagnostics as the Rust compiler for every case of every stage, and must reach a fixed point compiling itself. Mixing the translation with a redesign would lose that proof.
- The intermediate representation, the range analysis over it, the LLVM path and the runtime performance work are written once, in Grizzly.
- The Rust compiler is frozen as the oracle of the translation release and removed in the next one. From then on a build from source starts from the compiler's own generated C, published with each release, so it needs only a C compiler.
- Alternatives: build the IR and the LLVM path in Rust first (written twice, or a much larger translation); translate and redesign together (no equivalence proof); keep the Rust compiler for ever (two compilers to maintain).

### Points decided by the owner on 2026-12-13

| # | Point | Decision |
| --- | --- | --- |
| Q1 | When v1.0.0 comes | v1.0.0 is the complete language: the nine stages, on the Rust compiler and the C path, with the first step of D1 measured. Stages 10 to 14 are v1.1.0 to v1.5.0. |
| Q2 | Emitting Rust instead of C | Refused. Rust's speed comes from LLVM, which the C path and the LLVM IR path already reach; generated Rust would have to satisfy its borrow checker or fall back to raw pointers, which lose the aliasing facts; it compiles more slowly, and it gives up GCC, certified C compilers, small microcontrollers and direct `import c`. Recorded as an alternative in ADR-0018. |
| Q3 | Compiling tasks as state machines (code written as tasks, compiled as asynchronous code) | Dropped, not kept as an item: it would delay the language, and the stack computed by the compiler already gives the exact memory per task. Recorded as an alternative in the stage 7 scheduler decision when it is written, and in ADR-0017. |

### Points proposed here, approved with the plan

| # | Point | Proposal |
| --- | --- | --- |
| Q4 | The steps of the table in D1 | As written; each is revised by the owner when its report arrives. |
| Q5 | Where the detailed sequence lives | A new `specs/performance-path.md`, next to `specs/roteiro.md`, which gets the short table of stages 10 to 14 and a link. |
| Q6 | The Rust compiler after the translation | Frozen for one release as the oracle, then removed. |

## 2. Design: the sequence in detail

This is the content of `specs/performance-path.md`.

### Part A. While the compiler is in Rust (stages 3 to 9)

- **A1. The suite grows with every stage** (ADR-0014: a program joins when the compiler supports it). Stage 3: `command-parser`, `config-reader`, and the two programs of IMP-018 (several modules; heavy printing). Stage 4: `registry` and the generic queue, plus one program per collection that indexes, grows and looks up. Stage 6: `hex-dump`, `task-graph`, and a program built on pools and handles. Stage 7: `sensor-pipeline`, `counter-server`, and four task programs written also in Go: start and join many tasks, two tasks exchanging through a channel, one producer with many workers, many idle tasks (memory). Stage 9: a network server measured under load. The runner gains what those need: requests per second, latency percentiles and peak memory.
- **A2. A performance note in every stage's specification**: for each new feature, the C it becomes, its cost against hand-written C, and the checks it adds. A feature whose cost is not understood does not close its chapter. This is how collections (index checks), generics (one copy per type against `dyn`), closures (no hidden allocation), handles (the generation check) and tasks keep the door open.
- **A3. The proofs on the typed tree**, as scheduled: IMP-012 (v0.3.0), IMP-005, IMP-013 and IMP-014 (v0.4.0). The step "end of stage 9" of D1 depends on them.
- **A4. Stage 7 decides how the scheduler is built**, in a decision record of its own, inside what Chapter 26 fixes: one run queue per thread with stealing; the switch between tasks (a few lines of assembly per target in the runtime, or the system's context functions); how a time slice ends on each system; how a task waiting for the network yields its thread (epoll, kqueue, completion ports); how the address range of a stack is reserved. Stage 7 is accepted by the book as always; its numbers against Go are measured and reported, without a target yet.
- **A5. Translation readiness.** The Rust compiler keeps to constructs with a direct Grizzly equivalent: structs, enums with data, `Vec`, `HashMap` and `String` used as `List`, `Map` and `Text`, plain functions and methods, explicit errors; no trait objects where an enum does, no lifetimes in data structures, no macros of its own. `tests/architecture.rs` keeps the phase table, which becomes the module order of the translation. Each stage's review checks this.
- **A6. A report per release** in `bench/results/`, as today, now with the step of D1 that applies and whether it was reached.

### Stage 10. The compiler in Grizzly (v1.1.0)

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

### Stage 11. The intermediate representation (v1.2.0)

- **What comes in.** A representation between the typed tree and emission, one function at a time, built after the ownership check (which stays on the typed tree, ADR-0011).
- **What it must have.** Types on every value; every check as an instruction of its own (`bounds`, `overflow`, `div`, `convert`, `shift`) with its source position, so an analysis can remove it; moves and clean-ups written out; the trap as an exit that never returns; what ownership proves attached to each reference (no aliasing, read-only, never null); a source position on every instruction; a text form with a stable print (`grizzly emit-ir`) and a verifier that runs in every test build.
- **Shape to decide in that stage's plan.** The recommended starting point is structured control flow (blocks, `if`, loops and `switch` as regions, not a free graph of jumps): the emitted C stays readable, with the names and the `#line` of ADR-0003, and LLVM IR is still simple to produce from it. The alternative, a graph of basic blocks in single-assignment form, suits the analyses better and the readable C worse. The choice is a decision record of stage 11.
- **Emission.** The C emitter reads the representation and no longer the typed tree. The emission profile, the left-to-right evaluation order and the debugger behaviour are kept.
- **How it is proven.** Every suite passes; the outputs and traps (kind, file and line) of every program are unchanged; the emitted C still compiles with `-Wall -Wextra -Werror` and the sanitizers; no row of the performance table is slower; the debugger test passes. Compile time is measured.
- **Rust compiler removed** in this release (D3).

### Stage 12. Range analysis over the representation (v1.3.0)

- **What comes in.** For each value, the range it can have and what it is known to be smaller than (an index below a length), through branches, loops with a counted variable, `% len`, earlier comparisons, ranged types and `where` contracts (stage 3, which give ranges at function boundaries for free), and a summary per function taken from the signature table, so the analysis stays local to a function (ADR-0001).
- **What it removes.** Every check proven impossible: index, overflow, division, conversion and shift. What it cannot remove it tries to move: out of the loop when the loop's bounds decide it, or into a flag tested before the next visible effect (the rule of IMP-012, already in the book by then).
- **What stays visible.** `grizzly check --traps` (FEAT-044) lists each check left and why the proof failed, so the promise "can always be seen and avoided" grows with the analysis.
- **How soundness is kept.** A removed check is a claim. A verification build keeps every removed check as a trap of a kind of its own and runs all suites: one that fires is a compiler defect. A differential fuzzer compares programs built with and without removal: same output, same trap, same line.
- **How it is proven.** The report counts the checks left in each program of the suite, before and after, and the step of D1 for stage 12.

### Stage 13. The LLVM IR path (v1.4.0)

- **What comes in.** A second emitter that writes LLVM IR as text from the representation, one module for the whole program in release builds, and the driver's option to choose the path. Clang compiles it with the runtime, which stays the same C header, compiled by the same Clang and optimized together with the program so its functions are inlined.
- **What it tells the optimizer.** No aliasing on references and owned values; never-null and the valid size of what a reference points to; read-only and pure functions (`@pure`, stage 6); the proven range of a value; arithmetic proven not to overflow marked as such, which is what lets loops be vectorized; the overflow operations of LLVM for the checks that stay; the trap as cold and never returning; no unwinding anywhere.
- **Debugging.** Debug information in Grizzly terms: types, variables and lines as written, which is FEAT-058.
- **The pinned Clang.** One version, named in the compiler. The installers download it on the three systems into the installation (ADR-0009 amended here; on macOS Apple's command line tools are still needed for the system libraries and the linker). With another Clang the driver uses the C path and says so. Moving to a newer version is a planned item that runs every suite and the performance suite.
- **How it is proven.** Every suite passes on both paths with the same outputs and traps; the sanitizers; the debugger test; a differential fuzzer between the two paths; the performance table with a row per path.
- **Which path is the default** is decided by the owner with that table: the recommendation is the LLVM path for release builds on the host systems once no program is slower than on the C path, and C for development builds, GCC, the microcontrollers and whenever the pinned Clang is absent.
- **After it.** A build guided by a profile of a real run, as one command, is evaluated with numbers before it is promised.

### Stage 14. Task runtime performance (v1.5.0)

- **What comes in.** Work on the scheduler of stage 7, guided by the task programs of the suite against Go: the cost of starting and joining a task, of a channel exchange (handing the value straight to a waiting task), of waking a task from the network (asking the system for many events at once), of stealing work; the memory of an idle task, where the stack computed by the compiler is the advantage over a stack that grows; time slices that do not slow tight loops.
- **What Grizzly has in its favour.** No collector, so no pauses; no check at function entry for stack growth where the stack is computed; data races refused at compile time.
- **What it has against it.** Go's scheduler has years of tuning (the book says so in Chapter 26). The goal is reached by measuring, not by design alone.
- **How it is proven.** The last row of D1: throughput at least Go's, 99th percentile and memory per idle task at most Go's, on the suite's task and network programs. Chapter 26's comparison table is revised only with these numbers.

### Where v1.0.0 stands

v1.0.0 follows v0.9.0: the complete language of the book, built by the Rust compiler on the C path, with the first step of D1 measured and reported. Stages 10 to 14 are the releases after it, and none of them changes the language.

## 3. Affected surfaces and files

No command, file format or generated output changes. Files:

| File | Change |
| --- | --- |
| `docs/adr/0017-…`, `0018-…`, `0019-…` | New: D1, D2, D3 |
| `docs/adr/0002`, `0003`, `0007`, `0014` | `amended_by` only |
| `docs/product/VISION.md` | Value proposition (the performance goal), success metrics (the steps of D1), scope (v1.0.0 is the nine stages; stages 10 to 14 follow it), the non-goal about the code generator reworded for the two paths, risks (the goal may not be reached where checks depend on input; Go's maturity) |
| `docs/product/TECH_SPEC.md` | Performance (the goal and its steps, next to ADJ-001's floor), Platforms and Stack (the second path and the pinned Clang, as planned), the rewrite in Grizzly with its proof |
| `specs/performance-path.md` | New: section 2 of this plan, in full |
| `specs/roteiro.md` | "After stage 9" becomes the table of stages 10 to 14, with a link |
| `docs/ROADMAP.md` | Releases v1.0.0 (the complete language) and v1.1.0 to v1.5.0 |
| `docs/BACKLOG.md` | Items and epics below; FEAT-059 superseded |
| `.specify/memory/constitution.md` | Generated again |
| `AGENTS.md` | The map gains `specs/performance-path.md` |

Backlog, through the protocol's tools:

- **EPIC-010 Self-hosted compiler** (v1.1.0), detailed into: the translation module by module; the equivalence harness; the fixed point and the published bootstrap C; the suite runner in `grizzly test`; the removal of the Rust compiler (v1.2.0).
- **New epic, Intermediate representation** (v1.2.0): the representation, its text form and verifier; lowering from the typed tree; C emission from it.
- **New epic, Range analysis** (v1.3.0): ranges and relations per function with signature summaries; removal and moving of checks; the verification build and the differential fuzzer; the reasons in `check --traps`.
- **New epic, LLVM IR path** (v1.4.0): the emitter; the facts passed to the optimizer; debug information in Grizzly terms (takes FEAT-058); the pinned Clang in the three installers; the equivalence of the two paths; the profile-guided build as an evaluation.
- **New epic, Task runtime performance** (v1.5.0): scheduler, channels, network waiting, memory per task.
- **Improvements in the Rust stages**: a performance note in every stage's specification (from v0.4.0); the translation readiness rule (from v0.4.0); the task programs against Go (v0.7.0); the network program under load and the runner's latency and memory measures (v0.9.0).
- **FEAT-059** closed as superseded by the LLVM IR path epic; its native backend half is dropped, with the reason of D2.

## 4. Tests

No code changes, so no automated test is added. Acceptance of this plan: the protocol's checkers pass (section 8), every number quoted matches `bench/results/` and the risk report, and every stage has its "how it is proven". No manual test changes.

## 5. Documentation

The whole plan is documentation. `docs/architecture/` is not changed: it describes the compiler as it is today, and each stage updates its pages when it lands. `README.md` is not changed: what it says stays true. The book is not changed: no language rule changes, and its statements about cost and about Go are revised only with measured numbers (stages 12 and 14).

## 6. CI, release and observability

No workflow changes. The documents land in v0.3.0, the current release. Each later stage plans its own CI (the bootstrap check in stage 10, the two paths in stage 13).

## 7. Security, migration and rollback

No secrets, no data. The pinned Clang download (stage 13) follows the rule the Windows installer already has: a fixed version checked by SHA-256. Rollback of this plan is reverting its pull request.

## 8. Execution steps and milestones

1. **Decisions**: ADR-0017, ADR-0018 and ADR-0019, and the `amended_by` of the four they amend.
2. **Product baseline**: `VISION.md` and `TECH_SPEC.md`; the constitution generated again.
3. **Sequence**: `specs/performance-path.md` and the table in `specs/roteiro.md`; the `AGENTS.md` map.
4. **Roadmap and backlog**: the releases, the epics and their items, FEAT-059 superseded.
5. **Checks and pull request**: the documentation, product, backlog, roadmap and constitution checkers with no errors; the text checked for attribution; the pull request into `dev`, followed through CI.
