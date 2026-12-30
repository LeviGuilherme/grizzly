# Functions that run while compiling

r[eval.where]
The value of a constant, the length of an array, an argument of a template and a condition may call functions. The compiler runs the call, with the types, the checks and the widths of the target.
@ 32: etapa-8/pass/p19 etapa-8/pass/p23 etapa-8/fail/f55 etapa-8/fail/f60

r[eval.same]
The value is the one that the same call gives while the program runs. A call that ends in a trap in one ends in the same trap in the other.
@ 32: etapa-8/pass/p19 etapa-8/pass/p20

r[eval.allowed]
A function runs while compiling when everything it executes depends only on its arguments. One that reaches a file, the screen, the memory of an allocator, a task, a channel, time, a variable of a module, a pool or an `unsafe` function is refused at the call (`E0901`). What the execution does not reach does not count.
@ 32: etapa-8/fail/f50

r[eval.trap]
A trap while compiling is an error at the expression that was to be computed (`E0902`).
@ 32: etapa-8/fail/f51

r[eval.limit]
A constant takes at most 10 million steps, or the number in `const_steps` of `[build]` (`E0902`). A step is a statement or an expression that is computed, or an element that is made or copied. At most 1000 calls are inside one another (`E0902`).
@ 32: etapa-8/pass/p24 etapa-8/fail/f52 etapa-8/fail/f58 etapa-8/fail/f59

r[eval.holds]
A constant holds numbers, texts, structs, arrays, enums, optionals and error unions, and the collections with their capacity in the type. A value that has to be released, that refers to a variable or that captures one is not a constant (`E0901`).
@ 32: etapa-8/pass/p20 etapa-8/fail/f54

r[eval.cycle]
A constant shall not depend on its own value, through functions either (`E0201`).
@ 32: etapa-8/fail/f53

r[eval.unused]
A constant that only a side left out uses (`known.if`) is not computed. Its names are looked up as the ones of the side.
@ 32: etapa-8/pass/p22

r[eval.condition]
A condition that calls functions is known when the call can run while compiling, ends in a value and takes at most 100 000 steps. One that is not known stays in the program, and is no error.
@ 32: etapa-8/pass/p25 etapa-8/trap/t04

r[eval.contract]
A contract may call a function that nothing keeps from running while compiling, whatever its arguments are (`E0901`): here every path of the function counts. The call shall not change a value (`E0201`). A call of the function with known arguments that break the contract is an error (`E0214`), and with others a trap `contract`.
@ 12, 32: etapa-8/pass/p21 etapa-8/trap/t03 etapa-8/fail/f56 etapa-8/fail/f57 etapa-3/fail/f31
