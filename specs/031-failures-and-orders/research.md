# Research: Failures and orders

What is proposed here is a design. Each point marked **to prove** is measured in the first milestone, and if one fails the plan comes back to the owner before anything else is built.

## R1. How the values of a task that failed are dropped

- **Options**: (a) the exceptions of the C compiler, with `cleanup` variables; (b) every function gives back whether it failed, tested at each call; (c) a list, kept by the task, of the values that are alive and need a `drop`.
- **Decision**: (c). (a) needs a different unwinder on Windows, on macOS and in firmware, and it is the part of a C compiler where they differ most. (b) puts a test in every call of the program. With (c) a value enters the list when it is made and leaves when it is moved or dropped, which is two or three writes to memory, only for types with a `Drop`, and only in a program that calls `task.supervised()` (rule 8). A trap runs the list, the last first, and the task ends without going back through its calls: its stack is given back whole.
- **To prove**: the cost on lists and texts (SC-004), and that emission knows every point where a value changes place.

## R2. `failed()` and `poisoned`

- **Decision**: a group keeps its failures in a list, and the wait for one is a case of `grz_select`, like the end of a time. A `Mutex` is entered in the list of R1 while it is held, and what runs for it marks the lock and frees it.

## R3. `deadlock` for each group

- **Decision**: a task can be woken by a task that runs, by a time, by an input, or by another that can be woken and that holds the other end of its channel, its lock, or belongs to the group it joins. The watcher, which already looks every 10 ms, marks from the tasks that run what can still be reached, and only for a group in which nobody ran since it last looked. What is not reached is stuck. An end whose holder is not known, such as one inside a value on its way through a channel, counts as held by who runs.
- **To prove**: that the holder of an end can be kept when the end is given to a task, without a cost at each `send`.

## R4. Chosen orders

- **Decision**: a build of the tests for `--schedules` has one thread, and the scheduler takes the next task by a generator of numbers that starts at the seed, written here so that it is the same on every system. The points where a task gives its place (rule 13) are calls that already enter the runtime, but for `Atomic` and the free lock, which gain one in this build only.
- **Decision**: the clock starts at zero and moves only when no task is ready. A wait on the outside, such as a line of input, waits for real.
- **Alternatives**: every possible order, as `loom` does for Rust: complete for small tests, and impossible for the ones of a program.
