# What tasks may use

The rules of references hold between tasks as they do inside a function. They are what makes a data race impossible.

r[share.lent]
What a task was lent is in use from the line that starts it until the `join` of its group.
@ 25, 26: etapa-7/pass/p02 etapa-7/fail/f06

r[share.write]
While a task may change a variable, no other task and no line of the function that made the group shall use it (`E0501`).
@ 25, 26: etapa-7/fail/f02 etapa-7/fail/f06

r[share.read]
Any number of tasks may read the same variable at the same time, while nobody changes it.
@ 26: etapa-7/pass/p02

r[share.outlives]
What a task was lent, and what the references inside a value given to it refer to, shall last until `join` (`E0504`).
@ 26: etapa-7/fail/f07

r[share.pool]
A pool counts as a variable: the pools that the functions of a task change and read are in use by that task until `join`, whether or not the line that starts it names them (`E0501`).
@ 26: etapa-7/fail/f10 etapa-7/fail/f11 etapa-7/pass/p12

r[share.arena]
Asking an arena for memory changes it. Two tasks shall not ask the same arena for memory, nor shall a task and who made its group (`E0501`). A value that grows in an arena, such as a `List`, asks the arena when it may grow.
@ 26: etapa-7/fail/f12 etapa-7/pass/p13

r[share.arena.unknown]
Two values that a function received may grow in the same arena, so the function shall not give both to tasks that may make them grow (`E0501`).
@ 26: etapa-7/fail/f13

r[share.arena.sent]
A value sent through a channel goes on asking the arena it came from, and who sent it shall not ask that arena while the group lasts (`E0501`).
@ 26: etapa-7/fail/f22

r[share.heap]
Any number of tasks may ask `mem.heap` for memory at the same time.
@ 26: etapa-7/pass/p13

r[share.split]
`slice.split(&slice, at, closure)` calls the closure with two slices, the elements before the position `at` and the ones from it on, which may go to different tasks. Each may be divided again.
@ 26: etapa-7/pass/p26

r[share.split.lent]
While the closure of `slice.split` runs, the slice it was given shall not be used (`E0501`), and neither part shall be kept after it ends (`E0508`).
@ 26: etapa-7/fail/f38 etapa-7/fail/f39

r[share.split.bounds]
`slice.split` with a position after the end traps with `bounds`, at the line of the call.
@ 26: etapa-7/trap/t09
