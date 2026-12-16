# Research: Generics and collections

Decisions for `plan.md`. Each one says what was chosen, why, and what else was considered. Where the book is silent, the narrowest reading is taken; the items marked **Book gap** go to the author at plan approval.

## R1. Templates are checked once, on their own, and instantiated in rounds

**Decision**: a type parameter is a new type, `Ty::Param(template, index)`, and a value parameter a named constant of its declared type. `sigs` records each generic struct or function as a template and makes two kinds of instance, keyed by (template, arguments):

- the **abstract instance**, one per template, whose arguments are the parameters themselves (`Ty::Param`, and an unknown value for a value parameter). `check` and `borrow` run on it with their errors reported, so a template is checked once, in its own file, even when nothing uses it. It is never emitted;
- a **concrete instance**, one per set of arguments the program uses. Its signature is resolved with the arguments bound, and its body is checked again with the arguments known, which gives the typed tree `emit` writes, with the value parameters as constants for `bounds`. An error the template already shows is reported once; an error only the instance shows, as a length that does not fit or a `take` of a type with no zero, is reported in the template's file with a note naming the instance (`in the instance `S<4>``). `borrow` does not run on it: the template was checked on its own. In the abstract instance, `T[N]` and `T[M]` are different types, and a length that is any other expression over the parameters waits for the instances.

An instance whose arguments still name the parameters of another template, as `Box<T>` inside `open_box<T>`, is checked like a concrete one and never emitted.

The instances are found in rounds, in the driver. Each round builds the signatures with the instances known so far and checks every body. A use of an instance that does not exist yet is recorded; the next round makes it. The rounds end when one finds nothing new. A program whose instances keep making new ones (`grow<T>` calling `grow<Node<T>>`) stops after 64 rounds with `E0707` at the use that went past the limit (R21). The same instance used by several modules is one instance, emitted once.

**Rationale**: Chapter 17 requires the error in the template's own file, even with no caller (`E0701` on `contains`); checking only the instances would report errors inside the template at the user's call, as C++ does, which the book names as what Grizzly avoids. Checking each concrete instance's body again, instead of substituting a copy of the abstract typed tree, reuses `check` as it is: a body typed with `T = u8` is an ordinary body, and the C it gives has nothing generic. Rounds keep `sigs` immutable while bodies are checked, as ADR-0001 requires.

**Alternatives**: a separate `inst` phase that substitutes the arguments in a copy of the abstract typed tree (the first draft of this plan: a second walk over every node kind, for the same result); checking only the instances (C++ templates; the wrong place for errors); one C function over `void *` with sizes passed at run time (a generic pointer and a cost the book says there is not); C11 `_Generic` and macros (no type for the value parameters, and debuggers lose the `#line`).

## R2. What a template may do with a `T`

**Decision**: inside a template, a value of type `T` can be stored, moved, returned, handed on, taken with `take`, and given to the functions of the interfaces `T` is bound by (with `T: I` on the parameter, `where T: I` on the struct or the method). Anything else is `E0701` at the operation. `T` is treated as the most restricted type: moved, not copied, unless bound by `Copy`; dropped where its owner ends, so an instance with a resource drops it and an instance with `u8` emits nothing. A method with its own `where` is checked with its bounds added, and exists only in the instances that meet them; a call on an instance that does not is `E0702` at the call.

**Rationale**: Chapter 18, "Dentro de um molde, um `T` só pode ser guardado e entregue", and the exercise of Chapter 17 that asks for `peek` with `T: Copy`.

**Alternatives**: allowing `==` on `T` and checking at the use (C++ again).

## R3. Value parameters and `where` on them

**Decision**: value parameters are integers or `bool` (the book shows only `usize N`). Inside the template they are constants: usable in array lengths (`T[N]`), in expressions, and in the intervals of `bounds`, where `N` is known to be at least what the `where` conditions say. Array lengths in a template may be constant expressions over the parameters (`N * 2`), evaluated at instantiation; a length that overflows or is negative is `E0703`. A `where` condition over value parameters is evaluated with the constant evaluator of `sigs` at every use of the type or call, `E0703` when false.

**Rationale**: `Queue<T, usize N> where N > 0` (Chapter 18); the fixed `Map` needs a table larger than `N` (R12).

**Alternatives**: no expressions in lengths (the map's table would need a second parameter the book does not show).

## R4. Deduction

**Decision**: the arguments of a generic function are deduced by unifying the parameter types with the argument types, left to right, with no widening during deduction: `pick(true, 10, 20)` takes the type of the literal from the first argument that fixes it, and literals alone default as they do in a declaration without a type (Chapter 4). A parameter that no argument fixes needs `f<...>(...)`, otherwise it is refused with a help to write it. The arguments of a generic struct are always written; `auto` in a capacity is R13. The arguments that have a type of their own are unified first, then the type the call's value is expected to have (`u16 z = zero_of();`), then the literals. Inside the parameters, an instance of a template is unified argument by argument (`open_box<T>(Box<T> b)` with a `Box<u8>`). A value parameter is not deduced: it is written.

**Rationale**: the smallest rule that runs every example of Chapters 17 and 18; the expected type makes a call whose arguments are all literals take the declared type, as a literal does.

**Alternatives**: deducing value parameters from array lengths (not shown by the book).

## R5. Interfaces and implementations

**Decision**: `sigs` collects `InterfaceInfo` (required signatures with `Self`, functions with a body) and an implementation table keyed by (type, interface). An implementation comes from `struct Name : I` (its methods), from `extend Type : I { ... }` (accepted only in the module of the interface or of the type, otherwise refused — **Book gap**: the book says a third module "não pode" and Appendix C has no code for it; the owner approved a new `E0706`, added to Chapter 18 and Appendix C), from `Name<T> : I if T: I` (conditional), or is derived (R6). `E0704` when a required function is missing or its signature differs, at the interface in the declaration; `E0705` when two interfaces of one type require the same name, at the second. A type implements an interface once: a second implementation anywhere is refused.

**Rationale**: Chapter 18's two places to declare, so "basta olhar dois arquivos".

**Alternatives**: structural satisfaction (Go), which the book rejects by name.

## R6. Library interfaces and operators

**Decision**: a built-in module, `core`, visible everywhere without an import, declares `Eq`, `Ord`, `Hash`, `Show`, `Add`, `Sub`, `Mul`, `Copy` and `Zero` with the signatures of Chapter 18's table. The primitive types implement what makes sense (integers and floats: `Eq`, `Ord`, `Add`, `Sub`, `Mul`, `Copy`, `Zero`, `Show`, and integers `Hash`; `bool`: `Eq`, `Hash`, `Copy`, `Zero`, `Show`; `str` and `Text`: `Eq`, `Ord`, `Hash`, `Show`). A struct or an enum gets `Eq`, `Hash` and `Copy` when all its fields do, with no declaration, as today's `==` on structs (Chapter 8). An operator on a non-primitive operand is a call: `a == b` is `eq(&a, &b)`, `a != b` is its negation, `a < b` is `less(&a, &b)`, `a > b` is `less(&b, &a)`, `<=` and `>=` their negations, and `+`, `-`, `*` call `add`, `sub`, `mul`. On primitives the operators stay as they are, with their checks.

**Rationale**: Chapter 18, "`a < b` é uma chamada a `a.less(b)`"; deriving the four ordering operators from one function is what the table says (`less` enables `<`, `<=`, `>`, `>=`).

**Alternatives**: one function per operator (more for the user to write; the book shows one).

## R7. `Show` and `io.Writer`

**Decision**: `io.Writer` is a built-in type of `std.io` with one method, `print`, which takes the format of `io.println` and writes to where the writer points: standard output, standard error or a `Text` (for `Text.format`). In a `{}` of `io.println`, a value whose type implements `Show` is written by calling its `show` with the current writer. `Text` and `str` are written as text; collections are not `Show` (the book never prints one).

**Rationale**: `Show` is the only place the book uses `io.Writer`; this is the least that runs `Pair<T> : Show if T: Show`.

**Alternatives**: a general writer interface with buffering (the book has none).

## R8. `dyn`

**Decision**: `dyn I` is a type only behind a reference (`ref dyn I`, `const ref dyn I`) or as the element of a collection of such references. Its C form is a pair of pointers: the value and a constant table of the functions of `I` for the value's type, one table per (type, interface) used, emitted once. A `ref T` converts to `ref dyn I` where `T` implements `I`, at the call, with no writing. A call through it is an indirect call; the function that takes it is emitted once. Interface functions with a body are reached through the table too. `Copy`, `Zero` and `Eq` as `dyn` are refused (they have no table or compare two values of the same type).

**Rationale**: Chapter 18's table: one copy, one table read per call, mixed types in one collection.

**Alternatives**: a tag and a `switch` over all known types (closed world; breaks separate modules).

## R9. The standard library is written in Grizzly

**Decision** (owner, 2026-12-15): `std.list`, `std.text`, `std.map` and `std.mem` are `.grz` files in `src/std/`, embedded in the compiler with `include_str!` and loaded by `modules` when imported, like a module of the program. `List<T, N>` is the generic struct the book describes (`T[N] data; usize len;`). The compiler adds only what the language cannot say yet, behind attributes accepted in `src/std/` alone (`E0217` elsewhere):

- `@sequence(data, len)` on a struct: indexing `xs[i]` and `xs[a..b]` checked against `len`, `for (x in xs)`, and the conversion to `const T[]` and `T[]` over `data[0..len]`, all as references to the collection (Chapter 6);
- `@text` on `Text<N>` and `Text`: the conversion to `str` and `==` with a `str`, `E0211` on a literal that does not fit, `format` through `io.Writer`;
- three functions of `mem` for raw memory, `mem.carve` (a `T[]` of `count` elements from a byte array, aligned), `mem.system_alloc` and `mem.system_free` (the C `malloc` and `free`, returning `none` on failure), and `@release` on a struct, a cleanup the compiler calls when the owner ends, until `Drop` arrives in stage 6.

**Rationale**: the roadmap says the standard library is written in Grizzly from stage 3 on, Chapter 17 says `List<T, N>` "é declarada" as the queue, and the stage 10 translation of the compiler needs the library in Grizzly anyway. Every attribute is a fact the language will say in its own words later (`Index` and iterators in Chapter 22, `Drop` in Chapter 24, `unsafe` in Chapter 30).

**Alternatives**: collections as types built into the compiler and emitted in C (faster to start; two implementations of every rule, and the library would be rewritten for stage 10).

## R10. Two forms with one name

**Decision**: a template name may have two declarations that differ in their number of parameters, only in `src/std/`: `List<T, N>` and `List<T>`, `Text<N>` and `Text`, `Map<K, V, N>` and `Map<K, V>`. The written arguments pick the form.

**Rationale**: Chapter 16 uses one name for both forms; a user program never needs it.

**Alternatives**: one template with an optional capacity (the two forms have different fields and different rules of Chapter 6).

**Changed in M5**: inside the compiler the second declaration is named with its number of parameters (`List#1`, `Text#0`), which the program never sees; a type written with `k` arguments finds the form with `k` parameters, and the C names of the second form carry `_f<k>` (`grz_list_List_f1_u32`).

## R11. Collections with an allocator

**Decision**: `mem.Allocator` is an interface with `allocate`, `grow` and `free` over byte blocks. `mem.Arena` (array, size, mark) and `mem.Heap` (no fields; `mem.heap` is its one constant) implement it. A collection without a capacity is a `pub ref struct` that holds a `const ref dyn mem.Allocator`, so it is a reference to the allocator for every rule of Chapter 6 (`E0504`, `E0501` after `reset`) with no new rule. Asking for memory takes the allocator as `const ref` (it counts as reading, Chapter 16); `reset` takes `ref Self`. Growing doubles the block from 4 elements; `reserve(n)` grows once to at least `n`. A collection from `mem.heap` is released by `@release` when its owner ends; on an arena, `free` does nothing.

**Rationale**: the book's own rule ("pedir memória conta como leitura") becomes a signature, and Chapter 18's `squares<A: mem.Allocator>` works as written.

**Alternatives**: the allocator as a type parameter of the collection (`List<T, A>`, which the book does not write); a hidden global heap (the book forbids hidden allocation).

**Changed in M5**: what the language cannot say yet is given to `src/std/` alone, beside the attributes of R9:

- `@cell` on a field: the functions of the struct's module change it also through a `const ref`, and every other module only reads it (`E0505`). It is the mark of the arena, `arena.used`, which asking for memory moves while the arena is only read.
- `@release(f)` on a struct: the struct is a resource, and `f` runs when its owner ends.
- The raw memory, as functions of `mem` that only the library calls (any other module gets `E0101`): `mem.pad` (the bytes to an aligned address), `mem.renew` and `mem.discard` (a typed block from a `const ref dyn Allocator`, with the size and alignment of the element type, written by the compiler), `mem.drop_each` (the elements that own a resource give it back; others are not touched, since an arena may have handed their memory to someone else after a `reset`), and `mem.system_alloc`, `mem.system_grow` and `mem.system_free` over `malloc`, `realloc` and `free`. They replace the `mem.carve` of R9.
- `{}` of a slice, the empty block of a new collection.

A field may be a `ref dyn I` or `const ref dyn I`, in any program: it is how a collection holds its allocator, and the struct that holds it is a reference to its value for every rule of Chapter 6. The allocator interface works on blocks of bytes: `allocate(size, align)`, `grow(ref u8[] block, size, align)` and `free(ref u8[] block)`, all taking the allocator as `const ref`; on an arena `grow` takes a new piece and copies, as Chapter 16 says the old blocks stay behind until `reset`. The new places of a block are zero only when the element type owns a resource. `reserve(n)` makes room for `n` elements after the ones already there, as Chapter 16's "os próximos 64 `push`" reads. A collection whose elements own resources reads its block when it ends, so `reset` while it is alive is `E0501`.

After the review of M5:

- A view of the block a collection owns (a struct with `@release`) borrows the collection, so growing, which frees the block, waits until the view is no longer used.
- A call through a `ref dyn` kept in a place lends that place as `Self`; a copy of a value holding a `ref dyn` that changes, or holding a `@cell` field (an arena), reborrows the original for writing. Two arenas over the same bytes, or two writers through one `ref dyn`, are never used in turns.
- The functions of `mem.heap` are called only by the library (`E0302` elsewhere): a block of the heap is never seen by a program, which could keep a copy of it after `free` or give `free` memory the heap never gave. An allocator the program writes builds on an arena or on its own array.
- The library trusts the blocks of its own allocators: each table of `mem.Allocator` carries `grz_std`. With an allocator of the program, a collection asks only for new blocks with `allocate`, copies its elements itself and gives the old block to `free`; a block shorter than asked or not aligned is a trap `panic`, and so is a collection whose elements own resources, since such an allocator could give one block to two collections and a resource would be given back twice.
- A value that holds a collection of resources (a struct field, an array, an optional, a variant) also reads the arena when it ends.
- The `where` of the methods of an instance is told again once every struct has its fields: `Map<u32, Holder, 4>` with `struct Holder { fs.File f; }` has no `get`, which needs `V: Copy`.

**Changed in M7**: three more functions of `mem` move the elements of a list as a block, written by `emit` with `memmove` and `memset`: `mem.slide_down` (each element one place down, the last place left zero), `mem.slide_up` (each element one place up, the first place left zero) and `mem.clear_each` (each element dropped if it owns a resource, then zero). `List.insert`, `remove` and `clear` use them instead of moving one element at a time, which made `list_ops` of the performance suite three times slower than C. `mem.drop_each` now leaves zero in each element it gives back, so an element is never dropped twice.

## R12. `Map`

**Decision**: `Map<K, V, N>` keeps the pairs in an array of `N` entries in the order they were stored, and a table of `2N` slots (rounded up to a power of two) of entry positions, with linear probing over `hash`. `remove` marks the entry and leaves a tombstone in the table; `put` compacts the entries when it needs the space, keeping their order. A key type must implement `Eq` and `Hash`. Hashing for integers, `bool`, `str`, `Text` and derived structs is FNV-1a over the bytes of the value (fields one by one, never padding).

**Changed in M3**: the table has exactly `2N` slots, and `remove` moves the later entries down and builds the table again instead of leaving a tombstone. The order of the `for` is the same, a lookup never walks past removed keys, and the library needs neither a compaction step in `put` nor a flag per entry; `remove` costs `O(N)`, which a map of fixed capacity bounds. The form with an allocator (M5) may return to tombstones if growing makes the rebuild matter.

**Rationale**: lookup without walking the pairs, `for` in insertion order (Chapter 16), no hidden memory.

**Alternatives**: an ordered tree (needs `Ord` on the key, which the book does not ask); a hash with random order (the book promises the same order on every run).

## R13. `auto`

**Decision**: `auto` in place of a capacity is accepted in a local declaration with an initial value only; the capacity becomes the length of the literal (bytes for `Text`, elements for `List`). In a struct field or a `pub` item it is refused with `E0216`, the code Appendix C already gives it (Chapter 22 explains the rule; this stage only enforces it).

## R14. `take`

**Decision**: `take(place)` is a built-in function: it moves the value out of a place that can be assigned and writes the zero value of its type there. It is refused for a type without a zero value (a ranged type without zero), like `{}`.

## R15. `: Zero` and private fields

**Decision**: `{}` of a struct with a private field is refused outside its module with `E0304` unless the struct declares `: Zero`; with it, the zero value is allowed anywhere. `Zero` is a marker interface with no function; declaring it on a struct whose fields have no zero value is `E0704`. With it comes the other rule of Chapter 14 that the compiler does not enforce yet: a `pub struct` that holds references must be declared `pub ref struct` (`E0507`); a generic struct whose fields hold references only through a type parameter needs no mark (Chapter 18, "Generics e referências").

**Rationale**: Chapter 14 and Chapter 17 ("É o `: Zero` da declaração que permite isso"). Both rules of Chapter 14 belonged to stage 1 and were not built; the standard library of this stage is the first code that needs them (`pub struct Queue<T, usize N> : Zero`, `pub ref struct List<T>`).

## R16. `from`

**Decision**: `FnInfo` gains the origins of its result (`None`: every reference parameter, today's rule; `Some(list)`: the named parameters, or a field path such as `it.rest`) and a list of stores (`dest: origin`). `borrow` checks the body: a `return` whose value may refer to a parameter not in the list is `E0506`; a value stored into a `ref` parameter (directly or through a method that stores, such as `push` of a collection) that refers to another parameter not declared in a store is `E0508`. At a call, `borrow` makes the result depend on the declared origins only, and after the call makes `dest` depend on `origin` too. The library's own methods declare their stores (`push(ref Self list, T value) from(list: value)`), so a `List<Entry, 32>` that receives an `Entry` holding a `str` from `buffer` is frozen against `buffer` (Chapter 15's `E0501`).

**Rationale**: Chapter 18's four-line table, and the first error of Chapter 15 falls out of the same rule.

**Alternatives**: lifetime names (Rust); the book chooses parameter names on purpose.

**Changed in M6**: `from` is not a keyword, since a type with a range has a function named `from` (Chapter 9); it is read only after the `)` of the parameters, and Appendix E's grammar takes a list, `from(a, b)`, as the table of Chapter 18 shows. The origins are found in the body with one loan per field that refers to something for a struct parameter, so `from(it.rest)` is told apart from `it.sep`. At a call, the declared result and stores apply to a function whose body `borrow` checks; an instance of a template, a call through `dyn` and the builtins keep the cautious rule (the result may come from any reference received, and a place lent for writing keeps the references of the other arguments), which is what "Generics e referências" asks. The library declares `from(arena)` on `arena.copy`, so `add` of Chapter 18 stores nothing of `name`. A store that the cautious rule makes inside a body, as `items.push(item)`, is held to the signature too.

After the review of M6: a destination is found through fields, positions, slices and `&` (`items[0].name`, `&dst`, `&l[0..2]`), and a slice variable passes what is stored on to the variable it lends; what is stored through a slice or a `ref dyn` held by a value parameter is seen by the caller too; a call through a `ref dyn` may store any argument in it, so a function that hands a reference to one says so with `from`; a variable of the function stored where the caller sees it is `E0504`; and `from` is read in `extend` blocks. `from` is not a keyword for the compiler; Appendix E's grammar and the highlighters keep it as a word of the language, and the grammar takes the dotted names the parser reads.

## R17. Text to number

**Decision**: `T.parse`, `T.parse_base` and `bool.parse` are functions of the primitive types, declared in `std.text` and reached through the type name, like `Baud.from` (stage 3). Integers are parsed in Grizzly in `std.text`, with checked arithmetic (`checked` gives `Range`). Floats accept `-?digits(.digits)?([eE][+-]?digits)?` and nothing else, checked in Grizzly; the value is computed by the C library's `strtod` on the checked text (correctly rounded in the C libraries of the three systems), and an infinite result is `Range`. `text.ParseError` is the enum `Empty`, `Invalid`, `Range`. `std.text` is imported by the compiler when a program calls `parse`, so `u32.parse` needs no import, as the book shows.

**Alternatives**: `strtol` and friends (they accept spaces and `+`, which the book refuses); a float parser in Grizzly (correct rounding is a project of its own).

## R18. Sorting

**Decision** (owner, 2026-12-15): sorting comes in this stage. Chapter 16's `List` table gains `xs.sort()`, "Ordena pela ordem de `less`", available when `T` is `Ord`, before any code. It is a method with its own `where T: Ord` (R2), written in Grizzly in `std.list` as a heapsort: in place, O(n log n), no memory asked, so it works the same on a fixed list and on a microcontroller. It is not stable, and the chapter says so; a stable sort would need either memory or O(n²) time.

**Alternatives**: a stable merge sort (needs an allocator, which the fixed list does not have); insertion sort (stable, O(n²)); `sort` on slices (more general, but the book teaches methods on the collection; it can follow later).

## R19. Performance notes (IMP-020)

**Decision**: `performance.md` in this folder gets one section per feature (templates, interfaces, `dyn`, `List`, `Text`, `Map`, arena, heap, `parse`), each with the C it becomes, a measure against hand-written C from `bench/`, and the checks it adds. The new programs of the performance suite (FR-036): `registry`, `generic_queue`, `list_ops` (index, push and remove), `text_build` (append and format), `map_lookup` (put and get), each in Grizzly, C, C++, Rust and Go.

## R20. Translation readiness (IMP-021)

**Decision**: the new compiler code uses structs, enums with data, `Vec`, `HashMap` and `String`, and explicit errors; no trait objects where an enum does, no lifetimes in data structures, no macros of its own. The review of every pull request of the stage checks it, and `docs/architecture/compiler.md` says it.

## R21. Limits

**Decision**: instantiation stops at a depth of 64 nested instances, at the use that went past it; a cycle of templates that grows without end is caught by the same limit. **Book gap**: the book has no code for it; the owner approved a new `E0707` in Appendix C.
