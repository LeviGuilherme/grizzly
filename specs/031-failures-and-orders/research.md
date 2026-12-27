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

## R2. `failed()` and `poisoned`

- **Decision**: a group keeps its failures in a list, and the wait for one is a case of `grz_select`, like the end of a time. A `Mutex` is entered in the list of R1 while it is held, and what runs for it marks the lock and frees it.

## R3. `deadlock` for each group

- **Decision**: a task can be woken by a task that runs, by a time, by an input, or by another that can be woken and that holds the other end of its channel, its lock, or belongs to the group it joins. The watcher, which already looks every 10 ms, marks from the tasks that run what can still be reached, and only for a group in which nobody ran since it last looked. What is not reached is stuck. An end whose holder is not known, such as one inside a value on its way through a channel, counts as held by who runs.
- **Proof**: holds on paper, with no work at a `send` or a `receive`; no prototype was built. Each end has a record in its channel, guarded by the lock of the channel, with the task that holds it. It is made when the end is made, changes when a task is started with a job whose type shows the end, and goes when the end closes.
  - An end that goes where its type does not show it (inside a list, a `Closure`, a `dyn`, or through a channel) has no known holder, and counts as held by who runs.
  - Tasks that are lent something that holds a channel, an end or a group count as one: what one of them can do, all can.
  - Who made a group can stop it, which wakes its tasks, so a group is stuck only when who made it cannot run either.
  - A task that waits for a lock counts as one that can be woken while anything runs: the holder of a lock is not recorded, so as not to slow every `lock`. Such a group is found only when the whole program stops, as today (rule 10).
  - The answer is taken with the locks of the channels held. A task that is stopped does nothing until it is woken, and to wake it takes one of those locks, so what is seen is true at one instant.

## R4. Chosen orders

- **Decision**: a build of the tests for `--schedules` has one thread, and the scheduler takes the next task by a generator of numbers that starts at the seed, written here so that it is the same on every system. The points where a task gives its place (rule 13) are calls that already enter the runtime, but for `Atomic` and the free lock, which gain one in this build only.
- **Decision**: the clock starts at zero and moves only when no task is ready. A wait on the outside, such as a line of input, waits for real.
- **Alternatives**: every possible order, as `loom` does for Rust: complete for small tests, and impossible for the ones of a program.
