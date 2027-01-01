# Restrictions

A **restriction** is something that a package, or one function, promises not to do. The compiler holds the code to it, and what the program does never changes because of one.

r[forbid.list]
`forbid` in the project file is a list of `recursion`, `allocator`, `float`, `panic` and `trap`. Another word, or one that is there twice, is `E0306`.
@ 30, 34: etapa-8/pass/p72 etapa-8/fail/f147

r[forbid.what]
Code that does what its package forbids is `E0905`, in the place where it does it. A restriction applies to the code of the package for every target, and to each instance of a template. It does not apply to the tests of the package, nor to its dependencies.
@ 30: etapa-8/pass/p72 etapa-8/fail/f144 etapa-8/fail/f146

r[forbid.recursion]
`recursion` forbids a function that may call itself, directly, through other functions, or through a function kept as a value.
@ 30: etapa-8/fail/f142

r[forbid.allocator]
`allocator` forbids a value of `mem.Allocator`, or of a type that is one, in a variable, a parameter, a field or an expression.
@ 30: etapa-8/fail/f143

r[forbid.float]
`float` forbids `f32`, `f64`, `F16` and `Bf16`, and a number with a decimal point.
@ 30: etapa-8/fail/f144 etapa-8/fail/f151

r[forbid.panic]
`panic` forbids a call of `panic`.
@ 30: etapa-8/fail/f145

r[forbid.trap]
`trap` forbids a place where a trap is possible, a `panic` included. A call of a function of the library or of a dependency that has such a place is one too, and so is a call through a `fn` or a `dyn`. A call of a function of C counts as a call of every function of the program with `@export`, since C may call them. The end of the stack is not one: `forbid.recursion` leaves it calculated.
@ 30: etapa-8/pass/p72 etapa-8/pass/p84 etapa-8/fail/f146 etapa-8/fail/f153

r[no-traps.function]
A function with `@no_traps` shall have no place where a trap is possible (`forbid.trap`), and neither shall a function that it calls. One that has is `E0905`, once for each function, in the first of those places.
@ 30: etapa-8/pass/p71 etapa-8/fail/f140 etapa-8/fail/f148 etapa-8/fail/f152

r[no-traps.contract]
Inside a function its contract is known. A call of a function with a contract that the arguments may not meet is a place of who calls.
@ 30: etapa-8/pass/p71 etapa-8/fail/f140

r[no-traps.template]
In a template the attribute holds each instance that the program uses.
@ 30: etapa-8/pass/p71 etapa-8/fail/f140

r[no-traps.interface]
On a function of an interface the attribute holds every implementation, and a call of it through a `dyn` has no trap.
@ 30: etapa-8/pass/p71 etapa-8/fail/f140

r[no-traps.place]
`@no_traps` takes no argument, and is only for a function with a body or a function of an interface. Anywhere else it is `E0217`.
@ 30: etapa-8/fail/f141
