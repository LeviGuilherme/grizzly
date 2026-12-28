# Research: The measures

Machine: Linux x86_64, 4 processors, Clang 18, Go 1.27.5, 2026-12-28. The prototypes are changes of `src/rt/grz_sched.c`.

**R1. Why the lock is slow.** It is given to who waits longest, and that task is asleep: each time the lock is freed, the threads change tasks. In a test with four tasks almost every `lock` waits (7,990,000 of 8,000,000).

**R2. What Go does.** `sync.Mutex` wakes who waits longest, but leaves the lock free, so a goroutine that is running may take it first. After 1 ms without it, the lock is handed to who waits.

**R3. Three prototypes.** The time of one addition by four tasks at one lock (`tests/tasks/speed.py --only contend`), and the longest wait of a task in 8 million additions:

| The lock when it is freed | Time | Longest wait |
| --- | --- | --- |
| goes to who waits longest (today) | 131 ns | 0.4 ms |
| as in Go, the called task on the thread of who frees it | 16 ns | 20 ms |
| as in Go, the called task on any thread that is idle | 31 ns | 4 to 6 ms |
| as in Go, but every unlock looks at the queue | 216 ns | 1.5 ms |
| Go | 60 to 62 ns | 4 to 5 ms |

The third line is the choice: half of Go's time with the same longest wait. The second is faster because one task keeps the lock for whole slices of time, which is not what several tasks are for. With more work inside the lock (a thousand steps) all of them take about the same, and the longest wait of the choice is 1.5 ms.

**R4. The orders of a test.** With `--schedules` there is one thread, and the next task is drawn at each operation that others can see. Freeing a lock is one of them already, so a task that arrives first is one more order to try. The 1 ms is of the virtual clock.

**R5. Printing.** With tasks, what one call prints is joined in a buffer of the task and written at once. For `io.println("{i}")`, 5 million times to a file that throws it away, that is 0.22 s against 0.08 s. Three parts made it slow: the place of what belongs to the task was asked for up to nine times a line, the mark that says there is text to flush was written each time by an operation of all the threads, and the end of the line was a piece of its own. Without them it is 0.145 s, 1.7 times. What is left is mostly the lock of the C library: the same loop in C takes 0.05 s, and 0.10 s once the program has had a second thread.

**R6. The suite.** `bench/run.py` asks for a version in C of each program and gives ratios to it. C has no tasks, and a version with threads would compare something else, so a program of tasks names Go as its reference.

**R7. The generator.** The one of 2026-12-24 found BUG-050 to BUG-055 in minutes, by writing at random and dropping what the compiler refuses. `tests/fuzz/drops.py` writes programs from a model of when values end, which covers one part. The sanitizers and the two builds are the oracle here, and no model is needed.
