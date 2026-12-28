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

**R8. What the generator found.** Each fix of BUG-050 to BUG-055, taken out, is found in less than 30 s with 4 jobs (seed 1), and reduced to between two and six lines. Two changes made it so: the release build runs without the sanitizers, whose memory hides BUG-055, and a line whose parts change what the next ones read is compared with its parts computed one by one, which is the only way to see BUG-053. In its first minute over the compiler of this plan it found BUG-068: `io.println("{} {}", t, grow(&t))` read freed memory, and v0.6.0 accepts it too. An hour of it (7,572 programs, 1.35 million lines) found BUG-070: with `ref Text r = &t`, `r.append(t.trim())` read the block that `append` had just freed, and so did a closure that changes a list and is called in the position of that list. Both are lines nobody had written in a test. A second hour found, after 49 minutes, BUG-071: a closure captured a list and a reference that changes it, and its body, a function of its own, could not know that they were one place. While that was corrected BUG-072 was found by hand: `if (head(l) is some s && grow(&r) == 7)`. The generator did not write conditions that go on after a name, nor a struct with a closure, and now it writes both. The hour after these fixes (5,865 programs, 1.03 million lines, seed 3) found nothing, which is SC-006.

**R9. The programs of tasks, before and after.** Median of the time in seconds, against Go:

| Program | Before | Now | Go |
| --- | --- | --- | --- |
| `sensor_pipeline` | 9.6 | 1.3 | 0.75 |
| `counter_server` | 1.15 | 0.27 | 0.29 |
| `task_ping` | - | 0.34 | 0.40 |
| `task_start` | - | 0.35 | 0.48 |
| `task_workers` | - | 0.47 to 0.53 | 0.43 |
| `task_idle` | - | 0.96 | 0.55 |

Four causes. A `select` with a limit of time called a thread each time it waited. `read_line` wrote out what was pending, and lent its thread, for a line that was already in the buffer: a program without tasks that answers a million commands from a file goes from 0.81 s to 0.08 s. A task that waited at a channel was called to try again, and often found the channel full or empty once more: now who calls it does the exchange. The only task in the queue of a thread was taken by an idle thread, and two tasks that talk went to different processors: it now stays for 15 microseconds.

**R10. What stays behind Go.** In `sensor_pipeline` two tasks send to a channel of 4 places from different threads and meet at its lock: with one or two processors the times are the same as Go's (IMP-099). `task_idle` starts 20,000 tasks, each with a stack that the system has to map (IMP-100).
