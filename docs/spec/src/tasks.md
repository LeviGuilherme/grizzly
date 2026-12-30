# Tasks and groups

r[task.task]
A task is a function that runs at the same time as the others, with a stack of its own. Any function may run in a task, and a function that waits is called as any other.
@ 26: etapa-7/pass/p01 etapa-7/pass/p04

r[task.main]
The function `main` runs in no group. `task.stopping()` is always `false` in it.
@ 26: etapa-7/pass/p18

## Groups

r[task.group.create]
Every task belongs to one group. `task.group()` makes a group whose stacks come from the operating system, `task.group_in(allocator)` one whose stacks come from an allocator, and `task.supervised()` a [supervised group](supervised.md).
@ 26: etapa-7/pass/p01 etapa-7/pass/p27 etapa-7/pass/p31

r[task.group.join]
A group shall reach `join` on every path of the function that owns it (`E0510`).
@ 25, 26: etapa-7/fail/f01 etapa-7/fail/f47

r[task.group.join.waits]
`join` returns after every task of the group has ended, and ends the group. A group with no tasks returns at once.
@ 26: etapa-7/pass/p01 etapa-7/pass/p04

r[task.group.nested]
A task may make groups of its own.
@ 26: etapa-7/pass/p05 etapa-7/pass/p30

## Starting a task

r[task.spawn]
`spawn` starts a task that runs a closure. The closure shall have no parameters and no result (`E0205`). What it captures is lent to the task, by the rules of [what tasks may use](sharing.md).
@ 25, 26: etapa-7/pass/p02 etapa-7/fail/f57

r[task.spawn.capture]
A name between brackets, as in `[job] () => ...`, moves into the task instead of being lent.
@ 26: etapa-7/pass/p03 etapa-7/pass/p17

r[task.start]
`start` moves a value into a task, which calls its `run`. The type of the value shall declare `task.Job` (`E0702`).
@ 25, 26: etapa-7/pass/p03 etapa-7/fail/f05

r[task.start.moves]
Who called `start` shall not use the value again (`E0503`).
@ 25, 26: etapa-7/fail/f03

r[task.start.drop]
A value that belongs to a task ends in the task, before `join` returns.
@ 26: etapa-7/pass/p03

r[task.priority]
`start_at` starts a task with a priority: `task.Priority.Low`, `Normal` or `High`. The others have `Normal`. When a thread is free, a task that is ready runs before the ones of lower priority; a task that is running is not taken out of its thread because of a priority.
@ 26: none, which task runs first depends on the threads of the system

## Running

r[task.progress]
A task does not have to give its turn for the others to run: a long loop delays other tasks and does not stop them, while the program has fewer than 512 threads.
@ 26: etapa-7/pass/p06

r[task.order]
The order in which tasks run, and the thread each one runs in, is not specified.
@ 26: etapa-7/pass/p19 etapa-7/pass/p46

r[task.yield]
`task.yield()` lets other tasks that are ready run before the task goes on.
@ 26: etapa-7/pass/p34

r[task.sleep]
`task.sleep(duration)` makes the task wait for that time or more. A wait gives the thread of the task to another one.
@ 25, 26: etapa-7/pass/p04 etapa-7/pass/p07

r[task.duration]
A time shall be a `time.Duration`, never a number (`E0205`). `time.us`, `time.ms`, `time.s` and `time.min` make one. Two of them add and compare.
@ 25, 26: etapa-7/fail/f04 etapa-7/pass/p07

r[task.print]
What one call of `io.print`, `io.println` or `io.write` writes comes out whole: nothing another task writes appears in the middle of it. The order of the writes of different tasks is not specified.
@ 26: etapa-7/pass/p08

## Stopping

r[task.stop]
`stop` asks the tasks of a group to end and interrupts none of them. After it, `task.stopping()` is `true` in those tasks. A second `stop` does nothing.
@ 25, 26: etapa-7/pass/p18

r[task.stop.waits]
After `stop`, in the tasks of the group, `task.sleep` returns at once, a `send` that would wait gives `false` and a `receive` that would wait gives `none`, also when they had been waiting before it.
@ 25, 26: etapa-7/pass/p18

r[task.stop.ready]
After `stop`, a `receive` still gives a value that is in the channel, and a `send` still puts one where there is room.
@ 26: etapa-7/pass/p18

r[task.stop.lock]
`stop` does not end the wait for a lock.
@ 26: etapa-7/pass/p24

r[task.stop.nested]
`stop` reaches the groups that the tasks of the group made, at any depth, and the tasks started after it.
@ 26: etapa-7/pass/p05 etapa-7/pass/p18 etapa-7/pass/p30

## Traps in a task

r[task.trap]
A trap in a task stops the whole program, unless the group of that task is [supervised](supervised.md). The group that counts is the one the task belongs to, not the one of who made it.
@ 26: etapa-7/trap/t02 etapa-7/trap/t16

r[task.deadlock]
When every task of a group waits, who waits for the group waits too, and nothing can wake any of them, the program traps with `deadlock`. What it writes says, for each of them, in which function it waits and for what.
@ 26: etapa-7/trap/t04 etapa-7/trap/t05 etapa-7/trap/t17 etapa-7/trap/t19

r[task.deadlock.line]
The line of the trap is the one where who made the group waits in `join` or, when it waits elsewhere, the one that made the group.
@ 26: etapa-7/trap/t17 etapa-7/trap/t18

r[task.deadlock.certain]
A group that a running task, a time or an input may still wake is no `deadlock`. When a stuck group is found, while the rest of the program works, is not specified; it is found at the latest when the whole program waits.
@ 26: etapa-7/pass/p37 etapa-7/trap/t07
