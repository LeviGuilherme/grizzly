# Errors, traps and contracts

## Errors as values

r[error.type]
`T!E` is a value of `T` or an error of `E`, and `void!E` is nothing or an error. `E` shall be an enum (`E0201`).
@ 12: etapa-3/pass/p07 etapa-3/fail/f17

r[error.use]
A `T!E` shall not be used as a `T` (`E0604`), and its result shall not be left unused (`E0210`).
@ 12: etapa-3/fail/f13 etapa-3/fail/f16 etapa-4/fail/f48

r[error.return]
In a function that returns `T!E`, `return` takes a value of `T` or an error of `E`.
@ 12: etapa-3/pass/p07

r[error.void]
A function that returns `void!E` returns without an error when it reaches its end.
@ 12: etapa-3/pass/p08 etapa-6/pass/p08

r[error.try]
`try x` is the value of `x`, or returns its error from the function at that point. It applies to the whole expression after it, and the first call that fails is the one that returns.
@ 12: etapa-3/pass/p07 etapa-3/pass/p08

r[error.try.function]
The function shall return an error that can carry this one (`E0605`), and there shall be something in the expression that can fail (`E0201`).
@ 12: etapa-3/fail/f14 etapa-3/fail/f19

r[error.try.convert]
When the errors are of different types, `try` puts the one it received in the variant of the other that carries it. There shall be exactly one (`E0605`).
@ 12: etapa-3/pass/p07 etapa-3/fail/f15

r[error.else]
`try x else value` is the value of `x`, or `value` when there was an error. With a block in place of the value, the block shall not reach its end (`E0201`).
@ 12: etapa-3/pass/p07 etapa-4/pass/p06 etapa-6/pass/p08 etapa-4/fail/f14

r[error.else.names]
What the block after `else` uses follows the paths that lead to it: what was moved before the error is moved there.
@ 12: etapa-6/fail/f168

r[error.pattern]
`ok pattern` matches a value and `err pattern` an error. Each takes a pattern (`E0002`), and `ok` alone is the value of a `void!E`.
@ 12: etapa-3/pass/p07 etapa-3/fail/f32 etapa-3/fail/f33 etapa-3/fail/f18

r[error.main]
An error that `main` returns is written with its name, and the program ends with exit code 1.
@ 12: etapa-3/pass/p08 etapa-2/pass/p05 etapa-6/pass/p12

r[error.main.path]
In a development build the lines after it are the calls that the error went through.
@ 12: none, the suite compares what every build writes

## Traps

r[trap.stop]
A trap stops the program where a defect was found: nothing after that point runs. It is not caught.
@ 12: etapa-3/trap/t01 etapa-3/trap/t02 etapa-1/trap/t01

r[trap.message]
Without `on_trap`, a program for an operating system writes `trap: kind at file:line` in its error output and ends with exit code 101.
@ 12: etapa-1/trap/t01 etapa-3/trap/t03 etapa-3/trap/t04 etapa-6/trap/t11

r[trap.panic]
`panic("text")` traps with `panic` and writes the text, which is a format written there (`E0201`). Nothing runs after it.
@ 12: etapa-3/trap/t01 etapa-3/fail/f24 etapa-6/trap/t06

r[trap.assert]
`assert(condition)` and `assert(condition, "text", ...)` trap with `assert` when the condition is `false`. In a test, it ends the test.
@ 12, 20: etapa-3/pass/p17 etapa-3/trap/t07 etapa-3/test/t02

r[trap.io]
A function that writes and has no error to return traps with `io` when the writing fails, and one that reads a number with `input` when the input ends.
@ 3, C: etapa-1/trap/t07 etapa-2/trap/t04

r[trap.input]
An `io.ask_` function writes its question, reads a line and asks again while the line is not a value of its type. An entry that ends before the answer traps with `input`.
@ 3, 5: etapa-1/pass/p13 etapa-1/trap/t07 etapa-2/pass/p04

## `checked`

r[checked.result]
`checked(...)` is an optional: the result of the operators and conversions between the parentheses, or `none` when a step of them does not fit.
@ 12: etapa-3/pass/p07 etapa-3/pass/p10

r[checked.scope]
Only what is written there counts: a function called there traps as it would, and so does a division by zero or a position out of an array.
@ 12: etapa-3/trap/t08 etapa-8/trap/t43 etapa-8/trap/t44

r[checked.constant]
It may be in a constant, and a part of it that always fails is `none`, not an error.
@ 11, 12: etapa-8/fail/f61

## `defer`

{{grammar defer_stmt}}

r[defer.end]
`defer statement` runs the statement when the block ends, by its end, `return`, `try`, `break` or `continue`, if the program passed by it.
@ 12: etapa-3/pass/p09 etapa-3/pass/p11

r[defer.order]
The last one of a block runs first. The variables declared before it are still there.
@ 12: etapa-3/pass/p09

r[defer.late]
All of the statement is computed at the end of the block. What `return` gives is computed before it.
@ 12: etapa-3/pass/p09 etapa-6/fail/f142 etapa-6/fail/f143

r[defer.stays]
The statement shall not leave the block, with `return`, `try` or a `break` of a loop outside it, and shall not be a declaration (`E0201`).
@ 12: etapa-3/fail/f20 etapa-3/fail/f21 etapa-3/fail/f22 etapa-3/fail/f23

r[defer.trap]
A trap runs no `defer`, except in a task of a [supervised group](supervised.md).
@ 12: etapa-3/trap/t02

## Contracts

{{grammar where constraint}}

r[contract.condition]
`where` after the parameters is a condition on them, a `bool` (`E0201`), made of parameters, constants and functions that may run while compiling (`E0901`).
@ 12: etapa-3/pass/p13 etapa-3/fail/f30 etapa-3/fail/f31

r[contract.call]
Who calls shall meet it. A call that the compiler knows not to is `E0214`. Otherwise it is tested, and traps with `contract` at the line of the call.
@ 12: etapa-3/fail/f25 etapa-3/trap/t05 etapa-4/trap/t22 etapa-4/pass/p64

r[contract.inside]
Inside the function the condition holds, and a check that it makes unnecessary is not made.
@ 12: etapa-3/pass/p13

## Ranges of numbers

{{grammar type_decl}}

r[range.type]
`type Percent = u8 in 0..101;` is the integer `u8` with only the values from 0 to before 101. A range without the zero has no zero value (`E0212`).
@ 12: etapa-3/pass/p14 etapa-3/pass/p15 etapa-3/fail/f28 etapa-5/fail/f49

r[range.constant]
A constant outside the range is refused (`E0214`).
@ 12: etapa-3/fail/f26 etapa-3/fail/f29 etapa-4/trap/t19

r[range.convert]
A value becomes one of the range only by a conversion (`E0202`): `Percent(x)` traps with `convert` outside it, and `Percent.sat(x)` gives its limit.
@ 12: etapa-3/pass/p14 etapa-3/pass/p15 etapa-3/fail/f27 etapa-3/trap/t06 etapa-4/fail/f109 etapa-4/pass/p63

r[range.base]
A value of the range is accepted as one of its integer, and an operation is made in the integer, with its type as the result.
@ 12: etapa-3/pass/p14

r[range.position]
A position whose range is inside the array is not checked.
@ 12: etapa-3/pass/p14 etapa-4/pass/p53 etapa-6/pass/p76
