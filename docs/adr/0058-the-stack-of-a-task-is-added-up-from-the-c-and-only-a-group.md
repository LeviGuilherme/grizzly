---
id: 58
title: The stack of a task is added up from the C, and only a group with an allocator uses the exact size
status: accepted
date: '2026-12-27'
version: v0.7.0
subsystems: [compiler, runtime]
supersedes: []
superseded_by: []
amends: [52]
amended_by: []
---

# ADR-0058: The stack of a task is added up from the C, and only a group with an allocator uses the exact size

## Context

ADR-0052 gives every task 1 MiB of addresses that grow, and leaves the size to a later plan. A system gives memory by the page, so a task never takes less than 4 KiB, and firmware has no pages at all. Chapter 26 promises that the compiler knows how much stack a task may use.

## Decision

- **The sum is made on the C, not on the tree.** The driver runs the preprocessor over each file, reads which function calls which (`src/stacks.rs`), and takes the size of each one from the report of the C compiler for that same build (`-fstack-usage`). The deepest path is the stack. So the functions of the runtime and the ones that end values are counted, and a function the C compiler put inside another is counted once. A call through a `fn` or a `dyn` counts every function that may be there.
- **Which tasks have no size is decided before**, on the typed tree (`src/depth.rs`), so the error `E0512` shows in `check` and in the editor, the same on every system: a function that may reach itself, also through a `fn` or a `dyn`.
- **`task.group()` does not change.** Its stacks grow, and a mistake in the sum could do no harm there.
- **`task.group_in(allocator)` packs the stacks** side by side in the memory of an allocator, each with the size of the sum and 128 bytes more for a function that calls nobody. The allocator is lent until `join`, and the stack of a task that ended is used by the next of the same size.
- **The C library runs on the stack of the thread.** Nobody says how much `fwrite` or `malloc` use, so a task with an exact stack changes to the one of its thread for each of these calls (`src/rt/grz_out.h`), and the library is bound when the program starts.
- **A declared size** (`spawn_sized`, `start_sized`) is the size of a task that has no sum, and a ceiling for one that has. Each function that may reach itself then asks, before anything else, whether the rest of the stack holds the path until the next that asks; if not, the trap `stack` at that function.
- **The sizes enter the program by a small file compiled last** (`grz_stacks.c`), after the report is read.
- **With the sanitizers every stack grows**, because they change what a function uses.

## Alternatives Considered

- **To add up on the typed tree with an estimate for each function**: wrong as soon as the C compiler changes, and too small is a write in the memory of another task.
- **To read the calls from the machine code**: a reader for each processor and each format of file.
- **An area that cannot be touched below each packed stack**: a page for each, which is what the exact size saves, and impossible in memory from an allocator.
- **The exact size in `task.group()` too**: no gain, since the system gives memory by the page, and a risk where there was none.

## Consequences

A program with `group_in` compiles one small file more and calls the C compiler once more per file, for the preprocessor. The C compiler must know `-fstack-usage`, as Clang and GCC do. A ceiling is said by `build`, `run` and `test`, and not by `check`. Ten thousand waiting tasks take 1.1 KiB each with `--release`, less than half of what Go takes. A call of the C library costs about 1 ns more. Checked by `tests/etapa-7/`, and by `tests/tasks/stacks.py`, which fills each stack before the task runs and compares what was used with the sum, on five machines.
