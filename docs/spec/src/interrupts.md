# Tasks and interrupts on a chip

What the pages on concurrency say holds on a chip. This page says what is different there.

r[chip.group]
A program for a board makes its groups with `task.group_in`, and shall not use `task.group` or `task.supervised` (`E0305`).
@ 26: etapa-8/fail/f80 etapa-8/pass/p42 etapa-8/pass/p43

r[chip.stack]
The stack of a task on a board never grows, and has room for the largest handler of an interrupt, which runs on the stack of who it stops. One that cannot be calculated shall be declared (`E0512`).
@ 26, 30: etapa-8/fail/f81 etapa-8/pass/p43

r[chip.turn]
One task runs at a time. A task that becomes ready runs at once when its priority is higher than the one of the task that runs. A task that does not wait leaves the processor after 10 milliseconds when another of the same priority, or of a higher one, is ready.
@ 26: etapa-8/pass/p42 etapa-8/pass/p44 etapa-8/pass/p48 etapa-8/pass/p55 etapa-8/pass/p56

r[chip.sleep]
With no task ready the processor sleeps until the next interrupt, or until the next time that a task waits for. When neither can come the program traps with `deadlock`. The search for a group that is stuck while other tasks run is not made on a board.
@ 26, 30: etapa-8/trap/t06 etapa-8/trap/t12

r[chip.timer]
A program that uses tasks or time leaves to the library one timer of the chip: the `SYSTIMER` of the ESP32-S3, and the timer 1 of the ATmega328P.
@ 30: none, it is what the library takes: `tests/boards.rs` runs programs with it

r[interrupt.handler]
`interrupt(irq, handler)` of a group gives `handler` to it. The type of the handler declares `task.Handler`, and `handle` runs each time that the interrupt `irq` comes. The function exists only for a board (`E0305`).
@ 30: etapa-8/pass/p47 etapa-8/pass/p50 etapa-8/fail/f87

r[interrupt.handler.values]
What a handler holds follows the rules of what `start` receives, and is of the handler until the `join` of its group (`E0501`).
@ 30: etapa-8/fail/f90 etapa-8/pass/p47

r[interrupt.alone]
A handler runs with the interrupts off: nothing stops it, neither a task nor another handler. A task that it made ready runs after it.
@ 30: etapa-8/pass/p47 etapa-8/pass/p48

r[interrupt.once]
An interrupt has at most one handler. To give it a second one while the first is there traps with `contract`.
@ 30: etapa-8/trap/t08

r[interrupt.end]
`stop()` of a group turns off the interrupts of its handlers, and its `join` waits for that and ends the handlers.
@ 30: etapa-8/pass/p47 etapa-8/trap/t12

r[interrupt.waits]
A handler shall not wait, neither in `handle` nor in what it calls, however far (`E0803`). Waits are `join`, `sleep`, `yield`, `receive`, `send`, `failed`, a `select` with no `else`, the `lock` of a `Mutex` and `hardware.wait_until`. A call through a `fn` or a `dyn` counts as each function that the program may keep there.
@ 30: etapa-8/fail/f84 etapa-8/fail/f85 etapa-8/fail/f92

r[interrupt.critical]
`Critical<T>` of `std.sync` keeps a value that `lock` gives to a closure, with the interrupts off until it ends. It exists only for a board (`E0305`).
@ 30: etapa-8/pass/p47 etapa-8/fail/f87

r[interrupt.critical.waits]
The closure given to the `lock` of a `Critical` shall not wait (`E0803`), and shall not lock another one in the contrary order (`E0511`).
@ 30: etapa-8/fail/f86

r[interrupt.atomic]
An `Atomic` serves the tasks and the handlers of a board, with every size it has on a computer.
@ 26, 30: etapa-8/pass/p45
