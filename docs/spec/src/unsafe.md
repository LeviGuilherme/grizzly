# `unsafe`

r[unsafe.sign]
A call of an `unsafe` function shall be inside an expression after the word `unsafe` (`E0801`). The word signs each such call in the expression, and does not reach into the body of a closure.
@ 29, 30: etapa-8/fail/f10 etapa-8/fail/f11 etapa-8/pass/p03

r[unsafe.nothing]
An `unsafe` shall have something to sign (`E0801`).
@ 30: etapa-8/fail/f12

r[unsafe.checks]
The word turns no check off: types, positions, overflow and references are checked inside it as outside.
@ 30: etapa-8/fail/f13 etapa-8/trap/t02

r[unsafe.function]
A function declared `unsafe` is checked as any other, and signs the calls of `unsafe` functions in its own body (`E0801`).
@ 30: etapa-8/fail/f14

r[unsafe.function.where]
`main`, the function of an interface and a test shall not be `unsafe`, and neither shall an item that is not a function (`E0801`). An `unsafe` function shall not be used as a value (`E0205`).
@ 30: etapa-8/fail/f15 etapa-8/fail/f16 etapa-8/fail/f17 etapa-8/fail/f18

r[unsafe.package]
A package with an `unsafe` shall say `unsafe = true` in its project file (`E0801`). A program of one file needs no declaration.
@ 30: etapa-8/fail/f19 etapa-8/pass/p04 etapa-8/pass/p05
