# Feature Specification: Failures and orders

**Feature Branch**: `feat/031-failures-and-orders`

**Created**: 2026-12-27

**Status**: Approved

**Input**: The fourth of the six plans of stage 7 (`specs/028-tasks-and-channels/spec.md`), release v0.7.0:

- **FEAT-039**: supervised groups, and `grizzly test --schedules`.
- **FEAT-109**: tests of tasks on a virtual clock, with an order that can be repeated.
- The trap `deadlock` found for each group, left by plan 1.

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first. Chapter 26, "Quando uma tarefa falha", "O trap `deadlock`" and "Testes com ordens controladas", already describe most of it.

## What the book promises and what exists today

| The book | Today |
| --- | --- |
| `task.supervised()`: a trap in a task ends only that task, its `drop`s run and its ends of channels close | Every trap ends the program |
| `case workers.failed() is some info` in a `select` | Does not exist |
| `spawn` does not compile in a supervised group | There is no such group |
| A lock held by a task that failed gives the trap `poisoned` | Does not exist |
| A group that is stuck is found while the rest of the program works | `deadlock` is found only when the whole program is stopped |
| `grizzly test --schedules 1000` and `--seed 4821` | Do not exist |
| A test of tasks that waits a second takes a second | FEAT-109: it takes no time |

Not in this plan: `on_trap` and what a microcontroller does with a trap (stage 8); services that a test replaces (FEAT-110).

## Clarifications

### To confirm with the approval of the plan

- Q: Which traps does a supervised group hold? → Proposed: all of them but `stack` and `deadlock`. A stack that ended has no room to run the `drop`s, and a `deadlock` is of a group and not of one task. Both still stop the program (rule 3).
- Q: When does the clock of a test stop being the real one? → Proposed: with `--schedules` or `--seed`. A plain `grizzly test` keeps the real clock, so a test that talks to the outside does not change (rule 13).
- Q: Are the orders the same each time the command runs? → Proposed: no. Each run begins at another seed, so the continuous integration looks at new orders every time, and a failure shows the seed that repeats it (rule 11).

## The rules

### Supervised groups

1. `task.supervised()` makes a group, of the type `task.Supervised`, in which a trap ends only the task it happened in. The program does not stop, and the message of the trap goes to standard error as always.
2. A task that failed ends as if it had returned: every `defer` it had reached runs and every value it owned is dropped, the last one first, and its ends of channels close. A value being built when the trap came is dropped by the parts that were ready.
3. `stack` and `deadlock` stop the program, in a supervised group too. So does a trap inside a `drop` that runs because of another trap.
4. A group that a task made is stopped and waited for before the task that failed is over.
5. `workers.failed()` is a case of a `select` and gives a `task.Failure` with the kind, the file and the line. Outside a `select` it waits, and gives `none` when every task of the group is over. Failures wait in the order they came, and none is lost: `join` with failures that nobody asked for returns as usual.
6. A supervised group has its own type, so what it takes is known where it is used, also in a function that receives it. It takes only `start`, `start_at` and `start_sized`. `spawn` in it is a new code, `E0513`, at the line that calls it: the task would leave a variable of another half changed.
7. A lock held by a task that failed is marked, and the next `lock` of it is the trap `poisoned`, at the line that asks. This trap may be held by a supervised group like any other.
8. A program without `task.supervised()` has the same C as before.

### A `deadlock` in part of the program

9. When every task of a group waits, and nothing that still runs, no time and no input can wake any of them, the trap is `deadlock`, at the line where who made the group waits or, when they do not wait, at the line that made the group. The list has the tasks that are stuck.
10. The compiler does not promise to find every one. What is never allowed is the opposite: a group that something could still wake is not a `deadlock`.

### Tests with chosen orders

11. `grizzly test --schedules n` runs each test that uses tasks `n` times, each time with another order, chosen by a seed. A test that uses none runs once. The first order that fails stops the test, and the report has `schedule 37 of 1000, seed 4821`.
12. `--seed s` runs the tests once with that order. The same program with the same seed runs the same steps, on the three systems, except for what comes from outside.
13. In these runs the tasks take turns, one at a time. A task may give its place at every operation that another task can see: a channel, a lock, an `Atomic`, `yield`, a wait, the start and the end of a task. The clock is virtual: when every task waits, it moves to the next time that somebody waits for, so `task.sleep(time.s(60))` takes no time. Each step also moves it by a microsecond, so a loop that looks at the time ends. `time.now()` reads the same clock.
14. `--schedules` and `--seed` are used one at a time and go with `test`, without `--list` or `--fuzz`.

## User Scenarios & Testing

### User Story 1 - One client falls, the server goes on (Priority: P1)

**Acceptance**: **Given** a thousand tasks of a supervised group and a trap in one of each hundred, **Then** the others end their work, `failed()` gives the ten, and no memory, file or end of a channel is left behind, with the address sanitizer too.

### User Story 2 - A defect that depends on the order is found and repeated (Priority: P1)

**Acceptance**: **Given** the test of Chapter 26 with `get` followed by `set`, **When** run with `--schedules 1000`, **Then** it fails and shows a seed; **and** with that seed it fails in 100 of 100 runs, on the three systems.

### User Story 3 - A stuck part is found (Priority: P2)

**Acceptance**: **Given** a group whose two tasks wait for each other, while another task of the program works without end, **Then** the trap is `deadlock` in less than a second and lists the two.

### User Story 4 - A test of a long wait takes no time (Priority: P2)

**Acceptance**: **Given** a test of a limit of 30 seconds, **When** run with `--schedules 100`, **Then** it takes less than a second.

## Success Criteria

- **SC-001**: The programs of the book run or are refused as it says, on the three systems.
- **SC-002**: For every program of tasks of the suite, moved into a supervised group and made to trap at each of its checks in turn, nothing is left behind (address sanitizer, and the count of open ends).
- **SC-003**: No program of the suite that ends well gives `deadlock`, in 1,000 runs of each on Linux and 100 on macOS and Windows.
- **SC-004**: A program that uses no supervised group has the same machine code, and one that does loses nothing that can be told from noise in programs that do not live on small lists. The first goal was 5% everywhere; the proof measured 20% to 60% in loops that only fill lists (`research.md`, R1), and the owner accepted it on 2026-12-27, with the two changes that reduce it.
- **SC-005**: One seed gives the same steps on the five machines of the CI.

## Assumptions

- Plan 3 is merged first.
- `--schedules` looks for orders at random. It proves nothing about the orders it did not run, and the book says so.
