---
id: 17
title: Performance equal to C and Rust and tasks equal to Go are product goals
status: accepted
date: '2026-12-14'
version: v0.3.0
subsystems: [benchmarks, compiler, runtime]
supersedes: []
superseded_by: []
amends: [14]
amended_by: []
---

# ADR-0017: Performance equal to C and Rust and tasks equal to Go are product goals

## Context

Grizzly promises C's control with every check on. The suite of [ADR-0014](0014-performance-is-measured-against-c-rust-and-go-outside-the-cr.md) measures it against C, Rust and Go: after IMP-004, IMP-010, IMP-011 and IMP-017, Grizzly takes between 0.75 and 1.52 times the time of C on the five programs and is ahead of Rust with overflow checks on all of them (`bench/results/v0.3.0-study.md`). The only target recorded so far is the floor the risk prototype proposed (ADJ-001): a program of the book in at most 1.5 times the time of C, and a loop with proven indexes in at most 1.05.

On 2026-12-13 the owner set a stronger goal: programs as fast as the same program in C and in Rust, or faster, and tasks and request handling as good as Go's, or better, with no check turned off. ADR-0014 says C is the reference of every ratio and that Rust and Go only give context; that no longer matches the goal.

## Decision

- **The goal.** A Grizzly program is as fast as the same program in C and in Rust, and its tasks handle work as well as Go's. It is a product goal, recorded in `docs/product/VISION.md` and `docs/product/TECH_SPEC.md`.
- **What "equal" means.** Measured by the suite of ADR-0014. A program is equal to C when the ratio of the medians is at most 1.03, the spread of a run. The suite is equal when the geometric mean of the ratios is at most 1.00.
- **References.** C at `-O2` and Rust in its default release mode, for every program. Go for the programs that use tasks, channels and the network, where the measures are requests per second, the 99th percentile of the latency and the memory per idle task. This amends ADR-0014, where Rust and Go only gave context.
- **Steps.** The goal is reached in steps, each measured and reported in `bench/results/`:

| When | Every program against C | Geometric mean against C | Tasks against Go |
| --- | --- | --- | --- |
| Today's floor (ADJ-001) | at most 1.5; 1.05 for a loop with proven indexes | - | - |
| v1.0.0, the end of stage 9 | at most 1.25 | at most 1.10 | measured, no target |
| After the range analysis over the intermediate representation (stage 12) | at most 1.10 | at most 1.03 | measured, no target |
| After the LLVM IR path (stage 13) | at most 1.03 | at most 1.00 | measured, no target |
| After the task runtime work (stage 14) | at most 1.03 | at most 1.00 | at least Go's throughput; at most Go's 99th percentile and memory per idle task |

- **No check is turned off to reach a number.** A check that depends on data the program reads cannot be proven away. Where such a check dominates a loop the step may not be reached; the report says so, with the reason, and the owner decides.
- **A step gates a release, never a pull request.** The timing still does not fail a pull request (ADR-0014). A release that misses its step ships only with the owner's decision recorded in its report.
- **The owner revises a step** when its report arrives; a revision is a change to this table by a new decision record.

## Alternatives Considered

- **Keep the floor of ADJ-001 as the only target**: honest about today, but it does not say where the language is going, and 1.5 times C is a reason to refuse Grizzly for the work it is aimed at.
- **A mode without checks for release builds**: reaches C at once, and breaks the promise that the checks are never turned off (`VISION.md`, Non-Goals).
- **C as the only reference**: simpler, but the goal names Rust and Go, and tasks cannot be compared with C at all.
- **Promise "faster than C"**: true in some programs (`probe`, 0.75) and false in others; a general promise would be refuted by one benchmark. The goal says "as fast, or faster".
- **Compile tasks as state machines** (code written as tasks, compiled as asynchronous code) to beat Go's cost per task: the stack computed by the compiler already gives the exact memory per task, recursion and calls through stored functions do not transform, and the book's time slices would be lost. Dropped by the owner on 2026-12-13 so the language is finished.

## Consequences

Every release report says which step applies and whether it was reached. The suite must grow with each stage so the steps mean something, and it needs task and network programs written also in Go, with latency and memory measures, by stage 7. The steps depend on work in a fixed order ([ADR-0019](0019-finish-in-rust-translate-faithfully-to-grizzly-then-build-th.md)) and on the second code generation path ([ADR-0018](0018-two-code-generation-paths-c-stays-and-llvm-ir-as-text-is-add.md)); the whole sequence is in `specs/performance-path.md`. The goal may prove out of reach in loops dominated by a check on input data, and against Go's scheduler, which has years of tuning; both are named as risks in `VISION.md`.
