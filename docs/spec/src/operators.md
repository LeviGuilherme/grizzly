# Operators of a type, and arguments

r[operator.assign]
`a += b`, `a -= b` and `a *= b` are valid for a type that is `Add`, `Sub` or `Mul`, and are `a = a + b` with `a` computed once. Both sides shall be of the type (`E0201`).
@ 18: etapa-8/pass/p70 etapa-8/fail/f139

r[template.function]
`Type<arguments>.function(...)` calls a function of an instance of a template that does not receive the value.
@ 18: etapa-8/pass/p70 etapa-8/fail/f139

r[argument.optional]
The argument of a parameter `T?` may be a value of `T`, as in an assignment. A value of another type is `E0205`.
@ 10: etapa-8/pass/p70 etapa-8/fail/f139
