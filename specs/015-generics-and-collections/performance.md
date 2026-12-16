# Performance notes: Generics and collections

One note per feature of the stage (IMP-020, R19): the C it becomes, its cost against hand-written C measured with `bench/`, and the checks it adds. A note is written when its milestone ends; a feature whose cost is not understood does not close its chapter.

| Feature | Milestone | Note |
| --- | --- | --- |
| Templates | M1 | [below](#templates) |
| Interfaces and operators | M2 | [below](#interfaces-and-operators) |
| `dyn` | M2 | [below](#dyn) |
| `List<T, N>` | M3 | [below](#listt-n) |
| `Text<N>` | M3 | [below](#textn) |
| `Map<K, V, N>` | M3 | [below](#mapk-v-n) |
| `T.parse` | M4 | [below](#tparse) |
| Arena and `mem.heap` | M5 | [below](#arena-and-memheap) |
| `from` | M6 | compile time only: nothing in the C, and nothing at run time |
| The suite's programs | M7 | [below](#the-suites-programs) |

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

## `List<T, N>`

**The C.** A struct with the array and a count, inside the variable that declares it: no pointer, no allocation. The methods are the C functions of `std/list.grz`, an ordinary template instance (`grz_list_List_u32_1024_push`), which the release build inlines. `push` is a comparison with `N`, a store and an increment. `xs[i]` is two index checks, against `count` and against `N`; a slice of the list, a `for` over it and a list given as a slice are one `grz_slice_check` against `count`, after which the loop runs over a pointer and a length with no check per element. `sort` is a heapsort on the array in place, with no memory beyond the list.

**Against hand-written C.** Measured with clang 18 `-O2` on Linux x86-64, the median of 7 runs: filling a `List<u32, 1024>` with `push` and summing it with `for` 400,000 times takes 0.157 s, against 0.080 s for the same struct and loop in C without checks and 0.144 s for that C with an overflow check on the sum (`__builtin_add_overflow`). The gap to plain C is the overflow check of `total +=`, which stops the C compiler from vectorizing the sum, as it does in every Grizzly loop; the remaining 9% come with the call to `push`: the two stores of the call site and the test of its result. Summing by position instead (`xs[i]` in `0..xs.len()`) adds the two index checks per element: 0.267 s against 0.121 s.

**What it costs.** The whole capacity always, in the variable: a `List<u32, 1024>` is 4 KiB and a `{}` writes zeros over all of it, which the C version written with `= {0}` does too. Code size: one copy of each method per element type and capacity used.

**Checks it adds.** At run time: `push` returning `Error.Full`; the index check against `count` (and against `N`, which `count <= N` makes redundant; proving it is IMP-005, in the second plan of this stage); one slice check per `for` or slice. At compile time: freezing the list while a `for`, a slice or a `str` of it is in use (`E0501`), and `E0702` for `sort` on elements that are not `Ord`.

## `Text<N>`

**The C.** A `List` of bytes with the promise of UTF-8: `struct { struct { uint8_t data[N]; } bytes; size_t count; }`. Converting to `str` is a pointer and a length, with no copy. `==` with a `str` or another `Text` compares lengths and then bytes, as `str` does. A literal given to a `Text` is checked at compile time against `N` (`E0211`) and copied with `memcpy`. `t.format(...)` points the printing functions at a buffer of `N` bytes on the stack (`grz_sink`), runs the same code `io.println` runs, and copies the buffer into the text only when everything fit, so a text that is too small keeps its old content.

**Against hand-written C.** Formatting `"id-{n}-x"` into a `Text<32>` 2,000,000 times takes 0.067 s, against 0.084 s for `snprintf` into a struct of the same shape: the numbers are written by Grizzly's own formatting and not parsed from a format string at run time.

**What it costs.** The whole capacity in the variable, as `List`; `format` needs `N` bytes of stack for its buffer. Printing to standard output goes through `grz_out`, one test of `grz_sink` per piece written; `print_heavy` shows no change against `dev` (0.230 s against 0.229 s).

**Checks it adds.** At run time: `set`, `append` and `format` returning `Error.Full`. At compile time: `E0211` for a literal that does not fit, and `E0216` for `auto` outside a local variable with its value.

## `Map<K, V, N>`

**The C.** The entries in the order stored, their count, and a table of `2N` slots of positions, all inside the struct (`data-model.md`). A lookup hashes the key (FNV-1a over the bytes of each field, one function per key type, emitted in the header), then probes the table linearly; the `for` walks the entries as it walks a list. `remove` moves the later entries down and rebuilds the table, so lookups never meet a removed key.

**Against hand-written C.** 200,000 rounds of 1,000 lookups of `u32` keys in a `Map<u32, u32, 1024>` take 0.451 s, against 0.368 s for the same table written in C with the same hash and probing (ratio 1.23). The difference is the index checks in the probe (`slots[at]` and `entries[s - 1]`), which C does not have; `at < 2N` follows from the `%` and `s - 1 < count` from the invariant of the table, and proving them is IMP-005.

**What it costs.** `N` entries and `2N` slots of 4 bytes in the variable. `remove` costs `O(N)`; `put` and `get` cost one hash and a probe that stays short while the table is at most half full, which `2N` slots guarantee.

**Checks it adds.** At run time: `put` returning `Error.Full`, and the index checks of the probe. At compile time: `E0702` for a key type that is not `Eq` and `Hash` (a `f64`), and the freezing of the map during a `for`.

## `T.parse`

**The C.** `u32.parse(s)` is a call of `parse_unsigned(s, 10, 32)` from `std/text.grz`, an ordinary Grizzly function: one loop over the bytes that turns each into a digit and accumulates with a checked multiply and add, then a comparison with the largest value of the type and a C cast to it, which always fits. A signed type parses its digits as an unsigned magnitude with the limit of the sign. `f64.parse(s)` checks the grammar of a decimal number in Grizzly (`check_float`), then the runtime copies the text into a buffer on the stack and ends it with a zero (a text longer than 780 bytes is written as `0.<digits>e<exponent>` with at most 780 significant digits), and calls `strtod` (`strtof` for `f32`), so the value is correctly rounded as the C library rounds it; an infinite result is `Range`. `bool.parse` compares with `true` and `false`. A type with a range, as `Percent`, parses its base type and compares the value with the two ends of its range.

**Against hand-written C.** Parsing four `u32` texts 5,000,000 times takes 0.283 s, against 0.357 s for the C a careful programmer writes (`strtoull`, then refusing an empty text, a sign, a space, trailing bytes and a value past `UINT32_MAX`): the Grizzly loop knows the base and the length and does not look at the locale. Parsing four `f64` texts 2,000,000 times takes 0.620 s, against 0.559 s for a bare `strtod` that checks only for trailing bytes, which accepts `" 1"`, `"+1"`, `"inf"` and `"0x1p3"`: the 11% are the grammar check and the copy.

**What it costs.** Nothing outside the call and about 800 bytes of stack for a float; `std.text` is loaded when a program calls `parse` or `parse_base` on a primitive type, even without its `import`. Nothing is allocated, whatever the length of the text.

**Checks it adds.** At run time: `ParseError.Empty`, `Invalid` and `Range` as values, never traps; a base outside 2 to 36 is a trap `panic` at the line of the call. At compile time: `E0604` for a result used as a number without handling the error, and `E0101` for `parse_base` on a float or on `bool`.

## Arena and `mem.heap`

**The C.** `mem.Arena` is `struct { grz_sl_u8 space; size_t used; }`, a slice of the program's array and a mark. `allocate` is the padding to the alignment asked (`grz_pad`, one negation and one `&` on the address), a comparison with the room left and an addition, all in `std/mem.grz`. `mem.heap` is a struct with no data whose functions call `malloc`, `realloc` and `free` through `grz_sys_alloc`, `grz_sys_grow` and `grz_sys_free`, which give back an empty slice instead of trapping when the system has no memory. A collection with an allocator is `struct { grz_sl_T data; size_t count; grz_dyn_mem_Allocator alloc; }` (a `Map` has a second block for its slots): its block, its count and the allocator as a pointer and a table. Only growing goes through the table: `push` is a comparison of the count with the length of the block, then the store of a `List<T, N>`. Growing is `mem.renew`, written by the compiler for the library: the size in bytes of `count` elements (`SIZE_MAX` when it overflows, which no allocator gives), `allocate` for an empty block and `grow` for the others, with the alignment of the element type. The new places of the block are zero only when the element type owns a resource, because assigning to such a place gives back what was there. A collection whose owner ends calls its `release`: the elements that own a resource give it back, and the block goes to `free`, which does nothing on an arena.

**Against hand-written C.** Measured with clang 18 `-O2` on Linux x86-64, the median of 15 runs: 20 rounds of 1,000,000 `push` of `u32` into a `List<u32>` from `mem.heap`, a sum with `for` and the end of the list take 0.025 s, against 0.018 s for the same doubling list written in C over `realloc` without checks and 0.025 s for that C with the index check of the store and the overflow check of the count (ratio 1.00). Copying an 8-byte text into an arena 200,000,000 times, with `reset` every 50,000, takes 0.009 s against 0.037 s for a bump allocator in C on an array of the same size: Clang sees through the Grizzly loop, which works on a local array, more than through the C one.

**What it costs.** An arena costs the array it is given and nothing else; the blocks a collection leaves behind when it grows stay used until `reset`, as Chapter 16 says. A collection with an allocator costs three words more than its elements (four for a `Map`), and a `List` from `mem.heap` holds at most twice the memory of its elements. `Text.format` on a text with an allocator writes into the free part of its block and moves the result to the start; when it does not fit, the block grows once to the size the first pass counted and the text is written again, so the `show` of a value runs twice in that case.

**Checks it adds.** At run time: `push`, `insert`, `reserve`, `set`, `append`, `format`, `put` and `arena.copy` returning `mem.Error.OutOfMemory`, never a trap. With an allocator the program writes, each new block is checked for its length and alignment, and the collection copies its elements itself instead of calling `grow`; with `mem.heap` and an arena nothing is added, since the table says the allocator is the library's. At compile time: `E0504` for a collection that would outlive its arena, `E0501` for `reset` while a collection from the arena is still used (also by its end, when its elements own resources), `E0505` for writing `arena.used`, and `E0304` for `take` of a collection with an allocator, which has no zero value.

## The suite's programs

Five programs of `bench/programs/` (FR-036) use the stage as a reader would, each written also in C, C++, Rust and Go with the containers of that language. Measured with `python3 bench/run.py --runs 15` (`generic_queue`, `registry` and `map_lookup` again after their inputs grew past 200 ms), clang 18 `-O2` on Linux x86-64, median time and ratio to the C version:

| Program | Grizzly | C | Grizzly / C | C++ | Rust | Rust, checked | Go |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `registry` | 0.203 s | 0.236 s | 0.86 | 1.17 | 1.04 | 1.05 | 1.18 |
| `text_build` | 0.506 s | 0.374 s | 1.35 | 0.46 | 0.52 | 0.51 | 0.46 |
| `map_lookup` | 0.495 s | 0.293 s | 1.69 | 0.67 | 0.60 | 0.61 | 1.02 |
| `generic_queue` | 0.515 s | 0.278 s | 1.85 | 0.96 | 1.14 | 1.06 | 4.67 |
| `list_ops` | 0.236 s | 0.124 s | 1.90 | 1.27 | 1.49 | 1.80 | 1.59 |

The C versions have no checks, and the ratios are the price of the checks Grizzly cannot yet prove unnecessary, which the second plan of the stage (IMP-005, IMP-013, IMP-014) and the evaluation of the stage take up:

- `generic_queue`: with the index and overflow checks of `push` and `pop` taken out of the generated C by hand, the program runs about as fast as C, and the zero `take` leaves in the popped place costs about 15% of the Grizzly time on its own. The checks are the ones of `ring_buffer` (`(head + count) % N` as an index, `count += 1` after `count == N` returned); there Clang removes them, here the optional result keeps them in the loop. Proving them (IMP-005, IMP-013) removes them for every instance.
- `list_ops`: `remove` in the middle of a list moved one element at a time, with a check per move, which made the program 2.94 times C; `mem.slide_down` and `mem.slide_up` move the elements as one block, as C's `memmove` does, and leave it at 1.90. What remains are the index checks of the reads and the overflow checks of the sum.
- `map_lookup`: each `get` hashes the key with FNV-1a byte by byte, with a checked index per probe, where the C version hashes with one multiplication; C++ and Rust use their own faster hashes. A hash of a whole integer at once is a change of the library, not of the language.
- `text_build`: `format` writes each value through `io.Writer` and checks the room of the text for each piece; C++, Rust and Go write a number straight into their string.
- `generic_queue` in Go: Go has no constant parameters, so its queue keeps the length in a field (both capacities are powers of two, and it indexes with a mask, as the other compilers do with `% N`); Go compiles one body for both element types and passes their details at run time, the likely cause of the rest of its 4.67.
- `registry`: the program of Chapter 15 reads short names and finds them in a `List<Entry, 32>` by comparing texts, with the length first and then the bytes, as the C version does. The checks cost nothing that shows here: the work is reading lines and comparing short texts, and the Grizzly version is 14% faster than C.

The existing programs did not change: every ratio is within the noise of the same suite measured on `dev` before the milestone.
