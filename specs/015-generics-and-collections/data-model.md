# Data model: Generics and collections

The new entities of the compiler and of the library. Names are those of the code to be written; every one has a direct Grizzly equivalent (R20).

## Types (`types.rs`)

| Variant | Holds | Notes |
| --- | --- | --- |
| `Ty::Param(ParamId)` | A type parameter of the template being checked | Only inside a template body; `inst` replaces it |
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

## Instances (`inst.rs`)

- **InstanceKey**: (template, arguments). Arguments are fully known types and values.
- **Instance**: the key, the C name (`list_List_u32_8`, R1), and the substituted typed body of each function reached.
- **Worklist**: instances found while copying bodies; processed until empty or the depth limit (R21).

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
| `data` | `T[N]` |
| `len` | `usize` |

### `List<T>` (`pub ref struct`, fields private)

| Field | Type |
| --- | --- |
| `data` | `T[]` (the block; its length is the capacity) |
| `len` | `usize` |
| `alloc` | `const ref dyn mem.Allocator` |

### `Map<K, V, N>` (fields private)

| Field | Type |
| --- | --- |
| `entries` | `Entry<K, V>[N]`, in the order stored |
| `live` | `bool[N]` |
| `used` | `usize`, entries written, removed ones included |
| `len` | `usize` |
| `slots` | `u32[S]`, `S` the power of two at or above `2N`; `0` empty, `1` removed, `i + 2` entry `i` |

### `mem.Arena`

| Field | Type |
| --- | --- |
| `space` | `u8[]` |
| `used` | `usize`, public, read-only outside the module |

## State and rules

- A `List`, `Text` or `Map` with a capacity is an ordinary value: `Copy` when its elements are, dropped element by element when they own resources.
- A collection with an allocator is frozen against its allocator from `new` until its last use; `reset` needs the arena unfrozen.
- A `for` over a collection, a slice of it, and a `str` taken from a `Text` freeze the collection until their last use.
