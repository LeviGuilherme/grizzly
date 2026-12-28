# What is known of a function

r[effect.notes]
The compiler knows, for each function, the pools it changes, the locks it takes and in which order, whether it may wait, and how much stack it uses. It counts what the functions it calls do. A program writes none of this, and `grizzly doc` shows it.
@ 26: etapa-7/fail/f10 etapa-7/fail/f33 etapa-7/fail/f41

r[effect.closure]
A closure given as an argument is known at the call, as a function called by its name is.
@ 26: etapa-7/pass/p25

r[effect.unknown]
A function known only when the program runs, kept in a `fn` or called through a `dyn`, may change any pool, take any lock and wait.
@ 26: etapa-7/fail/f36

r[effect.pure]
`@pure` in the type of a `fn`, or in a function of an interface, promises that the function changes no pool, takes no lock and does not wait. A function that may do one of these shall not be put there (`E0205`).
@ 26: etapa-7/fail/f37 etapa-7/pass/p25

r[effect.changes]
`@changes` promises only which pools a function may change. It says nothing of locks and waits.
@ 24, 26: etapa-7/fail/f36
