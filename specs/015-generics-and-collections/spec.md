# Feature Specification: Generics and collections

**Feature Branch**: `feat/015-generics-and-collections`

**Created**: 2026-12-15

**Status**: Draft

**Input**: The language part of stage 4 of the roadmap (`specs/roteiro.md`), release v0.4.0, with the language defined by the book in `docs/src/`: Chapters 15 to 18 (`ch15-registry`, `ch16-colecoes`, `ch17-generic-queue`, `ch18-generics`). Backlog items FEAT-020 (generics and interfaces with `extend`, `dyn` and `from`), FEAT-021 (`List`, `Text` and `Map`), FEAT-022 (arenas and `mem.heap`) and FEAT-023 (text to number conversion), with IMP-020 (a performance note for every new feature) and IMP-021 (the compiler keeps to constructs with a direct Grizzly equivalent). The programs `registry` (Chapter 15) and the `wire` queue (Chapter 17) run as the book shows. The proofs of IMP-005, IMP-013 and IMP-014 are not part of this specification.

## Clarifications

### Session 2026-12-15

- Q: How is the standard library of this stage written? → A: `std.list`, `std.text`, `std.map` and `std.mem` are written in Grizzly and embedded in the compiler, as Chapter 17 says `List<T, N>` is declared, with a small set of attributes accepted only in the library for what the language cannot say yet (owner, 2026-12-15).
- Q: Chapter 18 says a list of `Ord` values "can be sorted", and no chapter shows how. → A: Sorting comes in this stage: `xs.sort()` for a `List` whose `T` is `Ord` is added to the `List` table of Chapter 16 first, and implemented here (owner, 2026-12-15).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Write a type or a function once for every type (Priority: P1)

A programmer turns a struct and its methods into a template with a type parameter and a value parameter, and uses it with a primitive type and with a struct of their own, with no cost at run time. This is the `wire` queue of Chapter 17.

**Why this priority**: the standard collections are generic structs, so every other story depends on this one.

**Independent Test**: the `wire` program of Chapter 17 prints the book's output, and the "Não compila" examples of Chapters 17 and 18 about templates are refused with the book's code and line.

**Acceptance Scenarios**:

1. **Given** `pub struct Queue<T, usize N> : Zero` with `push` and `pop` in its body, **When** `Queue<u8, 4>` and `Queue<Reading, 8>` are used in one program, **Then** the generated C has one struct and one set of functions per combination, with the types and the capacity fixed.
2. **Given** `bytes.push("texto")` on a `Queue<u8, 4>`, **When** it is compiled, **Then** `E0205` on the argument.
3. **Given** `T pick<T>(bool use_first, T a, T b)` and `pick(true, 10, 20)`, **When** it is compiled, **Then** `T` is deduced from the arguments; `pick<u32>(...)` writes it explicitly.
4. **Given** `queue.data[at] == value` in a method without `where T: Eq`, **When** the module is compiled, even with no caller, **Then** `E0701` on the `==`.
5. **Given** `pub struct Queue<T, usize N> : Zero where N > 0` and `Queue<u8, 0> empty = {};`, **When** it is compiled, **Then** `E0703` on the type.
6. **Given** `T value = take(queue.data[queue.head]);`, **When** it runs, **Then** `value` owns the element and the position holds the zero value of `T`.
7. **Given** a struct with private fields declared `: Zero`, **When** another module writes `Queue<u8, 4> bytes = {};`, **Then** it compiles; without `: Zero` it is refused.

---

### User Story 2 - Say what a template needs, and give it to a type (Priority: P1)

A programmer declares an interface, says on a struct that it satisfies the interface, or says it with `extend` in the interface's module for a type they did not write, and writes templates that require it. Operators on their own types come from the library's interfaces.

**Why this priority**: interfaces are how a template uses a `T` at all, and `Eq`, `Hash` and `Ord` are what `Map` keys and the queue's `contains` need.

**Independent Test**: the interface examples of Chapter 18 compile and run, and its "Não compila" examples are refused with `E0702`, `E0704` and `E0705` on the book's lines.

**Acceptance Scenarios**:

1. **Given** `interface Sensor` and `struct Thermometer : Sensor` with both functions, **When** `log(&probe)` calls `void log<S: Sensor>(ref S sensor)`, **Then** it runs `Thermometer`'s functions.
2. **Given** `struct Barometer : Sensor` without `read`, **When** it is compiled, **Then** `E0704` on `Sensor` in the declaration, with no caller needed.
3. **Given** `struct Probe : Sensor, Reader` where both require `read`, **When** it is compiled, **Then** `E0705` on the second interface.
4. **Given** `log(&counter)` with a `u32`, **When** it is compiled, **Then** `E0702` on the argument, and no line inside `log` is reported.
5. **Given** `extend u32 : Sensor { ... }` in the module of `Sensor`, **When** `log(&value)` is called with a `u32`, **Then** it compiles; the same `extend` in a third module is refused.
6. **Given** `struct Pair<T> : Show if T: Show`, **When** a `Pair<u32>` appears in `io.println("{p}")`, **Then** it prints through `show`; a `Pair<fs.File>` is still a valid type and is refused only in a `{}`.
7. **Given** `struct Task : Ord` with `less`, **When** `first < second` is compiled, **Then** it calls `less`; `>`, `<=` and `>=` are derived from it, and `==` from `Eq`.
8. **Given** a struct whose fields are all `Eq`, `Hash` or `Copy`, **When** it is used where the interface is required, **Then** it is accepted without a declaration.
9. **Given** `void log(ref dyn Sensor sensor)`, **When** it is called with a `Thermometer` and with another sensor, **Then** the generated C has one `log` that calls through a table of functions.

---

### User Story 3 - Keep a variable number of values with a limit in the type (Priority: P1)

A programmer keeps values in a `List<T, N>`, text in a `Text<N>` and pairs in a `Map<K, V, N>`, declared and zeroed like an array, with every overflow of the capacity returned as an error and every missing value returned as an optional. This is the `registry` of Chapter 15.

**Why this priority**: it is the stage's first program, and the form the book recommends for most programs.

**Independent Test**: every version of the `registry` of Chapter 15 prints the book's output for the book's input, both with capacity 32 and with capacity 4, and the `List`, `Text` and `Map` examples of Chapter 16 compile, run and are refused as the book says.

**Acceptance Scenarios**:

1. **Given** `tools.push(tool);` with its result ignored, **When** it is compiled, **Then** `E0210` on the call, as in Chapter 11, reported with any error of the rules of ownership in the same program.
2. **Given** an `Entry` with a `str` name taken from `buffer`, pushed into the list inside the loop that rewrites `buffer`, **When** it is compiled, **Then** `E0501` on `&buffer`, with the note that `tools` holds a reference to it.
3. **Given** a `List<Entry, 4>` and five tools, **When** the program runs, **Then** the fifth push returns `list.Error`, the program prints the book's message and the four kept entries are intact.
4. **Given** `xs[2]` on a list with two elements and capacity four, **When** it runs, **Then** trap `bounds`.
5. **Given** a list passed where `const Entry[]` is expected, **When** `find` runs, **Then** the slice covers the elements the list has at that moment.
6. **Given** `for (x in xs)` with `xs.push` inside it, **When** it is compiled, **Then** `E0501` on the `push`; iterating with `rev 0..xs.len()` and `xs.remove(i)` compiles.
7. **Given** `Text<8> unit = "embalagem";`, **When** it is compiled, **Then** `E0211` on the literal; `Text<auto>` and `List<u32, auto>` take the exact size of their initial value.
8. **Given** `tool.name == name` between a `Text<16>` and a `str`, **When** it runs, **Then** the bytes are compared, not the addresses; a `Text` is accepted where a `str` is expected.
9. **Given** a `List<Task, 8>` where `Task : Ord`, **When** `tasks.sort()` runs, **Then** the elements are in the order `less` gives, with no memory taken; on a list whose `T` is not `Ord`, `E0702` at the call.
10. **Given** the `Map<Text<16>, u32, 32>` example of Chapter 16, **When** it runs, **Then** it prints the book's four lines: `get` gives `V?`, `put` replaces an existing key, and `for` walks the pairs in the order they were stored.

---

### User Story 4 - Take memory from an allocator handed in as a value (Priority: P2)

A programmer creates lists, texts and maps without a capacity in the type from an arena over an array, or from `mem.heap` on a computer, and the compiler keeps every collection from living longer than its allocator and from being used after the arena is reset.

**Why this priority**: it covers the data whose size is only known at run time; most programs of the book start with the fixed capacity.

**Independent Test**: the arena and heap examples of Chapters 15, 16 and 18 compile and run, and their "Não compila" examples are refused with `E0504` and `E0501` on the book's lines.

**Acceptance Scenarios**:

1. **Given** `List<u32> numbers = list.new(arena);` returned from the function that owns `space`, **When** it is compiled, **Then** `E0504` on the `return`.
2. **Given** `arena.reset();` followed by `words.len()`, **When** it is compiled, **Then** `E0501` on `arena`, with the notes of the book.
3. **Given** two lists created from the same arena with `list.new(arena)`, **When** both are pushed to, **Then** it compiles: asking an arena for memory counts as reading it.
4. **Given** a loop that resets the arena at the end of each round, **When** it runs many rounds, **Then** it never needs more than the arena's array.
5. **Given** `try ids.reserve(64)`, **When** 64 pushes follow, **Then** none of them asks the arena for memory.
6. **Given** `List<u32> ids = list.new(mem.heap);`, **When** its owner ends, **Then** its memory is returned to the system once, and the memory detectors report no leak.
7. **Given** `squares<A: mem.Allocator>(const ref A alloc, u32 count)`, **When** it is called with an arena and with `mem.heap`, **Then** both run, and the returned list is treated as a reference to the allocator received.

---

### User Story 5 - Say where a returned or stored reference comes from (Priority: P2)

A programmer narrows the origin of a returned reference with `from(param)`, and declares with `from(dest: origin)` that a function stores a reference to one parameter in another, so callers are checked exactly as far as needed.

**Why this priority**: without it, functions that return part of one parameter freeze all the others, and functions that store references in a collection cannot be written.

**Independent Test**: the `from` examples of Chapter 18 compile, run and are refused with `E0501`, `E0506` and `E0508` on the book's lines.

**Acceptance Scenarios**:

1. **Given** `first_word(line, marks)` without `from`, followed by `marks[3] = '.'` while `word` is in use, **When** it is compiled, **Then** `E0501` on `marks`; with `from(text)` on the signature it compiles.
2. **Given** `from(text)` on a function that returns `separators`, **When** it is compiled, **Then** `E0506` on the `return`.
3. **Given** `add(ref List<Item> items, const ref mem.Arena arena, ...)` that pushes an item holding a copy from the arena, **When** it is compiled without `from(items: arena)`, **Then** `E0508` on the pushed value; with it, the caller cannot reset the arena while it uses the list.
4. **Given** a `Queue<str, 4>` holding texts read into a buffer in a loop, **When** it is compiled, **Then** the queue is treated as a reference to the buffer, with no annotation in the template.

---

### User Story 6 - Turn text into a number without silent mistakes (Priority: P2)

A programmer converts text to a number with `T.parse` and `T.parse_base`, and to a `bool` with `bool.parse`, and handles the three ways the conversion can fail.

**Why this priority**: every program that reads a number from a file or a prompt needs it, and it replaces the `parse_number` written by hand in Chapter 11.

**Independent Test**: the conversion examples of Chapter 16 run, and a test per numeric type covers its limits and each variant of `text.ParseError`.

**Acceptance Scenarios**:

1. **Given** `try u32.parse("115200")`, `try i16.parse("-40")`, `try f64.parse("0.75")` and `try u8.parse_base("ff", 16)`, **When** they run, **Then** they give 115200, -40, 0.75 and 255.
2. **Given** `""`, **When** parsed, **Then** `ParseError.Empty`.
3. **Given** `"12abc"`, `"abc"`, `" 12"`, `"+12"` and `"12 "`, **When** parsed, **Then** `ParseError.Invalid`.
4. **Given** `"256"` for a `u8` and `"-1"` for a `u32`, **When** parsed, **Then** `ParseError.Range`.
5. **Given** `bool.parse("true")` and `bool.parse("True")`, **When** they run, **Then** `true` and `ParseError.Invalid`.

### Edge Cases

- A template that is never used is still checked in full (Chapter 17); a template used with a type that does not meet its `where` is refused at the use, with `E0702` or `E0703`.
- A method with its own `where` is absent from instances whose parameters do not meet it: calling it there is `E0702` at the call, and the rest of the type still works.
- The same instance used in several modules is emitted once.
- A template that uses itself with other arguments without end (`Pair<Pair<T>>` growing on every call) is refused with a limit on the depth of instantiation, not by running out of memory.
- `List<T, 0>` and `Text<0>`: allowed by the library unless a `where` refuses them; `Queue<u8, 0>` is refused by the book's `where N > 0`.
- `take` on a place whose type has no zero value (a ranged type without zero): refused, as `{}` is (FR-028 of stage 3).
- A `List` of a type that owns a resource (an `fs.File`): `pop` and `remove` move the element out; the list drops the elements it still holds when it ends.
- `xs[a..b]` with `b > xs.len()`: trap `bounds`, against the length and not the capacity.
- `Text` content is always valid UTF-8: `set` and `append` take a `str`, which already is; `format` writes only valid UTF-8.
- `Map.put` on a key that exists keeps its place in the order of the `for`; `remove` and a later `put` of the same key puts it at the end.
- `f64.parse` of `"1e400"`: `ParseError.Range`; of `"nan"` and `"inf"`: `ParseError.Invalid` (only decimal numbers are accepted).
- `f64.parse` of `"1e-400"`: the nearest value, `0` (only an infinite result is `Range`, R17); a text of any length is read without memory beyond the stack.
- `u32.parse("-0")`: `0`, and `u32.parse("-1")`: `Range` (a negative number is a number, out of the range of the type).
- `mem.heap` when the system has no memory left: `mem.Error`, never a trap.

## Requirements *(mandatory)*

### Functional Requirements

**Generics (FEAT-020)**

- **FR-001**: A struct MAY declare type parameters (`T`) and value parameters (`usize N`) between `<` and `>` after its name; a function MAY declare them before its parentheses. The parameters are in scope in the fields, in every method of the struct, and in `Self`, which stands for the struct with its parameters.
- **FR-002**: A generic struct MUST be used with its arguments written (`Queue<u8, 4>`); the arguments of a generic function MUST be deduced from the call's arguments, or written as `f<u32>(...)` when nothing gives them; a parameter that cannot be deduced and is not written is refused.
- **FR-003**: Each combination of arguments used by the program MUST be emitted as its own C struct and functions, with the types and values fixed, once per program; no generic pointer and no run-time conversion.
- **FR-004**: A template MUST be checked once, at its definition, with no caller: inside it a `T` can only be stored, moved, returned and handed on; any other use (an operator, a method, a copy of a value that may not be `Copy`) MUST be `E0701` unless a `where` or a bound requires the interface that allows it.
- **FR-005**: `where` on a struct or a method MUST accept conditions on value parameters (`N > 0`) and interface bounds (`T: Eq`); a use whose arguments break a condition MUST be `E0703` at the use; a method with its own `where` exists only on the instances that meet it.
- **FR-006**: A value parameter MUST be usable as a constant inside the template, including as an array length (`T[N]`) and in the proofs of the bounds checker.
- **FR-007**: `take(place)` MUST move the value out of a place and leave the zero value of its type there; it is part of the language and valid outside templates.
- **FR-008**: `: Zero` on a struct MUST allow `{}` outside its module even with private fields; without it, `{}` of a struct with private fields outside its module MUST be `E0304`, and a `pub struct` that holds references MUST be declared `pub ref struct` (`E0507`), as Chapter 14 says. Both rules of Chapter 14 were not built in stage 1 and arrive here, where the generic queue and the standard library first need them.
- **FR-009**: A template used with a reference type (`Queue<str, 4>`) MUST be a reference for the rules of Chapter 6, with nothing written in the template.

**Interfaces, `extend`, `dyn` and `from` (FEAT-020)**

- **FR-010**: `interface Name { <signatures with Self> }` MUST declare an interface; signatures without a body are required, and signatures with a body are given to every type that satisfies it.
- **FR-011**: `struct Name : I1, I2` MUST declare that the struct satisfies the interfaces, and its methods MUST provide every required function with the matching signature; a missing or mismatched function MUST be `E0704` on the interface in the declaration; two interfaces that require a function with the same name MUST be `E0705` on the second.
- **FR-012**: `extend Type : Interface { ... }` MUST be accepted only in the module that declares the interface or the type; elsewhere it MUST be refused.
- **FR-013**: `struct Name<T> : I if T: I` MUST make each instance satisfy the interface only when its argument does.
- **FR-014**: A bound `T: I` or `T: I1 + I2` on a parameter MUST allow the interface's functions on `T`; a use with a type that does not satisfy it MUST be `E0702` at the argument, with no line from inside the template.
- **FR-015**: The library interfaces `Eq`, `Ord`, `Hash`, `Show`, `Add`, `Sub`, `Mul`, `Copy` and `Zero` MUST exist with the functions of Chapter 18's table; `==` and `!=` call `eq`, `<`, `<=`, `>` and `>=` are derived from `less`, `+`, `-` and `*` call `add`, `sub` and `mul`, and a `Show` value is accepted in a `{}` of `io.println`, written through an `io.Writer`. `Linear` is part of stage 6.
- **FR-016**: The primitive types MUST satisfy the library interfaces that make sense for them; a struct or an enum MUST satisfy `Eq`, `Hash` and `Copy` without a declaration when all its fields do.
- **FR-017**: `dyn I` MUST be accepted behind a reference (`ref dyn I`, `const ref dyn I`) as a parameter and as an element of a collection of references; a call through it MUST go through one table of functions per type and interface, and the function that takes it MUST be emitted once.
- **FR-018**: `from(a, b)` after the parameters MUST restrict the origin of a returned reference to the named parameters, and `from(p.field)` to where a field of a parameter points; the body MUST be checked against it, with `E0506` on a `return` whose origin is not declared.
- **FR-019**: `from(dest: origin)` MUST declare that after the call `dest` may hold references to `origin`; storing a reference to one parameter in another without it MUST be `E0508` at the stored value; callers MUST be checked with it.
- **FR-020**: Without `from`, the result of a call MUST be treated as a reference to every reference parameter, as today.

**Collections (FEAT-021)**

- **FR-021**: `std.list`, `std.text` and `std.map` MUST provide `List<T, N>`, `Text<N>` and `Map<K, V, N>`, imported by name (`import std.list: List;`), with the module (`list`) imported with them; each is declared and zeroed like an array and is an ordinary value: returned, copied when its elements are `Copy`, and stored in struct fields.
- **FR-022**: `List` MUST provide `push`, `pop`, `insert`, `remove`, `clear`, `len`, `cap`, `xs[i]` and `xs[a..b]` with the return types of Chapter 16; indexes MUST be checked against `len()`, not the capacity; `remove` of a position that does not exist MUST be trap `bounds`.
- **FR-022a**: `xs.sort()` MUST exist on both forms of `List` when `T` is `Ord`, sort the elements in place in the order of `less`, in O(n log n) comparisons, without asking for memory; it is not stable (equal elements may change places), as Chapter 16 will say.
- **FR-023**: A `List` MUST be accepted where a slice of its element type is expected, and `for (x in xs)` MUST walk its elements; both MUST be references for the rules of Chapter 6, so the list is frozen while they are in use.
- **FR-024**: `Text<N>` MUST hold up to `N` bytes of valid UTF-8 and provide `set`, `append`, `format`, `clear`, `len` and `cap` as Chapter 16 says; a literal that does not fit MUST be `E0211`; a `Text` MUST be accepted where a `str` is expected; `==` between texts and `str` MUST compare bytes.
- **FR-025**: `auto` in place of the capacity of a local `Text` or `List` with an initial value MUST give the exact size of that value; `auto` in a struct field or a `pub` item MUST be refused.
- **FR-026**: `Map<K, V, N>` MUST provide `put`, `get`, `has`, `remove`, `len` and `for (entry in m)` with `entry.key` and `entry.value`; the `for` MUST walk the pairs in the order they were stored; lookup MUST not walk the pairs one by one; a key type MUST satisfy `Eq` and `Hash`.
- **FR-027**: Every operation that can lack space MUST return an error of its module (`list.Error`, `text.Error`, `map.Error`), and every lookup that can find nothing MUST return an optional.

**Allocators (FEAT-022)**

- **FR-028**: `std.mem` MUST provide `mem.Arena`, created with `mem.arena(&array)`, with `copy`, `used` and `reset`, and the interface `mem.Allocator` that the arena and `mem.heap` satisfy.
- **FR-029**: `list.new(alloc)`, `text.new(alloc)` and `map.new(alloc)` MUST create the forms without a capacity in the type, which grow by doubling, provide `reserve`, and return `mem.Error` from every operation that may need memory.
- **FR-030**: Asking an allocator for memory (`copy`, `new`, a push that grows) MUST count as reading it, so one arena serves several collections; `reset` MUST require exclusive access.
- **FR-031**: A collection created from an allocator MUST be a reference to that allocator for the rules of Chapter 6 (`E0504` when it would outlive it, `E0501` when the arena is reset while it is still used).
- **FR-032**: `mem.heap` MUST take memory from the system, and a collection created from it MUST return its memory when its owner ends, under the single owner rule; it is available on Linux, macOS and Windows.

**Text to number (FEAT-023)**

- **FR-033**: Every integer and float type, and every integer type with a range (Chapter 12), MUST provide `T.parse(text)`, every integer type and type with a range `T.parse_base(text, base)` with a base from 2 to 36 (a value outside the range is `Range`), and `bool` `bool.parse(text)`, all returning `T!text.ParseError` with the variants `Empty`, `Invalid` and `Range`.
- **FR-034**: The conversion MUST refuse spaces at either end, a `+` sign, a sign on an unsigned type, and any text after the number, as `Invalid`; a number that does not fit MUST be `Range`.

**Performance (IMP-020) and translation readiness (IMP-021)**

- **FR-035**: Every feature of this stage MUST have, before its chapter closes, a performance note in `specs/015-generics-and-collections/performance.md`: the C it becomes, its cost against hand-written C measured with `bench/`, and the checks it adds. A feature whose cost is not understood does not close its chapter.
- **FR-036**: The performance suite MUST gain `registry`, the generic queue, and one program per collection that indexes, grows and looks up, in Grizzly, C, C++, Rust and Go (A1 of `specs/performance-path.md`).
- **FR-037**: The compiler code added in this stage MUST keep to constructs with a direct Grizzly equivalent (ADR-0019, IMP-021), checked in the review of every pull request of the stage.

**The book and the suite**

- **FR-038**: `docs/tools/extract_cases.py` MUST extract Chapters 15 to 18, and every extracted case MUST pass, in Portuguese and in the three translations; the `wire` program runs as a folder case.
- **FR-039**: Every new rule MUST have a case in `tests/etapa-4/pass/` and one in `tests/etapa-4/fail/` (or `trap/`), checking the code and line of an error, never its text.
- **FR-040**: The `registry` and the `wire` queue MUST run as the book shows, line by line, also with the C compiler's memory detectors on.
- **FR-041**: Appendix C and Appendix E (grammar) MUST list what this stage adds; the grammar checker MUST parse every block of Chapters 15 to 18; the editors MUST color the new keywords (`interface`, `extend`, `dyn`, `from`, `take`, `auto`).

### Key Entities

- **Template**: a struct or a function with type and value parameters, its `where` conditions and bounds; an **instance** is the template with its arguments fixed.
- **Interface**: a name, required functions, functions with a body; an **implementation** is the pair (type, interface) declared on the struct, by `extend`, or derived from the fields.
- **Collection**: `List`, `Text`, `Map`, each with a capacity in the type or an allocator.
- **Allocator**: the arena (array, size, mark) and the system heap, behind `mem.Allocator`.
- **Origin annotation**: `from(...)` on a function: the parameters a result may come from, and the references a parameter may receive.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every version of the `registry` in Chapter 15 and of the `wire` queue in Chapter 17 prints the book's output, line by line, for the book's input.
- **SC-002**: Every code block of Chapters 15 to 18 is accepted, refused with the book's code and line, or stops with the book's trap, in all four languages of the book.
- **SC-003**: Every new rule has a passing and a failing case in `tests/etapa-4/`, and the whole suite passes with warnings as errors and with the memory detectors on, on Linux, macOS and Windows.
- **SC-004**: A `List<T, N>` push and index, a generic function and an arena allocation run within 5% of the same code written by hand in C in the performance suite, and the generated C has no generic pointer and no hidden allocation.
- **SC-005**: A `dyn` call costs one table read more than a direct call, and a program with several sensor types has one copy of a function that takes `ref dyn Sensor`.
- **SC-006**: The stage evaluation (`bench/evaluate.py --save v0.4.0`) runs at the end of the stage with the new programs, and each weak point it lists gets a cause and a proposal (ADR-0022).

## Assumptions

- The language is what the book says (ADR-0004). Where the book is silent, the plan picks the narrowest reading and records it in `research.md`; a gap that changes the language goes to the author before the code.
- `Linear` (Chapter 24), iterators and the default methods of an interface shown with them (Chapter 22), and pools are later stages; this stage gives an interface's functions with a body only as far as Chapter 18 needs.
- `io.Writer` comes in this stage only as far as `Show` needs: a value that `show` writes to with `print`, in the format of `io.println`.
- `mem.heap` on the microcontroller targets is refused in stage 8, when those targets arrive.
- The proofs of IMP-005, IMP-013 and IMP-014 are planned on their own; this stage keeps the checks the collections add and measures them.
- The packages of Chapter 13 and `wire` as a library (Chapter 33) are later stages; here `wire` is a folder with two modules.
