---
plan_id: grizzly_a_loop_that_only_adds_runs_its_sum_in_four_chains
project: grizzly
title: A loop that only adds to a variable runs its sum in four chains
kind: feature
version: v0.8.0
status: planned
author: LeviGuilherme
created_at: '2027-01-02T02:49:36'
updated_at: '2027-01-02T02:49:36'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-134
milestones:
- name: A
  done: false
status_log:
- at: '2027-01-02T02:49:36'
  by: LeviGuilherme
  status: planned
  note: Plan created
---

# A loop that only adds to a variable runs its sum in four chains

Backlog: IMP-134. Release: v0.8.0. Path: short.

## What was measured

In the evaluation of `dev` with the Clang that Grizzly installs (23.1.5, 30 runs), `loop_runtime` is level with C, C++ and Rust and behind Blood:

| Version | Time | Executable | Peak memory |
| --- | --- | --- | --- |
| Blood | 0.346 s | 129 KiB | 1700 KiB |
| Rust | 0.458 s | 4511 KiB | 2248 KiB |
| C | 0.468 s | 6 KiB | 1712 KiB |
| Grizzly | 0.468 s | 10 KiB | 1416 KiB |
| C++ | 0.469 s | 16 KiB | 3682 KiB |
| Go | 0.545 s | 2440 KiB | 2148 KiB |

## The cause

The loop is `sum = wrap(sum + values[order[i]])`. Clang unrolls it four times and leaves three of each four additions on one chain, so each turn waits for the addition of the turn before, while the two reads of each element could run ahead. The same C gives the same loop for the hand-written C version.

## What changes (src/emit/statements.rs)

Before a range loop whose body is one statement that adds to a local integer (`x += e`, or `x = e` where `e` reads `x`), the emitter writes, for Clang only:

```c
#if defined(__clang__)
#pragma clang loop interleave_count(4)
#endif
```

The C compiler then keeps four partial sums and joins them after the loop. The result is the same value: the hint only lets the compiler reorder what it already may reorder, and it does nothing on a loop it cannot split (a checked sum that may trap keeps its order). No check is removed or changed. GCC does not see the line.

## What the prototype measured

Branch `test/prototype-interleave-sums`, measurement only. Whole suite on the Bench workflow with the installed Clang and Blood, 10 runs, Xeon 6975P-C (three runs of `dev`, four of the prototype in its three forms):

| Program | `dev` | With the hint | C | Rust | Blood |
| --- | --- | --- | --- | --- | --- |
| loop_runtime | 0.401 s | 0.359 to 0.369 s | 0.401 s | 0.538 s | 0.401 s |
| loop_proven | 0.194 s | 0.189 s | 0.197 s | 0.199 s | 0.198 s |
| list_ops | 0.104 s | 0.104 s | 0.103 s | 0.153 s | 0.863 s |
| c_calls | 0.079 s | 0.079 s | 0.079 s | 0.105 s | 0.105 s |

Against C in the same run, `loop_runtime` is 0.89 on a Xeon 8573C and 0.96 on an EPYC 9V74 (1.00 on `dev`). Executables grow 1 KiB in `list_ops` and `loop_proven`; the peak memory does not change.

Written on every range loop, and then on every loop of one assignment, the hint cost `text_parts` 7 to 8% on the Xeon 6975P-C. With the rule above the generated C of every program of the suite is the same as on `dev` except `loop_runtime`, `loop_proven`, `list_ops` and `c_calls`, compared file by file.

## Risks

- The gain was not measured on the processor of the evaluation, where Blood is 26% ahead; the Bench workflow does not let a run choose its processor. The milestone measures it where it lands.
- A loop of this shape in a program outside the suite may get slower on some processor. The rule is narrow on purpose and the hint is one line to take out.

## Cases and documents

- A unit test of the emitter: the hint is written before a loop that only adds to a local integer, and not before a loop with another statement, a loop that stores in an array or a field, or a loop whose one assignment does not read its variable.
- The acceptance suite runs as it is: the value of every sum is the same.
- `docs/architecture/compiler.md`: the hint and its rule.
- No change to the book or the specification.

## Milestone A

- The emitter writes the hint under the rule, with its unit test.
- `cargo test`, format and lint pass on the three systems and with GCC.
- `loop_runtime`, `loop_proven`, `list_ops` and `c_calls` measured on the Bench workflow with the installed Clang against C, C++, Rust, Go and Blood, with time, executable size and peak memory, and `text_parts` unchanged.
