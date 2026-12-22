# Feature Specification: References to one value, and a faster Map

**Feature Branch**: `feat/021-references-to-values`

**Created**: 2026-12-20

**Status**: Approved

**Input**: The fourth of the plans of stage 5 of the roadmap (`specs/roteiro.md`), release v0.5.0, in the order the owner chose on 2026-12-20. The items are:

- **FEAT-089**: references to one value as results, locals and optionals (`ref? T`). The owner decided it on 2026-12-20, and it comes before stage 6, whose chapters use it.
- **IMP-052**: `Map.remove` without rebuilding the table, one hash per `put`, and a one-step hash for integers.

The book in `docs/src/` stays the source of truth (ADR-0004): Chapters 6, 10, 16 and 24 and Appendix E change first.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| A slice, a `const ref` parameter and a `ref` parameter are all references; a reference never outlives its origin, and the origin does not change while it is in use | Ch. 6 | Holds for slices and parameters, which are the only references a program can write besides `ref dyn` |
| A function that returns a reference has as origin the references and borrows it received; `from(...)` narrows it | Ch. 6, 18 | Only for slices and `dyn` |
| An optional whose type is a reference costs one pointer: the null address is `none` | Ch. 10 | Holds for `str?` and slices |
| `Map.get` returns `V?` | Ch. 16 | It asks `V: Copy`, so a value that is not copied cannot be reached in a map |
| `Tasks[id]` is a place that can be read, changed and lent with `&` | Ch. 24 | Pools come with stage 6 |
| `map_lookup` of the evaluation | `bench/results/v0.4.0-evaluation.md` | 1.79 times C; `remove` is the main cause (IMP-052) |

Not in this plan:

- References as struct fields stay slices and `dyn`, as the item says.
- The pools' `find` and `edit` are written in Chapter 24 now and built with the pools in stage 6.

## The rules

The item asks for the rules of a returned, a local and an optional reference to be written as a numbered list before any code. These are the rules. Chapter 6 gets them in the book's words, and each one has its `pass/` and `fail/` cases.

1. **Where a reference to one value is written.** `const ref T` and `ref T` may be the result of a function and the type of a local variable. `const ref? T` and `ref? T` are the same with `none` allowed: the `?` comes right after `ref`, because `const ref T?` already means a reference to an optional. Parameters keep the forms they have. An array or list element, a module constant, a generic argument, a parameter of the `?` form, and the `T` of `T!E` or of `T?` may not be a reference to one value (`E0201`); a struct field keeps the `E0103` of a reference field that is not `dyn`.
2. **The origin of a returned reference.** It follows the rule for slices in Chapter 6: the origin is every reference and borrow parameter, and `from(...)` (Chapter 18) narrows it. A returned reference to a local, to a value parameter, or to a temporary is `E0504`.
3. **`&` marks a write, as in arguments.** `return place;` returns a `const ref T`. `return &place;` returns a `ref T`, and the place must be changeable through the function's parameters (`E0505` through a `const ref`). `const ref T r = place;` and `ref T r = &place;` bind a local. A `ref` result or local made without `&` is `E0502`, as an argument is.
4. **A local reference is bound once.** It names the place for its whole life. `r = v;` writes `v` into the place, as `p = v;` does for a `ref` parameter. Reading `r` or `r.field` reads the place. A `const ref` local cannot be written through (`E0505`), and it is never bound again.
5. **The origin of a local reference.** It is the place it was bound to, or the origin of the call that gave it. The rules of Chapter 6 hold unchanged, and the place lends itself until the reference's last use:
   - A `const ref` freezes the origin: it can be read, not changed (`E0501`).
   - A `ref` locks the origin: nobody else reads or changes it (`E0501`).
   - A reference that would outlive its origin is `E0504`, for example when it is declared in an outer block and bound to a variable of an inner one.
6. **Nothing is moved out through a reference.** `T x = r;` copies when `T` is copied (Chapter 6) and is `E0503` otherwise, as for a `ref` parameter. A `take(r)` through a `ref` is allowed, as for a `ref` parameter.
7. **An optional reference** is bound in three ways:
   - By `is some r`, where `r` is the reference without `?`.
   - By `else`, as in `const ref V v = m.find(k) else { return; }`.
   - As a declared local of the `?` type, read through `is some`, `switch` or `else`, as any optional (Chapter 10).
   It costs one pointer, and `none` is the null address.
8. **Calls lend as arguments do.** A call that gives a reference keeps its origin lent for as long as the result is in use. `m.edit(k)` locks `m`, so a second `m.edit(j)`, a `put` or a `remove` while the first result is in use is `E0501`. That is the rule that keeps a reference from pointing into memory that a growing or shrinking collection has given back.
9. **No new operator.** A reference reads and writes as the place it names, and the C is a pointer. The development build keeps every check of Chapter 4 on the place.

## Clarifications

### Session 2026-12-20

- Q: Which items are in this plan? → A (owner, 2026-12-20): FEAT-089 and IMP-052, after plan 3 and before the plan of integration tests and fuzzing.
- Q: What are the names of the map's two lookups that do not copy? → A (owner, 2026-12-20): `find(k)`, which gives `const ref? V`, and `edit(k)`, which gives `ref? V`. `get` keeps copying and keeps `V: Copy`. Pools get the same pair in Chapter 24.
- Q: Can a local reference be bound again? → A (owner, 2026-12-20): no (rule 4). `r = v` writes through it, as for a `ref` parameter, so the form has one meaning and the checker follows one origin per reference.
- Q: Where may a reference to one value be written? → A (owner, 2026-12-20): results and locals only, with or without `?` (rule 1). Not parameters of the `?` form, fields, elements, `T!E` or generic arguments. Each can be added later with a decision of its own.
- Q: Does `List` gain methods like `find`/`edit`? → A (owner, 2026-12-20): no. `ref T r = &xs[i];` and `const ref T r = xs[i];` already name an element with the check of Chapter 4, and the list is locked or frozen while `r` is in use.
- Q: Are the pools' `find` and `edit` built now? → A (owner, 2026-12-20): no. Chapter 24 writes them now, and stage 6 builds them with the pools.
- Q: How does `Map.remove` keep the order without building the table again (IMP-052)? → A (owner, 2026-12-20):
  - `remove` takes the key's slot out by backward-shift deletion, which hashes only the keys of its cluster.
  - It renumbers the slots that pointed after the removed pair, with one pass and no hash.
  - `put` hashes once.
  - The hash of an integer key is one multiply-and-shift mix instead of FNV byte by byte.
  - No check is dropped. The target is `map_lookup` at most 1.25 times C.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Reach a value in a map without copying it (Priority: P1)

A program keeps a `Map<Text<16>, Stats, 32>`, where `Stats` holds a list that is not copied. It reads one entry with `find` and changes one with `edit`, and the compiler stops any change to the map while either reference is in use.

**Why this priority**: today such a value cannot be reached at all, and stage 6's chapters use the form.

**Independent Test**: the book's new examples of Chapter 16 run as cases, and the adversarial cases fail with their codes.

**Acceptance Scenarios**:

1. **Given** a map with a key, **When** `if (m.edit("read") is some s) { s.calls += 1; }` runs, **Then** the map holds the new count.
2. **Given** `const ref? Stats s = m.find("read");` used after `m.put(...)`, **Then** `E0501` at the `put`.
3. **Given** two `m.edit` results in use at the same time, **Then** `E0501` at the second.

### User Story 2 - Return and hold a reference to one value (Priority: P1)

A function returns `const ref T` or `ref T` into a parameter, and a caller holds it in a local and works through it.

**Independent Test**: the rules of the list above, each with a `pass/` and a `fail/` case.

**Acceptance Scenarios**:

1. **Given** `ref Sensor busiest(ref Sensor[] all)` returning `&all[i]`, **When** the caller writes `busiest(&sensors).count = 0;`, **Then** the sensor in the array changes.
2. **Given** a function returning a reference to its local, **Then** `E0504`.
3. **Given** `ref T r = &a;` and then a read of `a` before `r`'s last use, **Then** `E0501`.

### User Story 3 - A faster `Map` (Priority: P2)

`map_lookup` runs with `remove` in its rounds, and a program's results do not change.

**Independent Test**: `bench/run.py --only map_lookup` against `dev`, and the suite unchanged.

### Edge Cases

These are the adversarial cases of the item. They run under the sanitizers, and each is a `fail/` case with its code, or a `pass/` case that the sanitizers watch:

- A reference into a map, then `put` that grows the block.
- A reference into an arena list, then `arena.reset()`.
- A reference into an optional's value, then `none` written to the optional.
- A reference into an enum's variant data, then another variant written.
- A reference bound in an inner block and used after it.
- A `ref` taken from a `const ref` parameter.
- A reference returned through two calls.
- A reference held across a `defer`, a `break` and a `try`.
- Two `edit`s of the same map.
- A reference into an element of a list, then `remove` of an element before it.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The book changes first: Chapters 6, 10, 16 and 24 and Appendix E, with their translations.
- **FR-002**: The compiler accepts the forms of rule 1 and refuses the others with `E0201`.
- **FR-003**: Each rule of the list has a `pass/` and a `fail/` case, and every case of the Edge Cases list runs, with the sanitizers on Linux and macOS.
- **FR-004**: `std.map` gains `find` and `edit` on both forms of `Map`. `get` does not change.
- **FR-005**: A reference result or local is a C pointer, and `const ref? T` and `ref? T` are a pointer that may be null.
- **FR-006**: `Map.remove` keeps the order of the pairs without hashing every key, `put` hashes once, and an integer key is hashed in one step. Every existing case passes.
- **FR-007**: Generics: a template may return `const ref T` of its parameter. The template is checked once, as Chapter 17 says.
- **FR-008**: The tools of plan 3 handle the new forms:
  - The language server.
  - `grizzly doc --list`.
  - `fmt`.
  - The Tree-sitter grammar.
  - The debugger, which shows a reference as the value it names.
- **FR-009**: The compiler stays one crate in stable Rust with no `unsafe` and no third-party dependencies (ADR-0002).

### Key Entities

- **Reference type**: the type named, whether it writes, and whether it may be `none`.
- **Origin**: the places or parameters a reference may point into, as for slices.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every rule of the list has a `pass/` and a `fail/` case, and every Edge Case runs. The sanitizers report nothing.
- **SC-002**: `map_lookup` is at most 1.25 times C on the session's Linux machine, from 1.79 in the v0.4.0 evaluation.
- **SC-003**: The suite, the book's programs and the other `bench/` programs are unchanged against `dev`.
- **SC-004**: The Tree-sitter grammar and Appendix E parse every block of the book, including the new ones.

## Assumptions

- The borrow phase already follows origins for slices and parameters. A reference to one value joins those as one more kind of reference and does not need a new analysis.
- The integer hash may change the order of the slots, but not the order of a `for` over a map, which is the order the pairs were stored in.
