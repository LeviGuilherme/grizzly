# Appendix F: coming from C

This appendix is for anyone who has C code and wants to take it to Grizzly. It has four parts: the recommended path, the translation of each construction, what has no direct translation and asks for a decision, and an example from beginning to end.

## One module at a time

Don't rewrite everything. Grizzly generates C and talks to C in both directions, and therefore a project can be half of each for as long as necessary. The way that works is this:

| Step | What to do | Where is it explained |
| --- | --- | --- |
| 1 | Create a package Grizzly within the project, and list the C files in `c_sources`. The project compiles as before, now with the command `grizzly` | Chapter 30 |
| 2 | Choose a module. The best candidate is small, has few dependencies, and often fails: a message parser, a queue, a check calculation |  |
| 3 | Write the module in Grizzly, with tests. The cases you already knew off the top of your head become functions `@test` | Chapter 20 |
| 4 | Offer the functions to the rest of the project with `@export`, with the same names as before. The C code that called them does not change | Chapter 30 |
| 5 | Delete the old C file, and repeat with the next module |  |

For what the new module needs to call in C, use `import c` with the header that already exists. A file `.bind.toml` describes once what the header doesn't say, and calls are left without `unsafe`.

If the project has to go on compiling without the `grizzly` command, the opposite way exists too: `grizzly build --lib` generates a library and a header, which go into the Makefile like any other. Step 1 is left for later, and the others are the same.

The order that usually works is from the outside in: first, what receives data from the outside, such as analyzers and protocols, which is where an overflow buffer becomes a security breach. Lastly, the drivers, who have more `unsafe` and earn less.

## The translation

Most C has an equivalent form, and often the same.

### Types and values

| In C | In Grizzly | Observation |
| --- | --- | --- |
| `uint8_t`, `int32_t`, `size_t` | `u8`, `i32`, `usize` | The size is in the name |
| `int`, `long`, `char` | `i32`, `i64`, `u8` | Choose the size. C types exist as `c.int` and `c.long`, just to call C |
| `float`, `double` | `f32`, `f64` |  |
| `int x;` | `i32 x = 0;` | Every variable is born with a value |
| `const int MAX = 10;` and `#define MAX 10` | `const i32 MAX = 10;` |  |
| `(uint8_t)x` | `u8(x)`, `u8.wrap(x)` or `u8.sat(x)` | You choose what happens when it doesn't fit |
| `int a[8];` | `i32[8] a = {};` | The size is part of the type, before the name |
| `sizeof(T)` | `T.size` |  |
| `typedef` | `type` |  |
| `struct point p = { .x = 1 };` | `Point p = { .x = 1 };` | Without the word `struct` in use |
| `enum` | `enum` | The names are within the type: `Color.Red` |
| `char *s` and `"texto"` | `str` | A `str` knows its size, does not end in zero and is always valid UTF-8 |
| `char32_t` | `rune` | Always a letter that exists: `'ã'` |
| `const char *` with arbitrary bytes | `const u8[]` | `str.from_utf8(bytes)` checks whether they are text |
| `strcmp(a, b) == 0`, `strcmp(a, b) < 0` | `a == b`, `a < b` |  |
| `strstr(s, x)`, `strchr(s, ',')` | `s.find(x)`, `s.find(",")` | The position, or `none` |
| `strncmp(s, "read ", 5) == 0` | `s.starts_with("read ")` | `s.strip_prefix("read ")` gives the rest |
| `strtok(s, ",")` | `s.split(",")` | Does not change the text, and gives the empty parts |
| `isdigit(c)`, `isalpha(c)` | `c.is_digit_ascii()`, `c.is_letter_ascii()` | Without `_ascii`, they work for any language |
| `s[n] = 0;` to cut a text | `s.fit(n)` | Does not split an accented letter |
| `bool`, with `stdbool.h` | `bool` | A number does not serve as a condition: write `n != 0` |

### Commands

| In C | In Grizzly | Observation |
| --- | --- | --- |
| `for (int i = 0; i < n; i++)` | `for (i in 0..n)` |  |
| `for (int i = n - 1; i >= 0; i--)` | `for (i in rev 0..n)` |  |
| `for (i = 0; i < n; i += 2)` | `for (i in 0..n by 2)` |  |
| Traverse an array with index | `for (item in items)` |  |
| `i++` | `i += 1` |  |
| `while`, `if`, `break`, `continue`, `return` | Equal | Keys are mandatory |
| `switch` with `break` in each case | `switch` without `break` | One case never falls into the next, and no case can be missing |
| `x = a ? b : c;` | `if` and `else` common | There is no short form |
| `int (*f)(int)` | `i32 fn(i32)` | The name of the variable comes after the type |
| A function pointer with a `void *ctx` | A closure | It carries the variables it uses |
| `printf("%d\n", n)` | `io.println("{n}")` | The type comes from the value, not the format |

### Organization

| In C | In Grizzly | Observation |
| --- | --- | --- |
| One `.h` and one `.c` | A file `.grz` | There are no headers or repeated statements |
| `#include "x.h"` | `import x;` | Names are used as `x.nome` |
| Functions declared before use, with `main` at the end | `main` right after the `import`s and constants | The order is free, and the convention is to read from the general to the detail. Chapter 2 |
| `static`, in a function or global variable | Nothing | Everything is private in the file, except what takes `pub` |
| A function declared in the header | `pub` |  |
| Makefile or CMake | `grizzly.toml` |  |
| `int main(int argc, char **argv)` | `void main(const str[] args)` | `args.len()` in the place of `argc`. The program's name is not in the list: `argv[1]` is `args[0]` |
| `#ifdef` | `if` with constant condition | Both sides are checked, and only one enters the program. Chapter 32 |

## What calls for a decision

There is no line-by-line translation here. Each row in this table is a question that C left unanswered, and that Grizzly asks you to answer.

| In C | The question | In Grizzly | Chapter |
| --- | --- | --- | --- |
| A pointer as a parameter, `T *p` | Is it to read or to change? | `const ref T` or `ref T` | 6 |
| A pointer and a size, `T *p, size_t n` |  | A slice, `T[]` or `const T[]`, which takes the size along | 6 |
| A pointer that can be `NULL` | Can it really be missed? | `T?`, which the compiler forces to check | 10 |
| A pointer stored in a struct | Who owns what he points to? | The value within the struct, or a handle to a pool | 24 |
| A linked list, a tree, a graph |  | A pool, with handles in place of pointers | 24 |
| `malloc` and `free` | How much memory is there, and who gives it back? | A collection with fixed capacity, or an arena, or `mem.heap`. The owner returns it alone | 16 |
| Return `-1` and query `errno` | What are the possible errors? | `T!E`, with `try` | 12 |
| `goto cleanup;` |  | `defer`, or a type with `Drop` | 12 and 24 |
| `union` with a field that says what's inside |  | `enum` with data, and `switch` | 10 |
| Function pointer |  | A type `fn`, or an interface | 22 and 18 |
| Function pointer with `void *contexto` |  | A closure | 22 |
| `void *` to serve any type |  | A mold, `<T>` | 18 |
| Macro with parameters |  | A function, or a mold when it serves several types | 4 and 18 |
| Macro that calculates a table |  | A function that runs on compilation | 32 |
| Bit fields |  | `@as` and `@bits`, with fixed position | 30 |
| `volatile`, for a register |  | `Reg<T>` | 29 |
| A global variable changed by everyone | Who can change? | A value of `main` passed by reference, or a pool | 28 |
| Threads with a lock next to the data |  | `Mutex<T>`, with the data inside the lock, or a channel | 26 |
| A split variable with an interrupt |  | `Critical<T>` or `Atomic<T>` | 30 |

The line that costs the most is the saved hands. In C, one struct points to another without saying who owns who, and the program works as long as everyone remembers. Before translating, draw who owns each piece of data. Chapter 28 has the usual forms, and almost always the answer is one of three: the value lives within the owner, or it lives in a pool and is quoted by handle, or it is sent through a channel.

Three things do not exist, on purpose: pointer arithmetic outside of `unsafe`, functions with a variable number of arguments and `goto`.

## An example

A small function, like those found in all firmware. It calculates the average of a set of readings:

```c
#include <stdint.h>
#include <stddef.h>

int average(const uint16_t *samples, size_t count, uint16_t *result) {
    if (samples == NULL || count == 0) {
        return -1;
    }
    uint16_t sum = 0;
    for (size_t i = 0; i < count; i++) {
        sum += samples[i];
    }
    *result = sum / count;
    return 0;
}
```

It has a defect, and perhaps you haven't seen it: `sum` is a `uint16_t`, and with high readings the sum goes around silently. The average comes out wrong, without any warning.

The translation, step by step:

| No C | The decision | At Grizzly |
| --- | --- | --- |
| `samples` and `count` | Form a read-only buffer | `const u16[] samples` |
| `samples == NULL` | A slice always exists | The conference disappears |
| The result by pointer, and `-1` when there are no reads | The average may be missing | Return `u16?` |
| The loop with index |  | `for (sample in samples)` |

```c,grizzly
pub u16? average(const u16[] samples) {
    if (samples.len() == 0) {
        return none;
    }
    u16 sum = 0;
    for (sample in samples) {
        sum += sample;
    }
    return u16(sum / u16(samples.len()));
}
```

The function has become smaller, and whoever calls it is forced to handle the case without readings. The sum defect was translated together, on purpose. See what happens in the first test with high values:

```c,grizzly
@test
void averages_high_readings() {
    u16[3] samples = { 40_000, 40_000, 40_000 };
    assert(average(samples) == 40_000);
}
```

```console
$ grizzly test
running 1 test
  average.averages_high_readings ... FAILED
    trap: overflow at average.grz:7
0 passed, 1 failed
```

What in C was a wrong average on the client's equipment is now a trap on your table, with the file and the line. The fix is to add it to a larger type:

```c,grizzly
pub u16? average(const u16[] samples) {
    if (samples.len() == 0) {
        return none;
    }
    u32 sum = 0;
    for (sample in samples) {
        sum += sample;
    }
    return u16(sum / u32(samples.len()));
}
```

This usually happens during migration. C code that has been running for years has defects that have never been seen, and the translation brings them to light. Treat each new trap as a find.

## Care

- **Translate the behavior, not the lines.** A loop with an advancing pointer becomes a `for` over a slice. Trying to keep the pointer leads to `unsafe`, and loses what the migration came for.
- **Don't start with `unsafe`.** If the translation of a common module asks for `unsafe`, the owner question has not yet been answered.
- **Accounts that went around on purpose need to say this.** Checksums, number generators, and time counters use `wrap(...)`. The other accounts are now checked.
- **A `char` is not a small number.** For ASCII letters, `u8`. For any letter, `rune`. For arithmetic, the type of the right size.
- **Keep the old tests running.** While the module is called by C with the same names, the project's tests continue to be valid, and compare the new module with the old one.
- **Use `grizzly check --unsafe` as a measure.** The number of `unsafe` in a migrated project should drop with each module, and stay focused on the drivers and the conversation with C.
