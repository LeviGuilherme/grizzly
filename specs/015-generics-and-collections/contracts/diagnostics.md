# Contract: diagnostics

What the user sees. Tests check the code and the line, never the text (tests/README.md); the texts below are the book's, written by the compiler in the book's format.

## New codes

| Code | When | Where | Book |
| --- | --- | --- | --- |
| `E0701` | An operation on a `T` that its bounds do not allow | The operator or call, in the template | Ch. 17 |
| `E0702` | A type that does not satisfy a bound, or a method absent from an instance | The argument or the call | Ch. 18 |
| `E0703` | Arguments that break a `where` over value parameters, or a length that does not fit | The type or the call; a length that only an instance shows is reported at the length, with a note naming the instance | Ch. 18 |
| `E0704` | A declared interface whose functions are missing or differ | The interface in the declaration | Ch. 18 |
| `E0705` | Two interfaces of one type requiring the same function name | The second interface | Ch. 18 |
| `E0706` | `extend` outside the module of the interface or of the type | The `extend` | Book gap (R5) |
| `E0707` | Instantiation deeper than 64 | The use that went past it | Book gap (R21) |
| `E0211` | A literal larger than the capacity of a `Text` | The literal, with its size | Ch. 16 |
| `E0216` | `auto` as a capacity anywhere but a local variable with its initial value (a field, a `pub` item, a parameter) | `auto` | Ch. 16, 22 |
| `E0304` | `{}` of a struct with private fields, outside its module, without `Zero` | `{}` | Ch. 14 |
| `E0506` | A result that does not come from where `from` says | The returned value | Ch. 18 |
| `E0507` | A `pub struct` holding references without `ref` | The first field that is a reference | Ch. 14 |
| `E0508` | A reference stored in a parameter without `from(dest: origin)` | The stored value | Ch. 18 |

## Notes on existing codes

- An error that only a concrete instance shows is reported in the template's file with `note: in the instance `S<4>``.
- A call written `f<...>(...)` on a function that is not generic is `E0201`, with a help for a comparison read as template arguments (`f(a < b, c > (d))` needs `(a < b)`).
- `import m: A, B;` with a name the module does not have is `E0101`, and with a name that is not `pub`, `E0302`.
- A second implementation of one interface for one type (two `extend`, or an `extend` of an interface the struct declares) is `E0102`, at the second.
- `dyn I` outside a parameter, `dyn I` without `ref` or `const ref`, and `dyn` of an interface that cannot have a table (no functions, or `Self` anywhere but first and by reference, as in `Eq`, `Ord` and `Add`) are `E0103`, at the type.
- A value given for a `dyn I` whose type is not an `I` is `E0702`, at the argument, as for a bound; a call of a `ref Self` function through a `const ref dyn I` is `E0502`.

- `E0205` on an argument of a method of an instance adds `note: `T` is `u8` because `bytes` is a `Queue<u8, 4>``.
- `E0501` adds `note: `tools` has been a reference to `buffer` since line N` when the reference reached the holder through a store (`push`, `from(dest: origin)`), and `note: the `for` on line N uses `xs` until line M` for a frozen collection.
- A call whose `void!E` result is not used (`tools.push(tool);`) is `E0210`, as in Chapter 11, with the help to use `try`; Chapter 15 shows it. `E0210` leaves the types right, so the rules of ownership still run and their errors come in the same report.
- A `{ a, b, c }` for a `List` with more elements than its capacity is `E0201`; for a `Map`, whose fields are private, it is `E0002`.
- `T.parse` and `T.parse_base` give `T!text.ParseError`, also for a type with a range, where a value outside the range is `Range`: a result used as a number is `E0604`; `parse_base` on a float or on `bool` is `E0101`; a base outside 2 to 36 is a trap `panic` at the call.
- Changing the bytes of a `Text` one by one (`t[0] = 255`, `&t` or `&t[a..b]` given as a `u8[]` that changes) is `E0505`: a text is always valid UTF-8, so only its functions change it. `auto` whose initial value is empty is `E0216`.
- `E0504` covers a collection whose allocator ends with the function, named by the nearest origin (`arena`, not the array under it).
- `E0501` covers `arena.reset()` while a collection from the arena is still used, and the end of a collection whose elements own resources, which reads them.
- `E0501` covers changing a collection with an allocator while a view of its block is still used (`u32[] v = &l[0..1];`, `str v = t;`, a `for` over it), since growing frees the old block; changing what a `ref dyn` points to while a reference that came out of it is still used (`a.store.add(x)` after `str v = a.store.view();`); and using a copy of a value that holds a `ref dyn` that changes, or of an arena, in turns with the original: the copy reborrows it for writing.
- `E0302` covers a program that calls the functions of `mem.heap`, directly, through a template's bound or through `dyn mem.Allocator`: only the collections of the library ask the heap for blocks, so no program holds a block of the heap or gives back one it never got.
- The blocks of an allocator the program writes are checked when a collection gets them: a block shorter than asked or not aligned to the element type is a trap `panic`, and so is a collection whose elements own resources on such an allocator, which could give the same block to two collections.
- `E0505` covers writing a `@cell` field outside its module (`arena.used = 0`) and calling a `ref Self` function through a `ref dyn` field of a value lent as `const ref`.
- `E0304` covers `take` of a struct with private fields that does not declare `Zero`, outside its module and outside a template: a collection with an allocator has no zero value.
- `E0217` covers `@cell` and `@release` outside the standard library; `E0103` covers a `ref` or `const ref` field whose type is not a `dyn` interface.
- `E0101` covers the raw memory of `std.mem` (`mem.system_alloc` and the others) called from a program.
- `E0506` is reported at the returned value, with `this comes from `separators`` (or a field, `it.sep`); `E0508` at the value stored, with `help: write `from(items: arena)` to declare it`, also for a store through a `ref T[]` parameter (`dst[0] = s`), a field of an element (`items[0].name = v`), a slice passed on (`fill(&dst, s)`), a slice held by a value parameter, and a call through a `ref dyn` parameter, which may keep any argument. A variable of the function stored where the caller sees it is `E0504`. A store of a template's `T` into its own `Self` needs no `from`: the instance decides. `E0101` covers a name in `from` that is not a parameter, or a field the parameter does not have.

## Traps

No new trap kind. `xs[i]` and `xs[a..b]` past `len`, and `remove(i)` of a position that does not exist, are trap `bounds`. A check that fails inside the library names the line of the program that called it, not a line of `std/list.grz`.
