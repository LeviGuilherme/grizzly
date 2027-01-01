---
plan_id: grizzly_a_function_that_c_calls_leaves_without_writing
project: grizzly
title: A function that C calls leaves without writing a mark that did not change
kind: feature
version: v0.8.0
status: planned
author: LeviGuilherme
created_at: '2027-01-01T03:17:15'
updated_at: '2027-01-01T20:24:09'
session_id: null
tags: []
supersedes: null
superseded_by: null
parent_plan_id: null
backlog_items:
- IMP-129
milestones:
- name: A
  done: true
  done_at: '2027-01-01'
  by: LeviGuilherme
status_log:
- at: '2027-01-01T03:17:15'
  by: LeviGuilherme
  status: planned
  note: Plan created
- at: '2027-01-01T20:24:09'
  by: LeviGuilherme
  note: Milestone 'A' completed
---

# A function that C calls leaves without writing a mark that did not change

Backlog: IMP-129. Release: v0.8.0. Path: short.

## What was measured

The evaluation of `dev` on 2027-01-01 (30 runs, one hosted runner, Clang 21.1.8) has one program where Grizzly is behind Blood and Rust: `c_callbacks`, where a C function calls a function of the program, `@export("bench_step")`, 100 million times.

| Version | Time | Ratio to C | Executable | Peak memory |
| --- | --- | --- | --- | --- |
| C | 0.156 s | 1.00 | 15.8 KiB | 1716 KiB |
| Grizzly | 0.188 s | 1.20 | 17.1 KiB | 1416 KiB |
| C++ | 0.157 s | 1.00 | 16.2 KiB | 3498 KiB |
| Rust | 0.157 s | 1.00 | 4511 KiB | 2168 KiB |
| Blood | 0.157 s | 1.00 | 128.5 KiB | 1704 KiB |
| Go | 4.578 s | 29.25 | 2394 KiB | 3856 KiB |

## The cause

In a program with no tasks, each entry is wrapped by `GRZ_ENTER` and `GRZ_LEAVE` (`src/rt/grz_rt.h`). `grz_enter` reads `grz_inside`, the mark of the thread that is inside, and when it is the calling thread itself returns at once. `GRZ_LEAVE` then writes back the value that was read, which in that case is the value already there. The next entry reads what this one wrote, so each call waits for the write of the call before it to be readable, and the loop in C cannot run faster than that chain.

## What changes (src/rt/grz_rt.h)

`GRZ_LEAVE` writes `grz_inside` only when the entry changed it, that is when `grz_was` is not the mark of the calling thread. A call from the thread that is already inside, which is every call that C makes below the program, reads the mark and writes nothing.

No check is removed or weakened: the entry reads the mark and traps `contract` on a call from another thread exactly as today, and a thread that came in from outside still gives the mark back when it leaves.

The path of a program with tasks (`grz_sched_called`) and the one of a board do not change.

## What the prototype measured

On the session's machine (Xeon, best of 9): `dev` 152 ms, the change 89 ms, C 88 ms, same output. The executable and the peak memory do not change.

## What the hosted runners measured

Twenty runs of `c_callbacks` on the Bench workflow, with Blood. The evaluation of `dev` ran where `c_calls` takes 0.157 s, the time of the EPYC 7763, and there `dev` was 1.20 times C.

| Run | Processor | C | Grizzly | Rust | Blood |
| --- | --- | --- | --- | --- | --- |
| evaluation of `dev` | as the EPYC 7763 | 0.156 s | 0.188 s | 0.157 s | 0.157 s |
| this change, two runs | EPYC 7763 | 0.157 s | 0.157 s | 0.157 s | 0.157 s |
| this change, three runs | EPYC 9V74 | 0.137 s | 0.137 s | 0.137 s | 0.137 s |
| this change | Xeon 6975P-C | 0.079 s | 0.079 s | 0.079 s | 0.079 s |

C++ ties C in every run and Go takes 2.9 to 4.6 s. The executable is 17 KiB (C 16, C++ 16, Blood 128, Go 2394, Rust 4511) and the peak memory 1416 KiB (C 1716, Blood 1700, Rust 2200, C++ 3500, Go 3856), both as on `dev`. `c_calls`, which does not go through an entry, is unchanged.

## Where it left the plan

The write was not the whole of the loss. With only the write removed the program tied C on a Xeon 6973P-C, an EPYC 9V74 and a Xeon 6975P-C and was 1.36 times C on a Xeon 8573C, because the usual call still took a branch around the entry from outside. `grz_enter` now says which branch is the usual one (`GRZ_USUAL`), so a call from the thread inside goes straight on. A version that moved the entry from outside to a function of its own was measured and dropped: 1.20 times C on the EPYC 9V74 and 1.08 on the Xeon 6975P-C. No run of the final version landed on a Xeon 8573C.

## Risks

- A thread that enters from outside while no one is inside: unchanged, it takes the mark with the compare and exchange and gives it back on leaving.
- The mark is written less often, never more, so no new race is possible: the only write skipped is one that stores the value already stored.

## Cases and documents

- The cases of stage 8 that hold this behaviour stay as they are and must pass: `p65_functions_that_c_calls`, `p67_c_calls_back_on_a_chip`, `t35_a_function_called_from_another_thread`, `t36_a_trap_below_c_ends_the_program`.
- The case `one_thread_at_a_time` of `tests/c_library.rs` already holds a library called from a second thread after the first has left, so the new case holds what this change could break: `a_call_below_a_call_keeps_the_thread_inside`, where C calls a function of the library from inside another one. The call from outside gives the place back (a second thread gets in afterwards), and the call below it does not (a call from another thread while the first is still inside traps `contract`). Both cases fail when the place is never given back.
- `docs/architecture/runtime.md`: the line of the functions that C calls says when the mark is written.
- No change to the book or the specification: the rule of the language is the same.

## Milestone A

- `GRZ_LEAVE` writes only a mark that changed, with the new case.
- `cargo test`, format and lint pass; `c_callbacks` measured on the Bench workflow against C, C++, Rust, Go and Blood, with time, executable size and peak memory, and the other programs that call C (`c_calls`) unchanged.
