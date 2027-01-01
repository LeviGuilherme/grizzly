# Functions as values, and closures

r[fn.type]
`u32 fn(u8, ref T)` is the type of a function, with its result and its parameters, and the name of a function without parentheses is a value of it. The two shall be equal (`E0205`, `E0201`).
@ 22: etapa-6/pass/p13 etapa-6/fail/f33 etapa-6/fail/f61

r[fn.call]
A value of this type is called as the function is, with the same `&`.
@ 22: etapa-6/pass/p13

r[fn.value]
It is never empty and has no zero value (`E0212`). Two are not compared, and one is not written as text (`E0201`).
@ 22: etapa-6/fail/f35 etapa-6/fail/f36 etapa-6/fail/f37 etapa-6/fail/f46 etapa-6/fail/f47

r[fn.refused]
A function with a `where`, or that keeps a parameter by `from(a: b)`, is not a value (`E0205`).
@ 22: etapa-6/fail/f38

r[fn.result]
What a call by such a value returns may refer to every reference that it received and to what the closure refers to.
@ 22: etapa-6/pass/p14 etapa-6/fail/f79

## Closures

{{grammar closure}}

r[closure.form]
`x => value` is a function with the parameter `x`, and `(a, b) => { ... }` one with a block, which gives its result with `return`. It is written only where a function is expected, from which come the types of its parameters and of its result (`E0201`), and it shall have as many parameters (`E0205`).
@ 22: etapa-6/pass/p14 etapa-6/pass/p15 etapa-6/fail/f30 etapa-6/fail/f31 etapa-6/fail/f32 etapa-6/fail/f49

r[closure.leave]
`return` and `try` in a closure leave the closure, and `break` and `continue` do not reach a loop outside it (`E0201`).
@ 22: etapa-6/pass/p14 etapa-6/fail/f34

r[closure.capture]
A closure uses the variables of the function in which it is written, and refers to them: to read one that it only reads, and to change one that it changes. The rules of [references](ownership.md) hold for each (`E0501`).
@ 22: etapa-6/pass/p14 etapa-6/fail/f24 etapa-6/fail/f25 etapa-6/fail/f39 etapa-6/fail/f88 etapa-6/fail/f116

r[closure.capture.constant]
It does not change a constant (`E0208`) nor what is only read (`E0505`).
@ 22: etapa-6/fail/f44 etapa-6/fail/f45

r[closure.capture.move]
It does not move a variable that it refers to (`E0503`).
@ 22: etapa-6/fail/f29

r[closure.once]
A closure that changes a variable is moved, and not copied (`E0503`). Passing it to a function lends it for the call.
@ 22: etapa-6/pass/p14 etapa-6/fail/f28

r[closure.outlive]
A closure that refers to a variable does not outlive it (`E0504`). One that refers to none may be kept anywhere, also in a constant.
@ 22: etapa-6/pass/p13 etapa-6/pass/p14 etapa-6/fail/f26 etapa-6/fail/f27

r[closure.keep]
A closure does not keep a reference that it received in a variable (`E0508`), nor return one to a variable that it changes (`E0501`).
@ 22: etapa-6/fail/f40 etapa-6/fail/f41

r[closure.order]
What a closure does when it runs, traps included, is as in a function.
@ 22: etapa-6/trap/t07 etapa-6/trap/t08 etapa-6/trap/t10

## Closures that are kept

{{grammar capture}}

r[closure.kept]
`[a, b] x => ...` copies `a` and `b` into the closure, or moves them when they are resources (`E0503`). It is a value of `Closure<F, N>`, of the library, whose `F` is the type of the function (`E0702`) and `N` how many bytes it may carry. It is accepted where an `F` is expected.
@ 22: etapa-6/pass/p16 etapa-6/fail/f59 etapa-6/fail/f60 etapa-6/fail/f61 etapa-6/fail/f62 etapa-6/fail/f63 etapa-6/trap/t09

r[closure.kept.only]
Its body uses no variable of the function that is not between the brackets (`E0504`), and a closure without them that refers to a variable is not kept.
@ 22: etapa-6/fail/f43 etapa-6/fail/f56

r[closure.kept.reference]
A reference between the brackets shall last the whole program (`E0504`).
@ 22: etapa-6/fail/f55 etapa-8/fail/f66

r[closure.kept.read]
What it carries does not change (`E0208`).
@ 22: etapa-6/fail/f42 etapa-6/fail/f54

r[closure.kept.move]
It is a resource: it is moved (`E0503`), has no zero value (`E0212`), and ends what it carries.
@ 22: etapa-6/pass/p16 etapa-6/fail/f57 etapa-6/fail/f58

r[closure.kept.size]
What a closure carries shall fit in `N` bytes (`E0215`).
@ 22: etapa-6/fail/f51

r[closure.kept.auto]
`auto` in place of `N` is the size of what it carries, in a variable that has its value and in the result of a function. In a field, a parameter and a `pub` item the number shall be written (`E0216`).
@ 22: etapa-6/pass/p16 etapa-6/fail/f52 etapa-6/fail/f53

r[closure.bound]
`F: bool fn(u8)` in a template takes a function or a closure of that form (`E0205`), and makes a version for each.
@ 22: etapa-6/pass/p15 etapa-6/fail/f49 etapa-6/fail/f50
