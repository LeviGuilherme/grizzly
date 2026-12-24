# Appendix B: operators and symbols

## Operators

| Operator | Meaning | Chapter |
| --- | --- | --- |
| `+` `-` `*` | Addition, subtraction, multiplication | 4 |
| `/` `%` | Division and remainder | 4 |
| `==` `!=` | Equal, different; between texts, they compare the letters | 4, 16 |
| `<` `<=` `>` `>=` | Order comparisons, also between texts | 4, 16 |
| `&&` `\|\|` `!` | And, or, not, between values `bool` | 4 |
| `&` `\|` `^` `~` | And, or, or exclusive and inversion, bitwise | 4 |
| `<<` `>>` | Bitshift | 4 |
| `=` | Attribution | 4 |
| `+=` and the rest | Account and assignment together | 4 |

There are no `++` nor `--`. An assignment is not an expression, and cannot appear within a condition.

## Application order

The ones above are applied first. Operators on the same line are applied from left to right.

| Order | Operators |
| --- | --- |
| 1 | `-x` `!x` `~x` |
| 2 | `*` `/` `%` |
| 3 | `+` `-` |
| 4 | `<<` `>>` `&` `^` `\|` |
| 5 | `==` `!=` `<` `<=` `>` `>=` |
| 6 | `&&` |
| 7 | `\|\|` |

They require parentheses: different bit operators, a bit operator with an arithmetic, `&&` with `\|\|`, and two comparisons in a row.

## Symbols

| Symbol | Where does it appear | Meaning | Chapter |
| --- | --- | --- | --- |
| `&x` | On a call | Delivery `x` to be changed | 5 |
| `a..b` | In a `for` or in a position | The range from `a` to before `b` | 4 |
| `x[i]` | After an array, slice or pool | The value of that position or that handle | 4 and 24 |
| `x[a..b]` | After an array, slice or text | A piece, from `a` up to before `b`. In a `str`, it cannot split a letter | 6 |
| `x.campo` | After a value | A field or a method | 8 |
| `T(x)` | With the name of a type | Conversion checked | 4 |
| `{}` | In a statement | The zero value of type | 8 |
| `{ .campo = valor }` | In a statement | A struct value, field by field | 8 |
| `.nome = valor` | On a call | A named argument | 8 |
| `x => expressão` | Where a function is expected | A closure | 22 |
| `[a, b] x => expressão` | Where is a function stored? | A closure that copies `a` and `b` | 22 |
| `T?` | In a type | Optional | 10 |
| `T!E` | In a type | Value or error | 12 |
| `<T>` | After a name | Parameters of a mold | 17 |
| `T: Interface` | In a mold or in a struct | The type declares the interface | 18 |
| `@nome` | Before a declaration | An attribute, from Appendix D | 30 |
| `//` | Anywhere | Comment to the end of the line | 4 |
| `///` | Before an item | Documentation | 33 |
| `_` | In place of a name | A value that will not be used | 7 |
