# Functions

{{grammar func_decl signature params param argument return_stmt}}

r[function.signature]
A function says the type of its result, its name and the type and name of each parameter. `void` is the result of one that returns nothing.
@ 4: etapa-1/pass/p04 etapa-1/pass/p01

r[function.return]
A function with a result shall return a value of that type on every path (`E0206`). A `void` function shall return none (`E0201`).
@ 4: etapa-1/pass/p04 etapa-1/fail/f07

r[function.never]
`while (true)` without `break` has no end, and no path leaves it.
@ 4: etapa-1/pass/p20

r[function.parameter]
A parameter is a variable of the function, with a copy of the argument or with the argument itself when it is moved. To change it changes nothing for the caller.
@ 4, 6: etapa-1/pass/p04 etapa-2/pass/p02

r[function.call]
A call gives one argument to each parameter, of its type (`E0205`).
@ 4: etapa-1/pass/p04 etapa-1/fail/f08

r[function.named]
An argument may be given by the name of its parameter, as in `.hour = 7`. The ones with a name come after the others, in any order. A name that is not of a parameter is `E0205`.
@ 8: etapa-2/pass/p02 etapa-2/fail/f04

r[function.recursion]
A function may call itself.
@ 4: etapa-1/pass/p04

r[function.scope]
What a block declares is not known outside it. A function sees its parameters, its variables and the items of the module, and no variable of who called it.
@ 4: etapa-1/fail/f01 etapa-2/pass/p02

r[function.constant]
A constant declared outside the functions is known in the whole module, and its value may use other constants in any order.
@ 4: etapa-1/pass/p20 etapa-5/pass/p04
