# Appendix D: attributes

An attribute is written before a declaration, with `@`, and changes how the compiler treats it. The list is closed: a program does not create attributes. The attribute of a function, a struct or an enum occupies its own line, before the declaration. The one in a field is on the same line as it. `grizzly fmt` fixes both cases.

| Attribute | Where | What it does | Chapter |
| --- | --- | --- | --- |
| `@at(offset)` | In a field | Fix the field position within the struct | 29 |
| `@packed` | In a struct | Remove spaces between fields | 30 |
| `@align(n)` | In a struct or field | Requires greater alignment | 30 |
| `@as(T)` | In a struct | Store the entire struct in an integer `T` | 30 |
| `@bits(start, width)` | In a field of a struct `@as` | Put the field in a bitband | 30 |
| `@named("texto")` | In a field | The name that `field.label` gives to whoever goes through the struct | 32 |
| `@skip` | In a field | Tells whoever goes through the struct, with `field.skip`, that the field is left out | 32 |
| `@no_traps` | On a function, or on a function of an interface | Compiles only if no trap is possible in it or in what it calls | 30 |
| `@export("nome")` | In a function | Offers the function to C, with that name, and lets it be used where C asks for a pointer to a function | 30 |
| `@pure` | On a field that stores an `fn` or on a function of an interface | Promises that the function does not change pools, does not take locks and does not wait | 24 and 26 |
| `@changes(A, B)` | On a field that stores an `fn` or on a function of an interface | Promises that the function only changes the pools in the list | 24 |
| `@deprecated("texto")` | In a public item | Notify the user that the item will be shipped | 33 |
| `@test` | In a function without parameters, or with only `const u8[]` | The function is a test, and does not go into the program; with the bytes, it receives the saved inputs and those of `--fuzz` | 19 and 20 |
| `@bench` | In a function | The function is a time measurement | 20 |
| `@trap(tipo)` | In a test that does not receive bytes | The test passes if it stops with that trap | 20 |
