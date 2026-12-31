# Stacks

r[stack.calculated]
The compiler calculates the stack of a task: the deepest path of calls from its function. A call through a stored `fn` or a `dyn` counts as the deepest function the program keeps there. The stack of a task that may reach the same function again cannot be calculated.
@ 26: etapa-7/pass/p27 etapa-7/fail/f41

r[stack.grows]
In a group made by `task.group()` or `task.supervised()`, a stack grows on demand up to 1 MiB, without moving. A task that passes its limit traps with `stack`, and so does `main`.
@ 26: etapa-7/pass/p09 etapa-7/trap/t01 etapa-7/trap/t03 etapa-7/trap/t21 etapa-8/trap/t23 etapa-8/trap/t24

r[stack.exact]
In a group made by `task.group_in`, each task takes from the allocator a stack of the calculated size. A task whose stack cannot be calculated shall declare its size (`E0512`).
@ 26: etapa-7/pass/p27 etapa-7/pass/p29 etapa-7/fail/f41

r[stack.unknown-group]
A function that receives a group follows the rule of `task.group_in`, since the group may be one of those (`E0512`).
@ 26: etapa-7/fail/f41

r[stack.allocator]
The allocator given to `task.group_in` is lent to the group until `join`, and shall not be used before that (`E0501`). A stack that a task left may serve the next one.
@ 26: etapa-7/fail/f42 etapa-7/pass/p27

r[stack.no-room]
Starting a task when there is no memory for its stack traps with `stack`, at the line that starts it.
@ 26: etapa-7/trap/t10

r[stack.declared]
`spawn_sized` and `start_sized` declare the size of the stack in bytes. The size shall be a constant from 1 to 1,048,576 (`E0512`).
@ 26: etapa-7/fail/f43 etapa-7/pass/p28

r[stack.declared.size]
When the stack cannot be calculated, the declared size is its size, in either kind of group. A call that does not fit traps with `stack`, in the function that did not fit, and nothing is written outside the stack.
@ 26: etapa-7/pass/p28 etapa-7/trap/t11 etapa-7/trap/t12

r[stack.declared.ceiling]
When the stack can be calculated, the declared size is a ceiling: the task shall not need more (`E0512`).
@ 26: etapa-7/fail/f44 etapa-7/pass/p28

r[stack.declared.build]
The ceiling is checked by the commands that build the program (`grizzly build`, `run` and `test`), and not by `grizzly check`, because the size of each function is known only after the C compiler runs.
@ 26: etapa-7/fail/f44

r[stack.size]
The number of bytes a function uses is not specified: it changes with the system, with the version of the C compiler and with `--release`.
@ 26: none, the number is what may change
