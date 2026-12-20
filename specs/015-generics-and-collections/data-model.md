# Data model: Generics and collections

The new entities of the compiler and of the library. Names are those of the code to be written; every one has a direct Grizzly equivalent (R20).

## Types (`types.rs`)

| Variant | Holds | Notes |
| --- | --- | --- |
| `Ty::Param(template, index)` | A type parameter of the template being checked | Only in the abstract instance of a template and in instances that depend on it; never emitted |
| `Ty::Inst(TemplateId, Vec<GenArg>)` | A use of a generic struct with its arguments | `GenArg` is `Type(Ty)` or `Value(ConstVal)`; `Queue<u8, 4>` |
| `Ty::Dyn(InterfaceId)` | `dyn I` | Only as the target of a reference |
| `Ty::Array(Box<Ty>, ArrayLen)` | Changed: `ArrayLen` is `Known(u64)` or `Expr(ConstExpr)` over value parameters | `T[N]`, `usize[N * 2]` |

A type is a reference for the rules of Chapter 6 when it is a slice, a `ref` field, a `dyn` reference, or an instance whose arguments or fields are references (R1, FR-009).

## Signatures (`sigs.rs`, `ifaces.rs`)

- **TemplateInfo**: the struct or function, its parameters (`TypeParam { name, bounds }`, `ValueParam { name, ty }`), its `where` conditions (value conditions and bounds), and, for structs, the number of parameters that picks the form (R10).
- **InterfaceInfo**: module, name, required signatures (with `Self`), functions with a body, whether it is a marker (`Copy`, `Zero`).
- **Implementation**: (type or template, interface) → the functions that satisfy it, where it was declared (struct, `extend`, derived), and its condition (`if T: Show`).
- **FnInfo**, changed: `generics: Option<TemplateId>`, `origins: Option<Vec<Origin>>` (`Param(i)` or `Field(i, path)`), `stores: Vec<(usize, usize)>`.
- **StructInfo**, changed: `is_ref` (`pub ref struct`), `zero` (declares `Zero`), `attrs` (`@sequence`, `@text`, `@release`, only in `src/std/`).

## Instances (`sigs.rs`, rounds in `driver.rs`)

- **InstKey**: (template, arguments). An argument is a type or a value; in the abstract instance, the template's own parameters.
- **Instance**: the key, its struct or function in the tables of `sigs`, the C name (`queue_Queue_u8_4`, R1), whether it is the template's abstract instance, and whether it depends on another template's parameters (never emitted).
- **Requests**: the uses of instances that do not exist yet, with where each was used; the next round makes them, until a round finds none or the depth limit (R21).

## The library (`src/std/`)

| Module | Types | Functions |
| --- | --- | --- |
| `core` (built in, no import) | interfaces `Eq`, `Ord`, `Hash`, `Show`, `Add`, `Sub`, `Mul`, `Copy`, `Zero` | `take` |
| `std.list` | `List<T, N>`, `List<T>`, `Error` | `list.new(alloc)` |
| `std.text` | `Text<N>`, `Text`, `Error`, `ParseError` | `text.new(alloc)`, the `parse` functions of the primitive types |
| `std.map` | `Map<K, V, N>`, `Map<K, V>`, `Entry<K, V>`, `Error` | `map.new(alloc)` |
| `std.mem` | `Arena`, `Heap`, `Error`, interface `Allocator` | `mem.arena(&array)`, constant `mem.heap` |
| `std.io` (changed) | `Writer` | `Writer.print` |

### `List<T, N>` (fields private)

| Field | Type |
| --- | --- |
| `data` | `T[N]`; the positions from `count` on are always zero |
| `count` | `usize` |

### `List<T>` (`pub ref struct`, fields private)

| Field | Type |
| --- | --- |
| `data` | `T[]` (the block; its length is the capacity); the positions from `count` on are zero when `T` owns a resource, and never read otherwise |
| `count` | `usize` |
| `alloc` | `const ref dyn mem.Allocator` |

`Text` has the same fields with `u8[] bytes`, whose positions from `count` on are always zero. `Map<K, V>` has `Entry<K, V>[] entries`, `count`, `u32[] slots` (twice as many as entries) and `alloc`. All three carry `@release`: when the owner ends, the elements that own a resource give it back and the blocks go to `alloc.free`.

### `Map<K, V, N>` (fields private)

| Field | Type |
| --- | --- |
| `entries` | `Entry<K, V>[N]`, in the order stored; the positions from `count` on are zero |
| `count` | `usize` |
| `slots` | `u32[2N]`; `0` empty, `i + 1` entry `i`, found by linear probing from `hash(key) % 2N` |

`remove` moves the later entries down one place, keeping their order, and builds the slots again: no tombstones, so a lookup never walks past removed keys, at the price of a `remove` that costs `O(N)`.

### `mem.Arena`

| Field | Type |
| --- | --- |
| `space` | `u8[]`, the program's array |
| `used` | `usize`, public, `@cell`: moved by `allocate` through a `const ref`, read-only outside `std.mem` |

`mem.Heap` has no fields; `mem.heap` is its one constant.

## State and rules

- A `List`, `Text` or `Map` with a capacity is an ordinary value: `Copy` when its elements are, dropped element by element when they own resources.
- A collection with an allocator is a resource: moved, never copied, and released when its owner ends. It is frozen against its allocator from `new` until its last use (its end, when its elements own resources); `reset` needs the arena unfrozen.
- A `for` over a collection, a slice of it, and a `str` taken from a `Text` freeze the collection until their last use.
