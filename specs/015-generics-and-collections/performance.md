# Performance notes: Generics and collections

One note per feature of the stage (IMP-020, R19): the C it becomes, its cost against hand-written C measured with `bench/`, and the checks it adds. A note is written when its milestone ends; a feature whose cost is not understood does not close its chapter.

| Feature | Milestone | Note |
| --- | --- | --- |
| Templates | M1 | [below](#templates) |
| Interfaces and operators | M2 | pending |
| `dyn` | M2 | pending |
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

