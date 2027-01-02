# Values and types

{{grammar type plain_type type_name path primary}}

## Numbers

r[value.integers]
The integers are `u8`, `u16`, `u32` and `u64`, without a sign, `i8`, `i16`, `i32` and `i64`, in two's complement, and `usize`. The number in the name is the width in bits.
@ 4: etapa-1/pass/p02 etapa-4/pass/p34

r[value.usize]
`usize` has no sign and is as wide as an address of the target: 64, 32 or 16 bits. It is a type of its own, equal to no other.
@ 4: etapa-1/pass/p06 etapa-2/pass/p02 etapa-8/pass/p68

r[value.limits]
`T.min` and `T.max` are the least and the greatest value of a number type `T`.
@ 4: etapa-4/pass/p34 etapa-6/pass/p30

r[value.floats]
`f32` and `f64` are the numbers of IEEE 754 with 32 and 64 bits. Their operations follow it: none of them traps, a division by zero gives an infinity or a value that is not a number, and a value that is not a number is different from every value.
@ 4: etapa-1/pass/p19 etapa-4/pass/p34 etapa-4/pass/p35

r[value.literal]
An integer written in the program takes the type expected where it is, also a type with a fraction. Where none is expected it is an `i32`, and a number with a fraction is an `f64`.
@ 4: etapa-1/pass/p02 etapa-8/pass/p69 etapa-8/fail/f138

r[value.literal.fit]
An integer written in the program shall fit its type (`E0214`).
@ 4: etapa-1/fail/f21

## Arithmetic

{{grammar expr or_expr and_expr compare bits sum product unary postfix}}

r[value.same-type]
The two sides of an operator have the same type after the widening of [`value.widen`](#value.widen), and the result has it too. There is no promotion to a wider type: the product of two `u8` is a `u8`.
@ 4: etapa-1/pass/p02 etapa-1/fail/f02 etapa-8/pass/p78

r[value.overflow]
An operation on integers whose result does not fit its type traps with `overflow`. This holds for `+`, `-`, `*` and unary `-`.
@ 4: etapa-1/trap/t04 etapa-1/trap/t05 etapa-6/trap/t13 etapa-6/trap/t22 etapa-6/pass/p34 etapa-6/pass/p71 etapa-4/trap/t21

r[value.overflow.constant]
An operation on constants whose result does not fit is refused (`E0214`).
@ 4: etapa-1/fail/f21

r[value.wrap]
In `wrap(...)` the operators written between the parentheses give the low bits of the result, and do not trap. In `sat(...)` they give the limit of the type that was passed. A function called there keeps its own rules.
@ 4: etapa-1/pass/p11 etapa-1/trap/t06

r[value.wrap.type]
A number inside `wrap(...)` or `sat(...)` takes its type from where the result goes, as it does without them.
@ 4: etapa-1/pass/p11

r[value.division]
The division of integers drops the fraction, towards zero, and the remainder has the sign of the left side. A division or a remainder by zero traps with `div`, and so does the least value of a signed type divided by -1, also inside `wrap` and `sat`.
@ 4: etapa-1/pass/p19 etapa-1/trap/t03 etapa-1/trap/t14

r[value.remainder]
`%` is only of integers (`E0201`).
@ 4: etapa-1/pass/p02 etapa-1/fail/f32

r[value.precedence]
The operators apply in the order of [Appendix B](../en/appendix-b-operators.html), and from left to right in one line of it.
@ 4, B: etapa-1/pass/p02 etapa-1/pass/p12

r[value.parentheses]
Two different bit operators, a bit operator with an arithmetic one, `&&` with `||`, and two comparisons in a row shall be separated by parentheses (`E0004`).
@ 4, B: etapa-1/pass/p12 etapa-1/fail/f18 etapa-1/fail/f20

r[value.depth]
At most 256 pieces of code shall be inside one another, where each statement, expression, type and pattern, each operator before a value and each `else if` counts as one. At most 10,000 operations shall follow one another, counted with what is around them (`E0005`).
@ 4, C: etapa-8/pass/p85 etapa-8/fail/f154

r[value.order]
The parts of an expression are computed from left to right, and the arguments of a call before the call.
@ 4, 6: etapa-1/pass/p09 etapa-6/pass/p27 etapa-4/pass/p59 etapa-4/pass/p20

r[value.logic]
`&&`, `||` and `!` apply to `bool` (`E0201`). The right side of `&&` is computed only when the left one is `true`, and that of `||` only when it is `false`.
@ 4: etapa-1/pass/p09 etapa-1/pass/p12 etapa-1/fail/f40

r[value.compare]
`==` and `!=` compare two numbers, two `bool`, two `str`, two values of a struct or of an enum. `<`, `<=`, `>` and `>=` compare two numbers, two `rune` or two `str`. Another type is `E0201`: an array and a slice that is not `str` have no comparison.
@ 4, 8, 16: etapa-1/pass/p12 etapa-2/pass/p02 etapa-6/pass/p39 etapa-1/fail/f40 etapa-6/fail/f125 etapa-6/fail/f95

## Bits

r[value.bits]
`&`, `|`, `^` and `~` work on the bits of an integer, and `<<` and `>>` move them. The bits that leave are lost, without a trap. `>>` of a signed integer keeps the sign.
@ 4: etapa-1/pass/p17 etapa-1/pass/p19

r[value.shift]
Moving an integer by as many bits as it has, by more, or by a negative number, traps with `shift`. In `wrap(...)` the result is then zero.
@ 4: etapa-1/pass/p19 etapa-1/trap/t12 etapa-1/trap/t13

r[value.rotate]
`x.rotl(n)` and `x.rotr(n)` turn the bits of an integer to the left and to the right, by `n` modulo its width.
@ 4: etapa-2/pass/p04

r[value.bit]
`x.bit(n)` is a `bool`, whether bit `n` is set, and `x.with_bit(n, on)` is `x` with that bit changed. `x.field(start, width)` is the number in `width` bits from `start`, and `x.with_field(start, width, value)` is `x` with `value` there. Bit 0 is the least one.
@ 4: etapa-1/pass/p17

r[value.bit.position]
A bit or a field that the type does not have is `E0401` when the compiler knows the numbers, and traps with `bounds` otherwise. A width of zero is such a field.
@ 4: etapa-1/fail/f23 etapa-1/fail/f24 etapa-1/trap/t08

r[value.bit.value]
A value that does not fit its field is `E0214` when the compiler knows it, and traps with `convert` otherwise.
@ 4: etapa-1/fail/f25 etapa-1/trap/t09

r[value.bit.count]
`x.count_ones()`, `x.leading_zeros()` and `x.trailing_zeros()` take no argument (`E0205`), apply to an integer (`E0201`) and give a `u32`. For zero, the last two give the width of the type.
@ 4: etapa-1/pass/p18 etapa-1/fail/f29 etapa-1/fail/f30 etapa-1/fail/f31

r[value.method]
A function called after a dot shall be one that the type has (`E0207`).
@ 4, 8: etapa-1/fail/f26 etapa-6/fail/f129

## Conversions

r[value.widen]
An integer becomes an integer of another type without being asked only when that type holds every value of its own. `u8` and `u16` become `usize`, and so does `u32` where `usize` has 32 bits or more.
@ 4: etapa-1/pass/p07 etapa-1/pass/p02

r[value.narrow]
Another conversion between integers shall be written (`E0202`). `usize` becomes no other type without it.
@ 4: etapa-1/fail/f03 etapa-1/fail/f31

r[value.sign]
An operator shall not have an integer with a sign on one side and one without on the other, when neither type holds every value of the other (`E0203`).
@ 4: etapa-1/fail/f04

r[value.convert]
`T(x)` converts an integer to the integer `T`, and traps with `convert` when the value does not fit. `T.wrap(x)` keeps the low bits of it, and `T.sat(x)` gives the limit of `T` that was passed.
@ 4: etapa-1/pass/p07 etapa-1/trap/t02

r[value.convert.float]
`T(x)` from a number with a fraction to an integer drops the fraction, and traps with `convert` when the rest does not fit or when `x` is not a number. `T.sat(x)` gives the limit, and zero for what is not a number.
@ 4: etapa-1/pass/p19 etapa-1/trap/t10 etapa-1/trap/t11 etapa-8/trap/t05

r[value.float.written]
An integer that is not a literal, an `f32` and an `f64` become one another only by a conversion that is written (`E0201`). It gives the nearest value of the new type.
@ 4: etapa-1/pass/p19 etapa-1/fail/f32 etapa-8/fail/f138

## Arrays

r[value.array]
`T[N]` is `N` values of `T`, one after the other. `N` is part of the type and is a constant integer greater than zero (`E0201`).
@ 4: etapa-1/pass/p06 etapa-5/pass/p01 etapa-5/pass/p02 etapa-5/pass/p06 etapa-5/fail/f03 etapa-5/fail/f04

r[value.array.length]
The length may be the name of a constant, also of another module. A constant that is not an integer is `E0205`, and a negative one is `E0703`.
@ 4, 13: etapa-5/pass/p01 etapa-5/pass/p02 etapa-5/pass/p03 etapa-5/fail/f01 etapa-5/fail/f02 etapa-5/fail/f05 etapa-5/fail/f12

r[value.array.literal]
`{ 1, 2, 3 }` gives each element its value, and shall have as many as the array (`E0201`). `{}` puts the zero value in all of them.
@ 4: etapa-1/pass/p06

r[value.array.index]
`a[i]` is the element at `i`, counted from zero. `i` may be of any integer type. A position that the array does not have is `E0401` when the compiler knows it, and traps with `bounds` otherwise.
@ 4: etapa-1/pass/p06 etapa-1/fail/f12 etapa-1/trap/t01 etapa-5/pass/p04 etapa-4/trap/t01

r[value.array.index.proof]
The compiler leaves the test of a position out only where it proves that no run fails it. What may change the position or the array between the proof and the use, by whatever way, brings the test back.
@ 4: etapa-4/pass/p51 etapa-4/pass/p52 etapa-4/pass/p54 etapa-6/pass/p80 etapa-4/trap/t12 etapa-4/trap/t13 etapa-4/trap/t14 etapa-4/trap/t15 etapa-4/trap/t16 etapa-4/trap/t17 etapa-4/trap/t18 etapa-4/trap/t20 etapa-6/trap/t23 etapa-6/trap/t24 etapa-6/trap/t25 etapa-6/trap/t26 etapa-8/trap/t07

r[value.array.copy]
An array of plain data is copied when it is assigned, passed or returned.
@ 4, 6: etapa-1/pass/p06 etapa-2/pass/p02

r[value.array.nested]
`T[N][M]` is an array of `M` arrays of `N` elements, and `a[i][j]` is the element `j` of the array `i`.
@ 4: etapa-1/pass/p20

r[value.array.constant]
A constant array is made by the compiler and is read at any position.
@ 4, 8: etapa-5/pass/p04 etapa-2/pass/p02

## Zero

r[value.zero]
`{}` is the zero value of a type: `0`, `false`, an empty `str` or slice, `none`, and for an array or a struct the zero of each part. [`struct.zero`](structs.md#struct.zero) says which types have none.
@ 4, 8: etapa-1/pass/p05 etapa-1/pass/p06 etapa-4/pass/p65 etapa-5/pass/p27
