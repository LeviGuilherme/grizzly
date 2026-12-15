# Contract: C layout and runtime

## Instances

- A generic struct instance is a C struct named from the module, the template and its arguments (`queue_Queue_u8_4`, `queue_Queue_main_Reading_8`); its methods are C functions with the same prefix (`queue_Queue_u8_4_push`). The `#line` of each function is the template's line, so the debugger and traps point at `queue.grz`.
- A generic function instance is named the same way (`main_pick_u32`).
- In the release build every instance is `GRZ_FN`, internal to the single unit.

## Interfaces and operators

- An operator on a non-primitive type is a direct call to the implementation (`clock_Task_less(&a, &b)`); there is no table unless `dyn` is written.
- `dyn I` is `struct { void *self; const struct grz_vt_<module>_<I> *vt; }`; each table is a `static const` struct of function pointers, one per (type, interface) used, emitted once.

## Collections

- `List<T, N>`: `struct { struct { T data[N]; } data; size_t count; }`, the array of `T[N]` and its count. `push` is a comparison with `N`, a store and an increment. `xs[i]` checks `i` against `count` and then against `N`, as two `grz_index_u`; a slice or a `for` is one `grz_slice_check` against `count` and a pointer with a length.
- `List<T>`: `struct { T *data; size_t cap; size_t len; struct grz_dyn_alloc alloc; }`.
- `Text<N>`: `struct { struct { uint8_t data[N]; } bytes; size_t count; }`; it converts to `str` as `{ bytes.data, count }`. `t.format(...)` writes into a buffer of `N` bytes on the stack through `grz_sink`, and copies it into the text only when everything fit.
- `Map<K, V, N>`: the fields of `data-model.md`, as arrays inside the struct. The hash of a key is `grz_fnv` over the bytes of each field, never the padding, combined with `grz_hash_mix`; one function per hashed type is emitted in the header.
- `mem.Arena`: `struct { uint8_t *ptr; size_t size; size_t used; }`; an allocation is an alignment, a comparison and an addition.

## Runtime (`src/rt/grz_rt.h`)

| Function | Role |
| --- | --- |
| `grz_sys_alloc(size, align)`, `grz_sys_grow`, `grz_sys_free` | `mem.heap`, over `malloc`, `realloc` and `free`; `NULL` on failure, never a trap |
| `grz_parse_f64(text, *out)`, `grz_parse_f32` | `strtod` and `strtof` on text already checked by `std.text`, copied on the stack and ended with a zero, or, past 780 bytes, written as `0.<digits>e<exponent>` with at most 780 significant digits and a six-digit exponent; false for an infinite result. Nothing is allocated |
| `grz_sink_t`, `grz_sink`, `grz_out` | Where the printing functions write: standard output, or the buffer of a `Text` while its `format` runs; a buffer that would overflow is marked `full` |
| `grz_site_t`, `grz_site` | The file and line of the last call from the program into the library; a check that fails inside `std.list`, `std.text` or `std.map` reports it |
| `grz_fnv`, `grz_hash_mix` | FNV-1a over bytes, and the combination of the hashes of the fields |

No other runtime change: indexes, overflow and conversions keep their existing traps. A call from the program into the library stores its file and line in `grz_site` before the call (two stores); a call inside the library stores nothing.
