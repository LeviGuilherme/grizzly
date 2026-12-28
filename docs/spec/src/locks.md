# Atomics and locks

## `Atomic<T>`

r[atomic.type]
An `Atomic<T>` holds an integer of up to 64 bits or a `bool`; `T` shall be one of those (`E0205`). It starts at zero, or `false`, with `{}`, and at another value with `sync.atomic(value)`.
@ 26: etapa-7/fail/f23 etapa-7/pass/p21

r[atomic.owner]
An atomic is never copied (`E0503`).
@ 26: etapa-7/fail/f24 etapa-7/fail/f29

r[atomic.shared]
The functions of an atomic take it for reading, so any number of tasks may call them at the same time.
@ 26: etapa-7/pass/p21

r[atomic.operations]
`get` reads and `set` writes. `swap` writes and gives the value before. `compare_set(expected, value)` writes only when the value is the one expected, and says whether it wrote. `add` and `sub` give the value before; they are only for integers (`E0702`).
@ 26: etapa-7/pass/p21 etapa-7/fail/f25

r[atomic.whole]
Each operation happens at once: no task sees part of it. All tasks see the operations of every atomic of the program in the same order.
@ 26: etapa-7/pass/p21

r[atomic.overflow]
An `add` or a `sub` whose result does not fit in the type traps with `overflow`.
@ 26: etapa-7/trap/t06

## `Mutex<T>`

r[mutex.type]
A `Mutex<T>` protects a value of any type. It starts at the zero value of the type with `{}`, and `sync.mutex(value)` moves a value into it.
@ 26: etapa-7/pass/p23

r[mutex.lock]
`lock(closure)` waits until the lock is free, calls the closure with a reference to the value, and frees the lock when the closure ends, by any path. It gives what the closure gives.
@ 26: etapa-7/pass/p23

r[mutex.inside]
The value is reached only inside `lock` (`E0303`), and a reference to it, or to a part of it, shall not leave the closure (`E0504`, `E0508`).
@ 26: etapa-7/fail/f30 etapa-7/fail/f32

r[mutex.keeps]
A reference put in a value that a lock protects shall refer to what lasts as long as the lock (`E0508`).
@ 26: etapa-7/fail/f31

r[mutex.waits]
A task that waits for a lock gives its thread to others.
@ 26: etapa-7/pass/p24

r[mutex.fair]
A free lock goes to who asks first, which may be a task that is running and not the one that waits. A task that has waited for more than 1 ms gets the lock before the ones that ask later.
@ 26: etapa-7/pass/p40

r[mutex.priority]
A task that holds a lock runs with the highest priority among the ones that wait for it.
@ 26: none, which task runs first depends on the threads of the system

r[mutex.poisoned]
A lock held by a task that failed, in a [supervised group](supervised.md), stays marked, and asking for it again traps with `poisoned`.
@ 26: etapa-7/pass/p35 etapa-7/trap/t15

## The order of locks

r[lock.order]
When a program takes one lock while it holds another, no other place of the program shall take them in the opposite order, and no chain of any number of locks shall close a turn (`E0511`). The functions called while a lock is held count, whether or not two tasks run them.
@ 26: etapa-7/fail/f33 etapa-7/fail/f34 etapa-7/pass/p25

r[lock.again]
A lock shall not be taken again while the same task holds it (`E0511`).
@ 26: etapa-7/fail/f35

r[lock.name]
For the order, a lock is known by its name: the global, the variable of the function, or the field of the type it is in. The locks in the same field of different values count as the same one.
@ 26: etapa-7/fail/f35 etapa-7/pass/p25

r[lock.reference]
A reference to a lock has the name of the lock it was made from. When only the run says which lock it is, it may be any lock: it may be taken alone, and shall not be taken together with another (`E0511`).
@ 26: etapa-7/fail/f40

r[lock.unknown-call]
While a lock is held, a function known only when the program runs, a stored `fn` or one of a `dyn`, shall not be called (`E0511`), unless its type is [`@pure`](effects.md#effect.pure).
@ 26: etapa-7/fail/f36 etapa-7/pass/p25

r[lock.both]
`sync.lock_both(a, b, closure)` takes two locks of the same type, in an order that does not depend on the order of the arguments, and calls the closure with a reference to each value.
@ 26: etapa-7/pass/p25

r[lock.both.same]
`sync.lock_both` with the same lock in the two places traps with `contract`.
@ 26: etapa-7/trap/t08

r[lock.group]
Waiting for a group while holding a lock that one of its tasks waits for traps with `deadlock`. The compiler does not see this one.
@ 26: etapa-7/trap/t07
