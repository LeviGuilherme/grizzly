# Research: Tasks and channels

The prototypes were in C, on Linux x86_64 with 4 processors and Clang 18, and were thrown away. They answer whether the design works; the numbers of the release come from SC-006.

## R1. Who runs, and a long loop

- **Decision**: tasks with a stack of their own over a few threads of the system, one per processor. A task leaves its thread only where it waits, yields or ends. A watcher looks every 10 ms: a thread that is still in the same task while others are ready gets a companion, which takes the ready tasks. The extra thread sleeps when it is no longer needed. A wait inside the system (`io.read_line`) is the same case.
- **Evidence**: four endless loops on four threads, and a fifth task that ends them: the program ended in 29 ms, with one extra thread.
- **Alternatives**: a signal that interrupts the task, as Go does, is not safe here, because the task may be inside `malloc` or `printf` of the C library, holding its lock. A test at every turn of every loop costs time in every program, against the goal of ADR-0017. One thread per task does not give ten thousand tasks at a low price.
- **Consequence**: Chapter 26 says that the scheduler changes the tasks by time "with the help of the operating system", and that is what happens. The chapter gains the sentence that says how. A program with hundreds of endless calculations has hundreds of threads; the limit is 512, and is written in the book.

## R2. The change from one task to another

- **Decision**: a few lines of assembly for x86_64 and arm64 on Linux and macOS, and the fibers of the system on Windows, which keep what Windows knows about a stack. The sanitizers are told of each change (`__sanitizer_start_switch_fiber`).
- **Evidence**: 13 ns per change. The same prototype runs clean under GCC's address sanitizer with those calls. macOS, Windows and arm64 were not tried here: they are the first task of the runtime (T008), before anything is built on it.
- **Alternatives**: `ucontext`, which makes a system call at each change and is deprecated on macOS.

## R3. The queues

- **Decision**: a queue per thread, with a place for the task that was just woken, which runs next on the same thread; idle threads steal from the queues of the others. Three levels, one per priority.
- **Evidence**: 300,000 values that go and come between two tasks:

| | Time |
| --- | --- |
| One queue for all the threads | 3625 ms |
| With the place for the woken task | 55 to 67 ms |
| Go 1.27 | 140 ms |

- **Consequence**: the place is not a detail. A task may wait in it while its thread calculates, so the watcher of R1 looks at it too.

## R4. The stacks

- **Decision**: 1 MiB of addresses reserved per task, of which the system gives memory only to what is touched, with a page that cannot be touched at the end. A handler with a stack of its own turns a touch there into the trap `stack`. Functions with large frames touch each page in order (`-fstack-clash-protection`, and what Windows does by itself), so that none jumps over the end. The stacks of tasks that ended are used again.
- **Evidence**: 4.1 KB per idle task. Creating a task costs 16 µs when each one asks the system for a stack, 6 µs with used stacks, and 0.6 µs in Go: what is left is the lock and the first touch of the memory, and T022 works on it. Linux gives a process 65,530 areas of memory, and each stack takes two: about 32,000 tasks at once, which the book will say.
- **Later**: plan 3 calculates the size, and a small stack does not need pages of its own.

## R5. What the compiler already has

- **Decision**: a group keeps the loans of its closures as any value that holds references does, and `join`, which consumes it, ends them. So rule 14 is the rule of today, over a type of the library. Pools are what `changes` already finds, kept as a loan of the group (rule 15).
- **What is new**: rule 16. A list with an allocator holds a `const ref` to it, which today counts as reading. Two tasks that only "read" the same arena would race. The type says whether a value reaches an allocator that is not `mem.heap`, and the loan is then for writing.
- **What is written in Grizzly**: `std/task.grz`, `std/sync.grz` and `std/time.grz`, over a small group of functions of the runtime (ADR-0026).

## R6. What the runtime shares

- **Found**: `grz_site`, `grz_sink`, `grz_out_pending` and the path of an error are variables of the whole program. With tasks each one belongs to the thread or to the task, because a task may go on in another thread after it waits.
- **Decision**: the runtime of tasks is a header of its own, `src/rt/grz_sched.h`, included only in a program that uses tasks; the others keep the variables, and the machine code, they have (SC-004).

## R7. `select`

- **Decision**: a wait is written in the list of each channel or timer of the cases, and the first to happen takes the task out of the others. The case is chosen from a random place, so that a busy channel does not hide another. The expression of each case is evaluated once, before waiting.

## R8. `deadlock`

- **Decision**: the program is stopped when no thread has a task, none is inside the system and no timer is counting. That is exact, and costs nothing while the program runs.
- **Evidence**: the prototype stops with a task that waits for a channel nobody sends to.
- **Per group (plan 4)**: a group may be stopped while others run. Each end of a channel says which task owns it, updated only when a value is given to a task or sent; a wait whose other ends all belong to stopped tasks can never end. No false alarm is accepted.

## R9. The speed, beside Go

`tests/tasks/speed.py` on Linux x86-64, 4 processors, Go 1.27.5, the median of 11 runs less the time of a run with nothing to do:

| | Grizzly | Go | Grizzly / Go |
| --- | --- | --- | --- |
| A value that goes and comes | 294 ns | 351 ns | 0.84 |
| A task created and ended | 1025 ns | 542 ns | 1.89 |
| A value through a channel of 64 | 46 ns | 45 ns | 1.03 |
| Memory of a task asleep, of 10,000 | 3.0 KiB | 1.3 KiB | 2.36 |

- **Found**: creating and ending a task took 4.6 µs at first, 8 times Go's. Three causes, all of them removed: each task that became ready called a thread that rested, which found one short task and rested again; each task had a new stack from the system even when it had not run yet; and the memory of a task was given back by a thread other than the one that asked for it, so both waited for each other inside `malloc`.
- **Decision**: a thread with nothing to do looks for 20 µs before it rests, at most half of them at once, and while one looks nobody is called. A task has a stack only when it first runs, most often the one of a task that just ended. The task that starts others frees the ones that ended.
- **What is left**: on one processor the same work takes 350 ns a task, so the rest is the threads sharing the queue and the group. It is under twice Go's (SC-006), and the memory is under 8 KiB (SC-005).

## R10. What the repeated runs found

`tests/tasks/repeat.py` runs each program of tasks 1,000 times on Linux and 100 on macOS and Windows (SC-003), in the `Tasks` workflow. It found three defects no single run showed:

- **A deadlock that was not one**: the watcher took a task out of the times when every thread rested, and before the task was in a queue the last thread saw nothing to do and no time counting. The watcher now says that it has a task in its hands. The case `alarm` of `tests/tasks/runtime.c` failed in 7 of 24 runs before, and in none of 48 after.
- **Late on macOS**: a wait of 200 ms on a condition of the system took 233 ms there, because it wakes several threads at once to save energy, and Chapter 25 lost readings in 93 of 100 runs. A critical timer of `kqueue` took 200.3 ms, so the thread that counts the time waits on one.
- **A program of the suite that closed its channel**: the first tasks ended before the last ones had their ends. Chapter 26 now says to keep an end of each side while the tasks are created.

## R11. For the plans that follow

- **A task that fails alone** (plan 4): the C library's unwinder (`_Unwind_ForcedUnwind`) goes through the functions of a task that trapped and runs the ends of their values, marked with the `cleanup` attribute, with no cost while nothing fails. It works with Clang and GCC at `-O0` and `-O2` on Linux; Windows and macOS are to be tried when that plan is written.
- **The size of a stack** (plan 3): Clang and GCC write the frame of each function with `-fstack-usage`, on Linux. A function put inside another does not appear or its size is in the other. What the C library uses is not in the report.
- **A difference in the book**: Chapter 26 says a call through a stored `fn` cannot be calculated, and ADJ-003, approved after it, says it counts the deepest function stored there. Plan 3 changes the chapter.
