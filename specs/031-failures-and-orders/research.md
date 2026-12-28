# Research: Failures and orders

What is proposed here is a design. Each point marked **to prove** is measured in the first milestone, and if one fails the plan comes back to the owner before anything else is built.

## R1. How the values of a task that failed are dropped

- **Options**: (a) the exceptions of the C compiler, with `cleanup` variables; (b) every function gives back whether it failed, tested at each call; (c) a list, kept by the task, of the values that are alive and need a `drop`.
- **Decision**: (c). (a) needs a different unwinder on Windows, on macOS and in firmware, and it is the part of a C compiler where they differ most. (b) puts a test in every call of the program. With (c) a value enters the list when it is made and leaves when it is moved or dropped, which is two or three writes to memory, only for types with a `Drop`, and only in a program that calls `task.supervised()` (rule 8). A trap runs the list, the last first, and the task ends without going back through its calls: its stack is given back whole.
- **Proof, the points where a value changes place**: held. A prototype in `src/emit` lists each variable, parameter, hidden value and part of an expression that owns something. The compiler already leaves zeros in the place a value moved from, and to drop zeros does nothing, so a value that moved needs no write of its own. Two things are added to the design: a value in the middle of an expression is listed when what comes after it may trap, and not only when it may leave by a `try`; and a `defer` runs too, as a function of the variables it uses, because the task ends as if it had returned.
- **Proof, the cost**: did not hold. Linux x86_64, Clang, the best of 9 to 15 runs, on a machine whose own noise reached 10%, and more on `map_lookup`:

  | Program | With the list |
  | --- | --- |
  | `letters`, `registry`, `text_parts` | no loss measured |
  | `text_build`, `map_lookup` | from none to +15% between rounds, inside the noise of the machine |
  | `list_ops`, one list that is filled 200,000 times | +19% to +33%, about 0.2 ns for each `push` |
  | a list of eight numbers, made two million times | +46% to +61%; +21% with the two changes below |

  The cause is not the list, which is two or three writes. A value that the list points at has to be in memory and not in registers, and the C compiler no longer knows what its fields hold, such as which allocator the list has. Two changes reduce it for small values: the error of a `T!E` beside its value and not over it, and a move made field by field. Neither takes it under 5%.
- **Proof, the exceptions of the C compiler**: measured too, as (a) with `cleanup` variables and `-fexceptions`: `list_ops` +18% to +51%, the small lists +31% to +60%, `letters` up to +78%, `text_build` up to +21%. Values stay out of registers for the same reason. It is not faster than the list, so (a) does not come back.

- **As built** (2026-12-27, the same machine, the best of 9 runs, a program with `task.supervised()` against the same one with `task.group()`): `list_ops` +7%, the small lists, `text_parts` and `map_lookup` within noise, `text_build`, `registry` and `letters` faster, the last by 40%. The list only has what can still be needed: a group ends in the runtime, and a value is not listed when nothing after it can stop the task. The gains are of the C compiler, which lays out the same loops in another way; they are not a promise.
- **As built, what the proof did not see**: a `ref` parameter is `restrict` in C, which says that nobody else reaches the value while the function runs, and what ends a failed task does. A program with supervised groups has no `restrict`. The end of a value may also stop half way, by a trap in a `drop` of the program: each one is marked when it begins, and the list goes on from there without running it twice.
- **As built, the traps at each check**: `tests/tasks/fail_everywhere.py` puts the `main` of a program in a supervised task and makes each check it passes through fail, one run for each, with the sanitizers of addresses and of leaks. About 3,500 traps in 300 programs of the suite leave nothing behind. One case stays open and is not tested: an allocator of the program that traps while a `Map` or a pool changes one block for another loses the new block.

## R2. `failed()` and `poisoned`

- **Decision**: a group keeps its failures in a list, and the wait for one is a case of `grz_select`, like the end of a time. A lock is freed by the `defer` of `lock`, which is in the list of R1. While its task fails, freeing a lock that it had before the trap marks it instead, and calls everyone who waits for it. The runtime looks at one counter to know that no task is failing.
- **Decision**: a failure waits in its group only after the task ended what it owned, so who starts another task in its place finds the files and the ends free. The channel may then be over before the failure is seen: who restarts a task keeps an end of its own (Chapter 26).
- **Decision**: a task with a calculated stack ends on another stack, given by the system, because the size does not count what a trap runs.

## R3. `deadlock` for each group

- **Decision**: a task can be woken by a task that runs, by a time, by an input, or by another that can be woken and that holds the other end of its channel, its lock, or belongs to the group it joins. The watcher, which already looks every 10 ms, marks from the tasks that run what can still be reached, and only for a group in which nobody ran since it last looked. What is not reached is stuck. An end whose holder is not known, such as one inside a value on its way through a channel, counts as held by who runs.
- **Proof**: holds on paper, with no work at a `send` or a `receive`; no prototype was built. Each end has a record in its channel, guarded by the lock of the channel, with the task that holds it. It is made when the end is made, changes when a task is started with a job whose type shows the end, and goes when the end closes.
  - An end that goes where its type does not show it (inside a list, a `Closure`, a `dyn`, or through a channel) has no known holder, and counts as held by who runs.
  - Tasks that are lent something that holds a channel, an end or a group count as one: what one of them can do, all can.
  - Who made a group can stop it, which wakes its tasks, so a group is stuck only when who made it cannot run either.
  - A task that waits for a lock counts as one that can be woken while anything runs: the holder of a lock is not recorded, so as not to slow every `lock`. Such a group is found only when the whole program stops, as today (rule 10).
  - The answer is taken with the locks of the channels held. A task that is stopped does nothing until it is woken, and to wake it takes one of those locks, so what is seen is true at one instant.

- **As built** (2026-12-27), simpler than the proof and with no work at an end that opens or closes:
  - A channel keeps who made its ends, and a task keeps the channels of the ends it got when it started, whose places the compiler reads from the type of the job. Neither forgets an end that was given away or closed, which may only hide a `deadlock`.
  - The watcher holds the locks of the groups and not the ones of the channels, and a task that is woken meanwhile does not go on until it ends. What waits at the start and at the end waited all the time between.
  - `join` can be woken only when every task of the group can, so a stuck group inside a task is found while another task of the outer group works.
  - An end that goes through a channel, and a channel that is a variable of a module, count as held by who runs. A variable of a module, or a channel, whose type hides an end turns the search off for the program.
  - Found in under 20 ms in the four cases of rule 9. With 30,000 tasks waiting, a look takes 3 ms, and the next one comes after at least 50 times that. The times of `tests/tasks/speed.py` did not change.
  - With the watcher made to look without a pause, 60 runs of each program of the suite gave no false `deadlock`. The case of rule 10 fails when any of the three sources of holders is taken out.

## R4. Chosen orders

- **Decision**: a build of the tests for `--schedules` has one thread, and the scheduler takes the next task by a generator of numbers that starts at the seed, written here so that it is the same on every system. The points where a task gives its place (rule 13) are calls that already enter the runtime, but for `Atomic` and the free lock, which gain one in this build only.
- **Decision**: the clock starts at zero and moves only when no task is ready. A wait on the outside, such as a line of input, waits for real.
- **Alternatives**: every possible order, as `loom` does for Rust: complete for small tests, and impossible for the ones of a program.
- **As built** (2026-12-27): the same C file with `GRZ_CHOSEN`, each order in a process of its own, as many at a time as the machine has processors; the seed goes in the environment. 1,000 orders of a small test take 2 s after the build, and 100 orders of a test that sleeps for 30 and 60 seconds take a quarter of a second.
  - Each look at the clock, each step and each turn also moves it by a microsecond. Without this, a loop that asks for the time, or for a value that another task writes after a `sleep`, never ends.
  - `lock_both` takes the two locks in an order that does not depend on their addresses, and the keys of the hashes are fixed, so a seed gives the same steps with Clang and GCC, with the sanitizers and in the release build.
  - The test itself tells, at the first number it draws, that it has more than one order. The others run once.
  - The search of R3 runs at every 4,096 steps, so a part that is stuck is found here too.
