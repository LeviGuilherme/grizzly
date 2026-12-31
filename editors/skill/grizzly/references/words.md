# Appendix A: words and types

## Language words

These words have their own meaning, and cannot be used as the name of a variable, function or type.

### Declarations

| Word | What is it for | Chapter |
| --- | --- | --- |
| `import`, `as` | Bring a module, with another name if necessary | 14 |
| `pub` | Make an item visible outside the module | 14 |
| `const` | Declare a constant, or a read-only reference | 4 and 6 |
| `struct` | Declare a type with fields | 8 |
| `enum` | Declare a type with variants | 10 |
| `type` | Declare a type with range | 12 |
| `interface` | Declare what a type needs to offer | 18 |
| `extend` | Give an interface to a type that already exists | 18 |
| `pool` | Declare a pool, in a module or in a struct | 24 |
| `fn` | Writing the type of a function | 22 |
| `ref` | Declare a reference, or a `ref struct` | 6 and 14 |
| `dyn` | Use a templateless interface | 18 |
| `where` | Require something from the arguments of a function, or the parameters of a template | 12 and 18 |
| `from` | Say where a returned reference comes from. After the name of a type and a dot, it is the conversion from a number, as in `Baud.from(9600)` | 10 and 18 |
| `unsafe` | Mark an operation that the compiler does not check | 30 |

### Control

| Word | What is it for | Chapter |
| --- | --- | --- |
| `if`, `else` | Decide | 4 |
| `while` | Repeat while a condition holds | 4 |
| `for`, `in`, `by`, `rev` | Cycle through a track or collection, either stepwise or backwards. `in` also asks if a value is in a range | 4 |
| `break`, `continue` | Getting out of a loop, or jumping to the next loop | 4 |
| `return` | Return a value | 4 |
| `switch`, `case`, `default` | Choose between cases | 10 |
| `select` | Waiting for several things at the same time | 26 |
| `try` | Forward an error to the caller | 12 |
| `defer` | Leave something for the end of the block | 12 |

### Values and standards

| Word | What is it for | Chapter |
| --- | --- | --- |
| `true`, `false` | The two values of `bool` | 4 |
| `none`, `some` | An empty optional, or with value | 10 |
| `ok`, `err` | A result that worked, or a mistake | 12 |
| `is` | Ask for a pattern, or for an interface | 10 and 32 |
| `Self` | The type you are inside | 8 |
| `void` | The absence of value | 4 |
| `auto` | Ask the compiler for a type or size that it knows how to deduce | 4, 16 and 22 |

## Functions that are part of the language

| Function | What is it for | Chapter |
| --- | --- | --- |
| `assert(condição)` | Assert something, in a test or compilation | 20 and 32 |
| `panic(texto)` | Stop the program with a trap | 12 |
| `wrap(conta)` | Make an account that goes around | 4 |
| `sat(conta)` | Make an account that stops at the limit | 4 |
| `checked(conta)` | Make an account that returns an optional | 11 |

## Basic types

| Type | What you keep |
| --- | --- |
| `bool` | `true` or `false` |
| `i8`, `i16`, `i32`, `i64` | Signed integers |
| `u8`, `u16`, `u32`, `u64` | Unsigned integers |
| `usize` | A size or a position |
| `f32`, `f64` | Numbers with fractional part |
| `rune` | A Unicode letter |
| `str` | A text, viewed by reference |

## Type shapes

| Shape | What it is | Chapter |
| --- | --- | --- |
| `T[N]` | An array of `N` values | 4 |
| `T[]` | A slice | 5 |
| `T?` | An optional | 10 |
| `T!E` | A value or an error | 12 |
| `ref T`, `const ref T` | A reference for writing, or just for reading | 6 |
| `R fn(A)` | A function | 22 |
| `Nome<T, N>` | A mold with the parameters filled in | 17 |
| `ref dyn Interface` | A reference to any type that declares the interface | 18 |

## Constants of all kinds

| Constant | What it is | Chapter |
| --- | --- | --- |
| `T.min`, `T.max` | The smallest and largest value, in numeric types | 4 |
| `T.size`, `T.align` | The size and alignment, in bytes | 30 |
| `T.name`, `T.kind` | The name and species of the type | 32 |
| `T.fields`, `T.variants` | The fields of a struct, the variants of an enum | 32 |
