# What happens at a trap

r[trap.end]
A trap that no supervised group keeps ends the program. On a computer the program writes the kind, the file and the line to standard error and exits with the code 101. A board stops, as [the page on targets](targets.md) says.
@ 12, 29: etapa-8/trap/t15 etapa-8/trap/t22

r[trap.handler]
When the main module has a function `on_trap`, it runs after the message of the trap that ends the program. It shall have one parameter, of the type `trap.Info` of `std.trap`, and give no value (`E0205`).
@ 12: etapa-8/trap/t15 etapa-8/fail/f96 etapa-8/fail/f97

r[trap.handler.end]
`on_trap` shall not return (`E0206`). It ends in a loop with no end, or with `trap.end()`, which ends the program as the trap would.
@ 12: etapa-8/fail/f98 etapa-8/fail/f99 etapa-8/trap/t15

r[trap.handler.waits]
`on_trap` shall not wait (`E0803`).
@ 12, 30: etapa-8/fail/f100

r[trap.handler.alone]
The rest of the program is stopped while `on_trap` runs. On a board the interrupts are off. On a computer a task that runs in another processor stops the next time that it would wait or let another one run.
@ 12: etapa-8/trap/t17 etapa-8/trap/t18

r[trap.handler.trap]
A trap inside `on_trap` writes its message and ends the program.
@ 12: etapa-8/trap/t16 etapa-8/trap/t21

r[trap.handler.not]
`on_trap` does not run for a trap that ends only a task of a supervised group, for the end of a stack that leaves none for it, nor under `grizzly test`.
@ 12: etapa-8/pass/p54 etapa-8/test/t01

r[trap.info]
`kind` of a `trap.Info` is a `trap.Kind`, with a variant for each trap of Appendix C. `file` and `line` say where it was. On a target whose traps have no message those two do not exist, and `number` has the number of the trap, which exists only there (`E0305`).
@ 12, 30: etapa-8/fail/f101 etapa-8/fail/f102 etapa-8/trap/t15 etapa-8/trap/t20

r[trap.handler.stack]
On a board `on_trap` runs from the top of the stack of `main`. The stack it needs shall be possible to calculate, and shall fit in the working memory that the variables of the program leave (`E0512`).
@ 12, 30: etapa-8/fail/f103 etapa-8/trap/t19 etapa-8/trap/t20

r[trap.handler.emulator]
In the emulator `grizzly run` waits for `on_trap` for one second, and ends with the code 101.
@ 29: etapa-8/trap/t22
