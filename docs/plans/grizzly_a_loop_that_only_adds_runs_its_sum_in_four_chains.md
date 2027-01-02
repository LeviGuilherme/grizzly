---
plan_id: grizzly_a_loop_that_only_adds_runs_its_sum_in_four_chains
project: grizzly
title: A loop that only adds to a variable runs its sum in four chains
kind: feature
version: v0.8.0
status: planned
author: LeviGuilherme
created_at: '2027-01-02T02:49:36'
updated_at: '2027-01-02T03:09:14'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-134
milestones:
- name: A
  done: true
  done_at: '2027-01-02'
  by: LeviGuilherme
status_log:
- at: '2027-01-02T02:49:36'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2027-01-02T03:09:14'
  by: LeviGuilherme
  note: Milestone 'A' completed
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

## What the change measured

Branch `feat/sum-loops-in-chains` and `dev`, Bench workflow with the installed Clang and Blood, 20 runs. Time, then executable and peak memory in KiB:

| Program | Processor | `dev` | This change | C | C++ | Rust | Go | Blood |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| loop_runtime | EPYC 9V74 | 0.435 s | 0.419 s | 0.433 s | 0.435 s | 0.561 s | 1.135 s | 0.423 s |
| loop_runtime | EPYC 7763 | not run | 0.557 s | 0.578 s | 0.579 s | 0.648 s | 1.294 s | 0.579 s |
| loop_proven | EPYC 9V74 | 0.190 s | 0.178 s | 0.190 s | 0.177 s | 0.189 s | 1.133 s | 0.173 s |
| loop_proven | EPYC 7763 | not run | 0.210 s | 0.252 s | 0.219 s | 0.253 s | 1.294 s | 0.223 s |
| list_ops | EPYC 7763 | not run | 0.160 s | 0.206 s | 0.218 s | 0.207 s | 0.448 s | 1.066 s |
| c_calls | Xeon 6975P-C | not run | 0.079 s | 0.079 s | 0.080 s | 0.105 s | 2.520 s | 0.105 s |

| Program | Grizzly | C | C++ | Rust | Go | Blood |
| --- | --- | --- | --- | --- | --- | --- |
| loop_runtime, executable / peak | 10 / 1416 | 6 / 1712 | 16 / 3708 | 4511 / 2178 | 2440 / 2148 | 129 / 1708 |
| loop_proven, executable / peak | 10 / 1416 | 6 / 1712 | 16 / 3616 | 4511 / 2204 | 2440 / 2212 | 129 / 1706 |
| list_ops, executable / peak | 13 / 1416 | 7 / 1712 | 17 / 3504 | 4512 / 2152 | 2440 / 2148 | 133 / 1700 |
| c_calls, executable / peak | 10 / 1416 | 6 / 1712 | 16 / 3506 | 4511 / 2216 | 2433 / 3796 | 128 / 1702 |

- `loop_runtime` passes Blood and C on both AMD processors: 1% ahead of Blood on the EPYC 9V74, where `dev` was 3% behind it, and 4% ahead on the EPYC 7763. The gain is 4%, smaller than the 8 to 11% of the prototype on the Intel processors; no run of the change landed on one of them, nor on the processor of the evaluation. The second run of `dev` landed on a Xeon 8573C, where `dev` already is ahead of Blood (0.520 against 0.534 s).
- `loop_proven` gains 6% on the EPYC 9V74 and is still 3% behind Blood there (level with C++); on the EPYC 7763 it is 6% ahead of Blood.
- Executables and peak memory are the ones of `dev` in these runs.
- `text_parts` has the same generated C as on `dev`, so the change cannot move it. Its run landed on an EPYC 7763: 0.258 s against 0.215 s of C, ahead of C++ (0.272), Rust (0.433), Go (0.438) and Blood (0.782).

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
