# Contract: C layout and runtime

## Instances

- A generic struct instance is a C struct named from the module, the template and its arguments (`queue_Queue_u8_4`, `queue_Queue_main_Reading_8`); its methods are C functions with the same prefix (`queue_Queue_u8_4_push`). The `#line` of each function is the template's line, so the debugger and traps point at `queue.grz`.
- A generic function instance is named the same way (`main_pick_u32`).
- In the release build every instance is `GRZ_FN`, internal to the single unit.

## Interfaces and operators

- An operator on a non-primitive type is a direct call to the implementation (`clock_Task_less(&a, &b)`); there is no table unless `dyn` is written.
- `dyn I` is `struct { void *self; const struct grz_vt_<module>_<I> *vt; }`; each table is a `static const` struct of function pointers, one per (type, interface) used, emitted once.

## Collections

- `List<T, N>`: `struct { T data[N]; size_t len; }`. `push` is a comparison with `N`, a store and an increment.
- `List<T>`: `struct { T *data; size_t cap; size_t len; struct grz_dyn_alloc alloc; }`.
- `Text<N>`: `struct { uint8_t data[N]; size_t len; }`; it converts to `str` as `{ data, len }`.
- `Map<K, V, N>`: the fields of `data-model.md`, as arrays inside the struct.
- `mem.Arena`: `struct { uint8_t *ptr; size_t size; size_t used; }`; an allocation is an alignment, a comparison and an addition.

## Runtime (`src/rt/grz_rt.h`)

| Function | Role |
| --- | --- |
| `grz_sys_alloc(size, align)`, `grz_sys_grow`, `grz_sys_free` | `mem.heap`, over `malloc`, `realloc` and `free`; `NULL` on failure, never a trap |
| `grz_parse_f64(ptr, len, *out)` | `strtod` on text already checked by `std.text`; reports an infinite result |
| `grz_writer` and `grz_writer_print*` | `io.Writer` to standard output, standard error or a `Text` buffer |

No other runtime change: indexes, overflow and conversions keep their existing traps.
