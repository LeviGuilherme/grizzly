---
id: 59
title: The heap keeps up to 1 MiB of free memory between a release and the next request
status: accepted
date: '2026-12-27'
version: v0.7.0
subsystems: [runtime, benchmarks]
supersedes: []
superseded_by: []
amends: []
amended_by: []
---

# ADR-0059: The heap keeps up to 1 MiB of free memory between a release and the next request

## Context

`mem.heap` is `malloc`, `realloc` and `free` of the C library. On Linux with glibc, the library gives the top of the heap back to the system as soon as 128 KiB of it are free. A program that fills and drops a list or a map of that size again and again therefore asks the system for the same pages at every turn, and the system zeroes them each time. In map_lookup, the last two blocks of a map of 5000 pairs add up to 130 KB: every round made two calls to the system, and on a hosted runner the program took 0.138 s against 0.036 s for Blood 0.0.23, which keeps its memory (IMP-092). A program written in C has the same cost and can tune it with `mallopt`; a Grizzly program cannot call it.

## Decision

- When the program starts, on glibc, the runtime raises the size at which the top of the heap is given back from 128 KiB to 1 MiB (`mallopt(M_TRIM_THRESHOLD, 1 << 20)`, in `grz_keep_heap`).
- A block of 128 KiB or more is left as glibc treats it: mapped apart, returned to the system when released, and grown in place by the system without a copy.
- Other C libraries (musl, macOS, Windows, a board) keep their own rule; the runtime changes nothing there.
- A program holds at most 1 MiB of free memory it no longer uses. The peak of memory does not change, because the pages kept are pages the program already had.

## Alternatives Considered

- **Leave glibc's default**: the program pays the system for the same pages at every turn; this is what made map_lookup lose to Blood by four times.
- **Also keep the large blocks inside the heap (`M_MMAP_THRESHOLD`)**: measured; map_lookup gains nothing more, and a list that grows past 128 KiB is then copied at each growth where the system would have moved its pages.
- **An allocator of the runtime's own**: it would serve every platform the same way, but it is a large piece of code to prove and to keep, and the C library's is already tuned; nothing measured yet asks for it.
- **A setting the program chooses**: nobody should have to know the C library's thresholds to get the speed of the language; a program that wants to hold no memory uses an arena or a pool.

## Consequences

On a hosted runner map_lookup goes from 0.138 s to 0.053 s (0.26 times C, Rust at 0.160 s, Blood at 0.037 s) with the same peak of memory (1676 KB), and no other program of the suite changes beyond the noise between two machines. A long-running service that frees a large amount of small blocks at once keeps up to 1 MiB of them. The gain exists only on glibc; the other platforms are measured when a program shows the same cost there.
