# Supervised groups

r[supervised.group]
`task.supervised()` makes a group of the type `task.Supervised`. A trap in one of its tasks ends that task alone, and the program goes on. The message of the trap is written as always.
@ 26: etapa-7/pass/p31

r[supervised.start-only]
A supervised group shall not lend variables to its tasks: `spawn` and `spawn_sized` are refused (`E0513`).
@ 26: etapa-7/fail/f45 etapa-7/fail/f46

r[supervised.cleanup]
What a task that failed owned ends as if it had returned: each `defer` it reached and each `drop` runs, from the last to the first.
@ 26: etapa-7/pass/p32 etapa-7/pass/p36

r[supervised.groups]
The groups that a task that failed had made are stopped and waited for before what the task owned ends.
@ 26: etapa-7/pass/p34

r[supervised.failed]
`failed()` waits for the next failure and gives a `task.Failure`, with the kind of the trap in `kind`, the file in `file` and the line in `line`. It gives `none` when every task of the group has ended and no failure is left.
@ 26: etapa-7/pass/p31

r[supervised.failed.order]
Failures wait in a queue, in the order they happened. `join` does not need them to have been taken.
@ 26: etapa-7/pass/p31

r[supervised.failed.select]
In a `select`, `failed()` is a case with one result, a failure.
@ 26: etapa-7/pass/p33 etapa-7/fail/f48

r[supervised.stops]
Three traps stop the program in a supervised group too: `stack`, `deadlock`, and any trap in a `drop` or in a `defer` that runs because of another trap.
@ 26: etapa-7/trap/t13 etapa-7/trap/t14 etapa-7/trap/t20
