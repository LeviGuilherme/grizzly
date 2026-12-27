# Feature Specification: Tasks and channels

**Feature Branch**: `levix/project-thread-6ha4k4`

**Created**: 2026-12-26

**Status**: Approved

**Input**: The first of the six plans of stage 7 of the roadmap (`specs/roteiro.md`), release v0.7.0:

- **FEAT-035**: task groups with `spawn` and `start`.
- **FEAT-036**: channels and `select`.
- **IMP-055**: `check.rs`, `sigs.rs` and `emit.rs` split into folders, before this stage adds to them.

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first. Chapters 25 to 27 already describe the feature.

## The six plans of the stage

| Plan | What it delivers | Items |
| --- | --- | --- |
| 1. Tasks and channels (this one) | Groups, the scheduler, channels, `select`, timers; `sensor-pipeline` and `counter-server` run | FEAT-035, FEAT-036, IMP-055 |
| 2. Shared data | `Atomic`, `Mutex`, the order of the locks, a slice split between two tasks | FEAT-037, FEAT-092 |
| 3. Stacks | The stack each task needs, calculated; `--stacks`, `spawn_sized`, `task.group_in` | FEAT-038, ADJ-003, IMP-007 |
| 4. Failures and orders | Supervised groups, `deadlock` found per group, `grizzly test --schedules` and `--seed` | FEAT-039 |
| 5. The command | `process.executable()`, the version in `grizzly.toml`, the search for a C compiler | FEAT-102, FEAT-105, IMP-080, IMP-081 |
| 6. Measures | Task programs against Go, the lock that many tasks want, and the fuzzer that mixes owners and references | IMP-022, IMP-088, IMP-067 |

The evaluation of the stage, the integration round and the release candidate come after the sixth (ADR-0022, ADR-0030).

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| `task.group()`, `spawn`, `start`, `start_at`, `stop`, `join` | Ch. 25 and 26 | No `std.task` |
| `task.stopping()`, `task.sleep`, `task.yield` | Ch. 25 and 26 | No `std.task` |
| `Channel<T, N>`, `Sender<T>`, `Receiver<T>` | Ch. 25 and 26 | No `std.sync` |
| `select` | Ch. 25 to 27 | A word of the grammar, not in the compiler |
| `time.Duration`, `time.Timer`, `time.Ticker` | Ch. 25 to 27 | No `std.time` |
| Two tasks that change one variable, pool or arena are `E0501` | Ch. 25 and 26 | The loans exist; nothing runs at the same time |
| Traps `deadlock` and `stack` | Ch. 26 | A stack that overflows ends the program with a signal |

Not in this plan: what the table above gives to plans 2 to 6; `std.net`, `std.process` beyond `executable()`, `std.json` and so the `ranger` (stage 9); boards with no operating system (stage 8).

## Clarifications

### Session 2026-12-26 (confirmed by the owner with the approval of the plan)

- Q: How does a long loop let the others run? → A: on a computer the scheduler does not interrupt a task. When one holds a thread for more than 10 ms and others wait, another thread of the system takes them, and the system divides the processor. Nothing is added to the code of a loop (rule 7, research R1).
- Q: May the text of two tasks mix in the output? → A: what one call prints stays whole; the order between calls of different tasks is not defined (rule 10).
- Q: After `stop()`, does `receive` still give what is in the queue? → A: yes. Only a call that would wait stops waiting (rule 12).
- Q: What happens when there is no memory for the stack of one more task? → A: the trap `stack`, at the line of the `spawn` or `start` (rule 9).
- Q: When is `deadlock` found? → A: in this plan, when the whole program is stopped. Per group, as Chapter 26 promises, in plan 4 of this release (rule 24).

### Decided before

- Tasks are not compiled as state machines (ADR-0017).
- The numbers against Go are measured in this release, without a target (ADR-0017).

## The rules

### Groups and tasks

1. `task.group()` gives a `task.Group`, which is `Linear`: a path that does not reach `join()` is `E0510`.
2. `workers.spawn(closure)` runs a closure with no parameter and no result in a new task. What it captures stays lent until `join()`. A capture in `[ ]` is moved to the task.
3. `workers.start(job)` moves a value whose type declares `task.Job`, and the task calls `run`. The value ends in the task, when `run` returns.
4. `workers.start_at(priority, job)` does the same with `task.Priority.Low`, `Normal` or `High`. A ready task of higher priority is chosen before the others.
5. `workers.join()` waits for every task and consumes the group. A task may create groups of its own.
6. `task.sleep(duration)`, `task.yield()` and `task.stopping()` may be called anywhere; in `main`, `task.stopping()` is `false`.
7. There may be many more tasks than threads. A task that waits gives its thread to another. A task that calculates for long, or waits inside the system (`io.read_line`, a file), does not stop the others.
8. A trap in a task ends the program, with code 101 and the line, as any trap.
9. The stack of a task grows on demand up to 1 MiB. Past that, and with no memory for a new one, it is the trap `stack`. The recursion of `main` that ends its stack is the same trap.
10. What one call of `io.print`, `io.println`, `io.write` or `fs.write` writes is not mixed with what another task writes.

### Stopping

11. `workers.stop()` asks and does not interrupt: `task.stopping()` becomes `true` in the tasks of the group, and `task.sleep` returns at once.
12. A `send` or `receive` of a task of the group that would wait gives `false` or `none`. One that can happen, happens.
13. `stop` reaches the groups created by those tasks. A task started after `stop` runs, and finds `task.stopping()` true.

### What crosses

14. Two tasks, or a task and the function that created the group, follow the rule of the references until `join()`: many read or one changes (`E0501`).
15. A pool counts as a variable: what `changes` notes for the closure or for `run` counts from the `spawn` or `start` to the `join()` (`E0501`).
16. A value that carries a reference to an allocator that is not `mem.heap` uses it for writing. Two tasks do not reach one arena, neither directly nor through a list that grows in it (`E0501`).
17. A value given to `start` or `send` holds only references to what outlives the group or the channel; one to a variable of the task that sends is `E0504`.
18. A variable of a module that is not `const`, a pool or a type made to be shared stays refused. `Channel` may be one.

### Channels

19. `Channel<T, N> ch = {};` holds up to `N` values, `N` from 1. It is not moved nor copied while an end exists. `ch.sender()` and `ch.receiver()` give ends, which are moved, never copied, and have `Drop`.
20. `send(value)` waits for room; `false`, and the value ends, when no receiver exists or will. `receive()` waits for a value; `none` when no sender exists and the queue is empty. Before the first end of a side is created, the other side waits.
21. `try_send(value)` gives `T?`: `none` when it was sent, and the value back when not. `try_receive()` gives `T?`.
22. A `Receiver` is an iterator. The order of the values of one sender is kept, and each value reaches one receiver. Values still in a channel that ends are ended.

### `select`, timers and `deadlock`

23. `select` waits for the first case that can happen and runs only that one; with `default` it does not wait. The cases of this plan are `receive() is some x`, `send(value)`, `timer.done()`, `ticker.tick()` and `task.stopped()`. `receive` and `send` without `else` are `E0213`. The value of a `send` that is not chosen stays where it was. `break` and `continue` belong to the loop around it.
24. When every task waits and no timer or input can wake one, the trap is `deadlock`, at the line where `main` waits, followed by one line for each task with what it waits for.
25. `time.Duration` is made by `time.us`, `time.ms`, `time.s` and `time.min`, compares and adds, and is never a bare number (`E0205`). `time.timer(d)` ends once; `time.ticker(d)` ticks at each `d`, and ticks nobody took are counted as one.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Work that runs at the same time (Priority: P1)

**Independent Test**: the first two programs of Chapter 25.

1. **Given** a `spawn` and a `join`, **Then** `fim` is always the last line.
2. **Given** no `join`, **Then** `E0510`, at the group.
3. **Given** two closures that change `total`, **Then** `E0501`, at the second.
4. **Given** `indoor` used after `workers.start(indoor)`, **Then** `E0503`.

### User Story 2 - Values that pass from one task to another (Priority: P1)

**Independent Test**: `sensor-pipeline`, whole.

1. **Given** two sensors with tables that end, **Then** eight readings arrive, each sensor in its order, and the `for` ends by itself.
2. **Given** a `cmd` that refers to the buffer of the task, **Then** `E0504`.
3. **Given** `select` with no `else`, **Then** `E0213`.
4. **Given** no `workers.stop()`, **Then** the trap is `deadlock`, and lists the three that wait.

### User Story 3 - A server of commands (Priority: P1)

**Independent Test**: `counter-server`, with its four tests.

1. **Given** the session of Chapter 27, **Then** the answers are the ones of the book, while `uptime` counts.
2. **Given** `quit`, **Then** the program ends, with nobody told to stop.

### User Story 4 - Nobody waits for a long loop (Priority: P2)

1. **Given** as many endless calculations as processors, that end only when one more task sets a value, **Then** the program ends.

### Edge Cases

- A group with no task; a group inside a task; ten thousand tasks at once; a task that ends before `join` is called.
- A channel of capacity 1; of a type of size 0; of a resource, that ends with values inside; an end sent through a channel.
- `send` when the last receiver ends while it waits; two `select`s on the two sides of one channel.
- `return`, `try` and `break` out of a `select`; a `select` with the same channel in two cases.
- `stop` before any `start`, twice, and while a task waits in a `select`.
- A trap in one task while another prints; `Text.format` and `Map` in many tasks at once.

## Requirements *(mandatory)*

- **FR-001**: Rules 1 to 25 are in the book, Chapters 25 to 28 and Appendices A, C and E, with their translations.
- **FR-002**: Groups and tasks follow rules 1 to 10. **FR-003**: Stopping, rules 11 to 13.
- **FR-004**: What crosses, rules 14 to 18. **FR-005**: Channels, rules 19 to 22.
- **FR-006**: `select`, `deadlock` and time, rules 23 to 25.
- **FR-007**: Each rule has a case in `tests/etapa-7/pass/`, and one in `fail/` where it refuses something.
- **FR-008**: `check`, `sigs` and `emit` are folders with a file per concern, and the C they give for every case of the suite is the same as before (IMP-055).
- **FR-009**: The editor completes, explains and formats what is new.

## Success Criteria *(mandatory)*

- **SC-001**: `sensor-pipeline` and `counter-server` run as the book shows on Linux, macOS and Windows.
- **SC-002**: The cases of the stage pass under the address and undefined behaviour sanitizers, and the runtime under the thread sanitizer, on Linux.
- **SC-003**: Each program of tasks of the suite gives a right result in 1,000 runs in a row on Linux, and 100 on macOS and Windows.
- **SC-004**: A program that does not use tasks gives the same machine code as in v0.6.0.
- **SC-005**: Ten thousand tasks asleep at once run on the three systems, with at most 8 KiB of memory each on Linux.
- **SC-006**: The time of a value that goes and comes between two tasks, and of creating and ending a task, is measured beside Go's and written in `research.md`; past twice Go's, the cause goes to the owner.

## Assumptions

- The compiler is the Clang of the installation (ADR-0021); GCC on Linux keeps passing the suite.
- Networks and other programs enter later through the same door as a wait inside the system (rule 7).
