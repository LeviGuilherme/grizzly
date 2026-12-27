# Research: Shared data

Measured on 2026-12-27, Linux x86-64, 4 processors, Clang 18, Go 1.27.5.

## R1. The cost of a lock and of an atomic

A prototype in C, a word that is free or held, beside Go's `sync.Mutex` and `sync/atomic`:

| | Prototype | Go |
| --- | --- | --- |
| Lock and free, alone | 16.0 ns | 17.8 ns |
| Four threads that want it | 79.8 ns | 92.1 ns |
| `add` | 6.8 ns | 5.9 ns |
| `add` that never writes a sum that does not fit | 11.5 ns | |

- **Decision**: a lock is one word of the program and calls the scheduler only when it is held. The prototype gives its turn to the system where the real one parks the task, so the second line is measured again.
- **Built and measured** (`tests/tasks/speed.py`): a lock alone 14.1 ns against 15.6 of Go, four tasks at one lock 118.6 against 86.8, `add` 6.0 against 5.6. All under twice Go (SC-005). The second line is the price of the fixed turn: the lock is given to who has waited longest, and is never free in between.
- **Decision**: `add` adds and then checks. The sum that does not fit is there for an instant, and the program ends with the trap.

## R2. The lock and the scheduler

- **Found**: a channel already has what a lock needs: a short lock, a list of who waits, and the call of the first one (`grz_waiters_call`).
- **Decision**: `lock` that finds the lock held writes the task in a list, as `grz_select` does, and who frees it calls the first. A program with no task has no scheduler; there the lock can only be free, because rule 11 refuses the other case, and what the compiler does not see is the trap `deadlock`.

## R3. The order of the locks

- **Found**: `src/changes.rs` finds what each function does to the pools over the graph of calls, until nothing grows, and `borrow` reads it. Stored functions, `dyn` and `drop` are already followed there.
- **Decision**: a module beside it notes, for each function, the locks it takes, the pairs "this one while that one is held", and whether it may wait. The pairs of the whole program are a graph; a cycle is the error. The name of a lock is a global, a local, a type and a field, or the number of a parameter, exchanged for the caller's at each call.
- **Limit**: two elements of one list are one lock, so code that is right may be refused. `lock_both` is the way out, and the message says so.

## R4. Globals

- **Found**: the parser reads a variable outside a function as a function with no `(`. A `const` and a pool are the only values a module has.
- **Decision**: a new item of a module, emitted as a static of C that starts at zero or at a constant. `borrow` treats it as a place that every task may read.

## R5. A slice in two parts

- **Found**: a type with two slices does not work for two tasks, because a closure captures the whole variable (`E0501`). A function that gives the two parts to a closure works with the compiler of plan 1, with no new rule: a task filled each part of an array of eight, and the output was right.
- **Decision**: `split` is written in Grizzly, in the library, and receives a closure, as `lock` and `lock_both` do.

## R6. What `lock` gives

- **Found**: a function of the library that returns what its closure returns compiles when there is a value, and is `E0201` when the closure gives none ("a `void` function returns no value", in the instance).
- **Decision**: in a template, `return f(...)` is accepted when both give `void`.

## R7. The programs that use none of this

- **Found**: the C of the programs of stages 1 to 6 and of `bench/` was compared with the one of the compiler before this feature (SC-004). It is the same, `bench/` included, but for the constants that have a struct inside: its fields are now written by name, the same value in the same bytes. GCC refuses the short form where a field is an array, and a field that is an enum whose first variant is not zero got zero.
