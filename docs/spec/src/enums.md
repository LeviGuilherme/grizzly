# Enums, `switch` and optionals

{{grammar enum_decl variant variant_field enum_member}}

## Enums

r[enum.type]
`enum` declares a type whose value is one of its variants, written `Type.Variant`. A variant that is not declared is `E0101`.
@ 10: etapa-3/pass/p01 etapa-3/fail/f12

r[enum.data]
A variant may have data, `Key(u8 code)`, which exist only in a value of that variant and are given in parentheses. They are read only by a pattern (`E0207`).
@ 10: etapa-3/pass/p02 etapa-3/fail/f41

r[enum.not-number]
An enum is not a number: it has no arithmetic, and no number is accepted in its place (`E0201`).
@ 10: etapa-3/fail/f05 etapa-3/fail/f41

r[enum.number]
`enum Baud : u32` gives a number of that type to each variant, the one written after `=`, or one more than that of the variant before. `T(value)` is the number, and is written. Without the type there is no number (`E0201`).
@ 10: etapa-3/pass/p03 etapa-3/fail/f41

r[enum.from]
`Type.from(number)` is a `Type?`, the variant with that number or `none`.
@ 10: etapa-3/pass/p03

r[enum.zero]
`{}` is the first variant, with its data zero. When the data have no zero value the enum has none (`E0212`).
@ 10, 12: etapa-3/pass/p01 etapa-5/pass/p27 etapa-5/fail/f49 etapa-5/fail/f50 etapa-5/fail/f51

r[enum.equal]
Two values of an enum are equal when they are the same variant with equal data.
@ 10: etapa-3/pass/p01 etapa-2/pass/p06

r[enum.copy]
An enum is copied when the data of every variant are plain, and is moved otherwise.
@ 10: etapa-3/pass/p06 etapa-3/fail/f09

r[enum.functions]
An enum has functions as a struct does, after its variants.
@ 10: etapa-3/pass/p01

## `switch`

{{grammar switch_stmt switch_case pattern}}

r[switch.one]
`switch` runs one case, the first whose pattern matches the value, and never goes on to the next. After `:` comes one statement, and a block takes more.
@ 10: etapa-3/pass/p01 etapa-3/pass/p04

r[switch.values]
It takes an enum, an integer, a `rune`, a `bool`, a `str`, an optional or a value that may be an error.
@ 10, 12, 22: etapa-3/pass/p01 etapa-3/pass/p04 etapa-3/pass/p05 etapa-3/pass/p07 etapa-6/pass/p22

r[switch.complete]
Every value shall have a case (`E0601`). `default` takes the values of no other case, and is needed for numbers, letters and texts.
@ 10: etapa-3/fail/f01 etapa-3/fail/f02 etapa-3/fail/f18 etapa-6/fail/f10 etapa-6/fail/f98

r[switch.reached]
A case that no value reaches, because the ones before it take them all, is refused (`E0603`), and so is a case after `default`.
@ 10: etapa-3/fail/f03 etapa-3/fail/f42

r[switch.several]
Patterns separated by commas share a case. They shall have no names (`E0201`).
@ 10: etapa-3/pass/p01 etapa-3/pass/p04 etapa-3/fail/f42

r[switch.return]
A `switch` in which every case leaves the function is a path that ends there.
@ 10: etapa-3/pass/p01

## Patterns

r[pattern.parts]
A pattern is a variant with a pattern for each of its data, a literal, a name, which takes any value and is a variable of the case, or `_`, which takes any value and gives it no name.
@ 10: etapa-3/pass/p02 etapa-3/pass/p04 etapa-7/pass/p11 etapa-7/fail/f09

r[pattern.literal]
A literal in a pattern shall be of the type of what it is compared with (`E0201`).
@ 10: etapa-3/pass/p04 etapa-6/fail/f97

r[pattern.is]
`value is pattern` is a `bool`, whether the value matches.
@ 10: etapa-3/pass/p02 etapa-3/pass/p17

r[pattern.is.names]
The names of a pattern after `is` are variables of the block of the `if` or of the `while`, and of what follows a `&&` in the condition. A pattern with names shall be in such a condition, joined only with `&&` (`E0201`).
@ 10: etapa-3/pass/p05 etapa-3/pass/p17 etapa-3/fail/f06 etapa-3/fail/f10

r[pattern.place]
A name of a pattern over a resource moves the data out of the value, unless the value is only lent.
@ 10: etapa-3/pass/p06

## Optionals

r[optional.type]
`T?` is a value of `T` or `none`. A type without `?` is never `none`, and is not compared with it (`E0201`). There is no `T??` (`E0201`).
@ 10: etapa-3/pass/p05 etapa-3/fail/f11 etapa-3/fail/f08

r[optional.from-value]
A value of `T` is accepted where a `T?` is expected.
@ 10: etapa-3/pass/p05 etapa-3/pass/p15

r[optional.use]
A `T?` shall not be used as a `T` (`E0602`).
@ 10: etapa-3/fail/f04 etapa-3/fail/f34 etapa-6/fail/f99 etapa-6/fail/f107

r[optional.some]
`some name` matches an optional that has a value and names it, and `none` one that has not.
@ 10: etapa-3/pass/p05 etapa-3/pass/p16 etapa-5/pass/p17

r[optional.none]
`x == none` and `x != none` tell whether the value is missing.
@ 10: etapa-3/pass/p05

{{grammar or_else}}

r[optional.else]
`x else value` is the value of the optional, or `value` when there is none, which is then computed.
@ 10: etapa-3/pass/p05 etapa-3/pass/p10 etapa-3/pass/p12

r[optional.else.block]
`x else { ... }` runs the block when there is no value. The block shall not reach its end (`E0201`): it leaves with `return`, `break`, `continue`, `panic` or a loop without end.
@ 10: etapa-3/pass/p07 etapa-3/fail/f07 etapa-4/fail/f14

r[optional.reference]
`ref? T` and `const ref? T` are examined in the same ways. `ref T?` is a reference to an optional, which always exists.
@ 10: etapa-5/pass/p17 etapa-5/fail/f41
