# Feature Specification: The measures

**Feature Branch**: `feat/035-measures`

**Created**: 2026-12-28

**Status**: Approved

**Input**: The last of the six plans of stage 7 (`specs/028-tasks-and-channels/spec.md`), release v0.7.0:

- **IMP-022**: programs of tasks against Go in the performance suite.
- **IMP-088**: a lock that many tasks want, near the speed of Go's.
- **IMP-067**: the compiler fuzzer writes programs that mix owners and references.
- **IMP-097**: a program with tasks prints at the speed of one without.

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first: one sentence of Chapter 26, about who gets a lock next.

## What exists today

Measured on Linux x86_64 with 4 processors, Clang 18, Go 1.27.5 (`research.md`):

| What | Grizzly | Go |
| --- | --- | --- |
| A lock that four tasks want | 131 ns | 62 ns |
| A lock nobody else wants | 14.4 ns | 14.8 ns |
| Print 5 million lines | 0.08 s without tasks, 0.22 s with them | - |

The suite of `bench/` has no program with tasks, and the evaluation of the stage would say nothing about its largest feature. The fuzzer changes programs that exist, and never found BUG-050 to BUG-055.

Not in this plan: a network server under load (IMP-023, stage 9), a target against Go (stage 14, `specs/performance-path.md`), a lock for many readers.

## Clarifications

### Decided before

- The threads of Grizzly are compared with the goroutines of Go, with no target yet (`specs/performance-path.md`).
- The numbers of the lock go to the owner before the change is made (IMP-088, owner, 2026-12-27).

### Session 2026-12-28 (confirmed by the owner with the approval of the plan)

- Q: Who gets a lock when it becomes free? → A: as in Go, a task that is running may take it, and one that has waited for more than 1 ms receives it before anyone else. Today it always goes to who has waited longest.

## The rules

### The lock

1. A task that asks for a free lock takes it, though others wait for it.
2. A task that has waited for more than 1 ms is given the lock at the next time it is freed, before anyone who arrives, in the order of arrival. So nobody waits for ever.
3. What the compiler refuses, the trap `poisoned` and the search for stuck groups do not change. `grizzly test --schedules` tries both answers of rule 1 and repeats them from the seed.
4. A lock nobody else wants costs the same as before.

### Printing

5. In a program with tasks, what one call prints is still never mixed with the text of another task.
6. Printing there takes at most 1.75 times what it takes in a program without tasks, when only one task prints. The plan asked for 1.5: the lock that the C library takes in any program with threads is already 1.2 (R5).

### The programs of tasks in the suite

7. Six programs, each in Grizzly and in Go, give the same output: many tasks started and joined; two tasks that exchange values; one producer with many workers; many tasks asleep (memory); the sensor pipeline of Chapter 25; the counter server of Chapter 27.
8. The two of the book work as fast as they can, without the waits of the book's text. What they do is the same.
9. A program of tasks is compared with Go: the report has a table of its own, with the time, the peak of memory and the ratio to Go. The geometric mean against C leaves them out.
10. `bench/evaluate.py` lists where Grizzly is behind Go, as it does with C, with no target.

### The fuzzer

11. A generator writes programs that mix lists, texts, slices, closures, iterators, pools and values with no name. It drops the lines that the compiler refuses, and runs what is left in the development build with the sanitizers and in the release build without them: both have to print the same. A line whose parts change what the next ones read has to give what its parts give one by one.
12. A program comes from its seed, and from what the compiler refuses of it, and a finding is reduced and reported with it, as the fuzzer does today.
13. It finds the defects of BUG-050 to BUG-055 again when their fixes are taken out.
14. The integration round runs it. What it finds is a bug in the backlog, with a case in the suite, fixed before the release.

## User Scenarios & Testing

### User Story 1 - Many tasks at one lock (Priority: P1)

**Acceptance**: **Given** four tasks that add to one `Mutex` without a pause, **Then** each addition takes at most what it takes in Go, and no task waits longer than in Go.

### User Story 2 - The owner compares with Go (Priority: P1)

**Acceptance**: **Given** `python3 bench/run.py` on a machine with Go, **Then** the report shows the six programs in both languages, with time and memory.

### User Story 3 - A defect of ownership is found before a person meets it (Priority: P1)

**Acceptance**: **Given** a compiler with the fix of BUG-052 taken out, **When** the generator runs, **Then** it reports a program that the sanitizers stop.

### Edge Cases

- One processor only; more tasks than processors; a lock held while its task sleeps.
- A task stopped by a trap while it waits for the lock, or right after it is called.
- A `Mutex` inside another, and `lock_both`.
- A machine without Go: the programs of tasks are left out, and the report says so.
- Windows, where the memory of a sleeping task is not measured.

## Success Criteria

- **SC-001**: Four tasks at one lock: at most 1.0 times Go's time, measured by `tests/tasks/speed.py`.
- **SC-002**: The longest wait of a task in the same work is at most 10 ms.
- **SC-003**: A lock nobody else wants stays within 5% of today.
- **SC-004**: Rule 6, with 5 million lines.
- **SC-005**: Each fix of BUG-050 to BUG-055, taken out, is found by the generator in at most 10 minutes.
- **SC-006**: An hour of the generator over the compiler of this plan finds nothing.
- **SC-007**: No program of the suite without tasks gets slower.

## Assumptions

- Plans 4 and 5 (pull requests 175 and 176) are merged first: the lock of plan 4 knows the trap `poisoned`.
