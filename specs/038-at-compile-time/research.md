# Research: At compile time

Tried on 2026-12-30 with the compiler of `dev` after plan 1, in a scratch copy, on an x86-64 Linux machine.

**R1. Who runs the function.** Three ways were weighed:

| Way | For | Against |
| --- | --- | --- |
| Evaluate the typed tree, in the compiler | The types and the kinds of arithmetic are already decided there; the target may be another; it cannot reach the machine | A second meaning of each operation, which has to match the generated C |
| Generate C, build it and run it | One meaning only | A C compiler for each constant, no answer for a chip, no limit of work, and code of a dependency running in the machine of who compiles |
| Evaluate the tree of the parser | Runs before the types are known | Types, templates and overloads would be decided twice |

The first. Rule 15 and SC-002 hold the second meaning to the first one.

**R2. It works and it is fast enough.** An evaluator of 100 lines over the typed tree ran two functions:

| Function | Steps | Time | Each step |
| --- | --- | --- | --- |
| `make_table` of Chapter 32 | 20,743 | 0.26 ms | 12 ns |
| Prime numbers up to 3000, by division | 3,641,237 | 50 ms | 14 ns |

The table has the published values of the CRC-32 (position 1 is `0x77073096`, position 255 is `0x2D02EF8D`). A step is a statement or an expression. A limit of 10 million steps is about 0.15 seconds here, enough for tables hundreds of times larger than this one. The evaluator of the plan does more in each step (references, the place of a trap), so SC-004 leaves room.

**R3. Values that types need.** `const usize N = count(); u8[N] line;` needs the body of `count` before the types are complete. The compiler already repeats the signatures and the bodies in rounds, until no new copy of a template appears (`compile_saving` in `src/driver.rs`, `sigs::Known`). A constant with a call is unknown in the first round, which gives no errors about it; its function, checked in that round, is evaluated, and the next round knows the value. A program with no such constant has no extra round (SC-003).

**R4. The collections need little.** `List`, `Text` and `Map` with a capacity are written in Grizzly in `src/std/`, over arrays, and use about ten functions of `std.mem` (`copy`, `find`, `slide_up`, `slide_down`, `clear_each`, `as_text`, `text_len`, `text_bad`, `next_rune`, `put_rune`). The evaluator runs their code and knows those ten.

**R5. References.** A place is a variable and the way to it (fields and positions). A reference and a slice are a place, and a slice has its limits too. The rules of ownership were checked before, so nothing refers to what has ended. No address exists, so no result depends on one.

**R6. Sizes.** The C compiler decides the size of a struct, and `T.size` is needed before the C exists. The compiler already calculates the format of structs with `@at` for each target (`src/sigs/layout.rs`), and the C it writes for each type is fixed, so it can calculate the others. Each size the program uses goes to the C as a `_Static_assert`, so a difference stops the build instead of giving a wrong number.

**R7. Floating point.** Rust and C follow IEEE 754 in the four operations, comparisons, conversions and the square root, with one result. The other functions of the C library differ in the last digit between systems, and are refused at compile time.

**R8. What a side left out keeps.** Languages differ. In D and Zig a side left out is parsed only, and a mistake in a name is found by who compiles for that target. In Rust the attributes of `cfg` remove it before the names. The book asks for names that exist in some target. Names of items and variables are looked up; fields and methods need types, and stay for `check --all-targets`.
