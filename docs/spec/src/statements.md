# Statements

{{grammar block stmt simple_stmt}}

## Variables

{{grammar var_decl value braces assign target expr_stmt}}

r[statement.variable]
`u32 n = 0;` declares a variable of the block, known from the next statement to the end of the block. A variable shall have a value when it is declared (`E0209`).
@ 4: etapa-1/pass/p02 etapa-1/fail/f11

r[statement.auto]
With `auto` the variable has the type of its value, which shall be known without it (`E0201`).
@ 4: etapa-1/pass/p02 etapa-6/fail/f30

r[statement.shadow]
A block inside another may declare a name of the one outside, which is hidden until the block ends.
@ 4: etapa-1/pass/p20

r[statement.const]
A variable declared with `const` shall not change (`E0208`). In a function its value may be computed when the program runs; outside one it is known at compile time.
@ 4: etapa-1/pass/p02 etapa-1/fail/f10

r[statement.assign]
`x = value;` replaces what is in `x`, a variable, a field or an element, by a value of its type (`E0201`). An assignment is a statement and has no value.
@ 4: etapa-1/pass/p02 etapa-1/fail/f02 etapa-1/fail/f14

r[statement.assign.operation]
`x += y;`, and the same with the other operators of numbers, is `x = x + y;` with the place `x` computed once.
@ 4: etapa-1/pass/p02 etapa-1/pass/p09

r[statement.unused]
The result of an expression shall be used (`E0210`). `_ = value;` discards it.
@ 7, 8: etapa-2/fail/f03 etapa-4/fail/f37 etapa-3/fail/f16 etapa-6/fail/f110

## `if` and `while`

{{grammar if_stmt while_stmt break_stmt continue_stmt}}

r[statement.condition]
The condition of `if` and of `while` shall be a `bool` (`E0204`). A number is not one.
@ 4: etapa-1/pass/p03 etapa-1/fail/f05

r[statement.braces]
The body of `if`, `else`, `while` and `for` shall be a block in braces (`E0003`). Only `if` may follow `else` without them.
@ 4: etapa-1/pass/p03 etapa-1/fail/f06

r[statement.while]
`while` tests the condition before each turn, and ends when it is `false`.
@ 4: etapa-1/pass/p03 etapa-1/pass/p16

r[statement.break]
`break` ends the innermost loop and `continue` goes to its next turn. They shall be inside a loop (`E0002`), and inside a `switch` they are still of the loop.
@ 4: etapa-1/pass/p20 etapa-3/pass/p01 etapa-1/fail/f36

## `for`

{{grammar for_stmt range}}

r[statement.for.range]
`for (i in a..b)` runs its body once for each integer from `a` up to, and without, `b`. The limits are computed once, before the first turn. When `a` is not less than `b` the body does not run.
@ 4: etapa-1/pass/p03 etapa-1/pass/p20 etapa-6/pass/p69

r[statement.for.type]
The variable of a range has the type of its limits, which is that of the wider one.
@ 4: etapa-1/pass/p03 etapa-6/pass/p23

r[statement.for.by]
`by n` advances `n` at a time, a constant greater than zero (`E0201`). `rev` walks the same numbers from the last one to the first.
@ 4: etapa-1/pass/p20 etapa-1/fail/f37

r[statement.for.end]
A range that goes to the limit of its type ends there, without an overflow.
@ 4: etapa-1/pass/p20 etapa-6/pass/p69

r[statement.for.elements]
`for (x in values)` runs its body once for each element of an array, a slice or a collection, in order, and for each item of an [iterator](iteration.md).
@ 4, 6, 22: etapa-1/pass/p06 etapa-2/pass/p02 etapa-6/pass/p20 etapa-6/fail/f85 etapa-4/pass/p30

r[statement.for.constant]
The variable of a `for` does not change in the body (`E0208`). `_` in place of it gives it no name.
@ 4: etapa-1/fail/f37

## Writing text

r[statement.format]
The first argument of `io.print` and of the other functions that take a format shall be a text written there (`E0205`).
@ 2, 3: etapa-1/pass/p01 etapa-1/pass/p14

r[statement.format.place]
`{name}` in a format is the value of a variable or of a field, and only that goes between the braces (`E0205`). `{}` takes the next value after the text, and there shall be as many values as `{}` (`E0205`).
@ 3, 4: etapa-1/pass/p14 etapa-1/fail/f22 etapa-1/fail/f28 etapa-1/fail/f38 etapa-6/fail/f114

r[statement.format.brace]
`{{` and `}}` in a format write one brace.
@ 4: etapa-1/pass/p14

r[statement.format.field]
A field named in a format shall exist (`E0207`).
@ 3, 8: etapa-1/fail/f22 etapa-2/fail/f13

r[statement.format.form]
`{x:form}` writes `x` in another form, of the list of Chapter 22. A form that does not exist, or that the type of `x` does not have, is `E0205`.
@ 22: etapa-6/pass/p24 etapa-6/fail/f103 etapa-6/fail/f104 etapa-6/fail/f105 etapa-6/fail/f106 etapa-6/pass/p74

r[statement.format.once]
The values of a format are computed once, from left to right, before the first byte is written.
@ 4, 6: etapa-4/pass/p31 etapa-6/pass/p27
