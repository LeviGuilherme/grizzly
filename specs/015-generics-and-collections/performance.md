# Performance notes: Generics and collections

One note per feature of the stage (IMP-020, R19): the C it becomes, its cost against hand-written C measured with `bench/`, and the checks it adds. A note is written when its milestone ends; a feature whose cost is not understood does not close its chapter.

| Feature | Milestone | Note |
| --- | --- | --- |
| Templates | M1 | [below](#templates) |
| Interfaces and operators | M2 | [below](#interfaces-and-operators) |
| `dyn` | M2 | [below](#dyn) |
| `List<T, N>` | M3 | pending |
| `Text<N>` | M3 | pending |
| `Map<K, V, N>` | M3 | pending |
| `T.parse` | M4 | pending |
| Arena and `mem.heap` | M5 | pending |
| `from` | M6 | pending: compile time only, nothing in the C |

## Templates

**The C.** Each instance is an ordinary C struct and ordinary C functions, named after its arguments (`queue_Queue_u8_4`, `queue_Queue_u8_4_push`). A value parameter is a literal in the C (`((size_t)4)`, `UINT64_C(4)` in an index check), so the C compiler sees the same constants it would see in hand-written code. Nothing is generic at run time: no `void *`, no size passed around, no table. The template's abstract instance and the instances that depend on another template's parameters are never emitted, and a template that no one uses emits nothing.

**Against code written for one type.** The `wire` queue of Chapter 17 as `Queue<u8, 4>`, and the same module written by hand for `u8` and 4, give `push` and `pop` with the same C, line for line, apart from the names and the file named in the traps. The machine code is therefore the same, and so is its speed; a separate timing would only measure noise.

**What it costs.** Code size: one copy of each function per instance used, as in C++ and Rust; a function that is never called on an instance is still emitted for it (the C compiler drops it from the release build, which is one unit). Compile time: the signatures and bodies are checked once per round, and a program needs one round more than the depth of its nested instances (two for the `wire` queue: `main` asks for `Queue<u8, 4>`, the next round makes it). Each concrete instance's body is checked again with its arguments known; `borrow` runs on the template once.

**Checks it adds.** None at run time. At compile time: the `where` conditions on value parameters at every use of the type (`E0703`), and the limit of 64 rounds (`E0707`). The index check in `queue.data[tail]`, with `tail` below `N` by `% N`, stays at run time, as it does in the hand-written version: proving it is IMP-005, in the second plan of this stage.

## Interfaces and operators

**The C.** An interface is a compile-time fact and leaves nothing in the C by itself. A bound `S: Sensor` is checked once on the template; each instance calls the type's own function by name (`main_Thermometer_read(sensor)`), as a call written by hand would. An operator on a type that declares or extends `Eq`, `Ord`, `Add`, `Sub` or `Mul` is a direct call to its function: `first < second` on two `Task` values is `a_Task_less(&first, &second)`, `>` and `<=` swap the arguments and `!=`, `<=` and `>=` add a `!`. On a number, the operator stays the C operator with its overflow check. A derived `Eq` is the field-by-field comparison of Chapter 8. `Show` is a call to the type's `show` at its place in the format, writing to the same output as the rest of the line; `io.Writer` is a struct of one byte that the C compiler removes.

**Against code written for one type.** The call is the function a programmer would have written and called: the same C, and the C compiler inlines it in the release build as it would the hand-written one. A generic function over `Ord` instantiated for `u32` compiles to the `<` of `u32`.

**What it costs.** Nothing at run time beyond the function the type itself provides. At compile time, each use of a bound looks up the implementation by (type, interface): the declaration on the struct, an `extend`, or the derivation rule.

**Checks it adds.** None at run time. At compile time: `E0701` (an operation a bound does not give), `E0702` (a type that does not meet a bound, or a method that only exists where a condition holds), `E0704` (an interface declared and not met), `E0705` (two interfaces asking for one name), `E0706` (`extend` outside the module of the interface or of the type), and `E0102` for a second implementation of one interface for one type.

## `dyn`

**The C.** `ref dyn Sensor` is a struct of two pointers, `{ void *self; const struct grz_vt_main_Sensor *vt; }`, passed by value. Each (type, interface) the program turns into a `dyn` has one `static const` table, with one small `static inline` function per entry that gives the value its type back and calls the type's own function, so no function is ever called through a pointer of another type. A call `sensor.read()` is `t.vt->read(t.self)`. The function that takes the `dyn` is emitted once, whatever the number of types given to it: a program with three sensor types has one `log` and three tables.

**Against code written for one type.** One load of the table pointer and one indirect call, which the C compiler cannot inline: the cost the book's table names. A generic `log<S: Sensor>` emits one copy per type and calls directly. The book's advice stands: templates by default, `dyn` when code size or a mixed collection matters.

**What it costs.** One table of `n` function pointers per (type, interface) used, in read-only memory, and the two pointers of each reference.

**Checks it adds.** None at run time: the table is chosen at compile time from the type given, so a call through it always finds a function of the right type. At compile time: `E0103` for `dyn` outside a parameter and for an interface that cannot have a table (no functions, or a function that takes `Self` anywhere but first and by reference, as `Eq`, `Ord` and `Add` do); `E0702` for a type that is not the interface; `E0502` for a call of a `ref Self` function through a `const ref dyn`. A `ref dyn` lends its value for writing for the call, under the rules of Chapter 6.

