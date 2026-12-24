# Feature Specification: Pools, `Drop` and `Linear`

**Feature Branch**: `levix/project-thread-ohu5wk`

**Created**: 2026-12-24

**Status**: Approved

**Input**: The last of the five plans of stage 6 of the roadmap (`specs/roteiro.md`), release v0.6.0:

- **FEAT-033**: module, growing and struct pools with handles.
- **FEAT-034**: `Drop` and `Linear`.
- **ADJ-002** and **IMP-006**: what the compiler knows about the pools a function changes, `@pure` and `@changes`.
- **BUG-058**, **BUG-059**, **IMP-075** and **IMP-076**: what the plans before this one left for the release.

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first. Chapters 23 and 24 already describe the feature.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| `pool Tasks : Task[16];` and its operations | Ch. 23 and 24 | `E0002` |
| `pool Nodes : Node[] in mem.heap;` | Ch. 24 | `E0002` |
| A pool inside a struct | Ch. 24 | `E0002` |
| `struct Guard : Drop` | Ch. 24 | `E0103`; only types of the library are released |
| `struct Transfer : Linear` | Ch. 18 and 24 | Accepted, and nothing is checked |
| `take` of a resource leaves an empty place, and using it is the trap `empty` | Ch. 18 and 24 | No program type is a resource |
| `@pure` on a `fn` type and on a function of an interface | Ch. 26, App. D | Not in the compiler |
| `ref struct Tree { const Tree[] kids; }` | Ch. 6 | Defect of the compiler (BUG-058) |

Not in this plan:

- `json.Document` (Chapter 24), which comes with `std.json`.
- Pools and tasks, locks and waiting (Chapter 26, stage 7). `@pure` speaks only of pools until then.
- A pool that asks a memory other than `mem.heap`, in a module.

## Clarifications

### Session 2026-12-24 (confirmed by the owner with the approval of the plan)

- Q: May a program change the values of a pool inside `for (id in Tasks.ids())`? → A: yes. Only `add`, `remove` and `clear` are refused there, because only they change which handles exist (rule 12).
- Q: What happens to the values still in a module pool when the program ends? → A: when `main` ends, their `drop` runs, as for a variable of `main`. A trap runs none (rule 20).
- Q: Where can a `Linear` value be kept? → A: in a variable, a parameter, a result and a field of another `Linear` type. A list, a map, a pool, an array and an optional refuse it in this release, because the compiler could not prove that each one is consumed (rule 27).

### Decided before

- ADJ-002 (owner, 2026-12-20): a call through a stored `fn` or a `dyn` may change any pool, unless its type says `@pure` or `@changes(Jobs, Stats)`.

## The rules

### Module pools

1. `pool Name : T[N];`, outside functions, declares the pool, the handle `Name.Id` and the error `Name.Error`, with `Full`. `N` is a constant from 1 to 65,536. `pub pool` is seen by other modules.
2. `add(value)` gives `Name.Id!Name.Error`. `Name[id]` is a place, to read, change and lend. A handle whose value left is the trap `handle`, at the line of the program.
3. `has(id)`, `find(id)`, `edit(id)`, `remove(id)`, `ids()`, `len()`, `cap()` and `clear()` are the ones of the table of Chapter 24. `ids()` follows the order of the places.
4. A `Name.Id` is copied, compared with `==` and used as a key. It has no arithmetic, is not made from a number, and has no zero: `E0212`. The zeros that `take` leaves are of no value. Its optional takes no more memory than itself, with zeros for `none`. A handle of another pool is `E0205`.
5. A handle never points to a value that is not the one it came with. A place whose number of uses ends is retired.
6. A value kept in a module pool holds only references that last the whole program: `E0504`.
7. `Name[id]` has no check when the program never removes from the pool, when `id` comes from `ids()` in its loop, and when `has(id)` was just asked and nothing left the pool since.

### Growing pools

8. `pool Name : T[] in mem.heap;` grows. `add` fails only without memory. The handles are still good after it grows. On a board with no system it is refused.

### Pools in a struct

9. A `pool` inside a struct is one per value, with a fixed capacity or growing, and the allocator is a constant or a field of the struct, `const ref dyn mem.Allocator`. Outside, the handle is `Document.Nodes.Id`. A struct with parameters has no pool.
10. A handle has 16 bytes and the number of the pool it came from. With another value of the struct it is the trap `handle`.
11. A struct with a pool is moved, never copied.

### Pools and references

12. A pool counts as a variable. While a reference into it is in use, no other path changes it: `E0501`. In `for (id in Name.ids())`, `Name[id]` and `edit` may change values. `add`, `remove` and `clear` are `E0501`.
13. The compiler notes, for each function, the pools it changes, also by the functions it calls and by the `drop` it runs. A call to it counts as the change, and `E0501` names the function and the pool. `grizzly doc` and the editor show `changes Tasks`.
14. A call through a `fn` that is stored or a `dyn` counts as a change to every pool. `@pure` promises none, and `@changes(A, B)` only these. A function that does not keep the promise is refused where it is stored or written: `E0205` for the `fn`, `E0704` for the interface.
15. A module says which pools its public functions change, and a change to that builds again only who depends on it.

### `Drop`

16. A type that declares `Drop` has `void drop(ref Self x)`, and is a resource: moved, never copied.
17. `drop` runs once, when the value ends: at the end of its block by any way out, when the variable gets another value, when it leaves a collection or a pool and nobody keeps it, and when the collection ends. The order is the reverse of the declarations, together with `defer`. The fields end after the `drop` of the struct, in reverse order.
18. A value that moved does not end where it was. A field is not moved out of a type with `Drop`: `take` does it, and without it the move is refused.
19. `drop` is not called by the program. It returns nothing, and has no other parameter.
20. When `main` ends, also with an error, the values still in module pools end, the pools in the reverse order of their declaration, and those of a module before the ones of the modules it imports. A trap runs no `drop`.
21. `take` leaves an empty place. Nothing runs for it, and using it is the trap `empty`. So is a place that no value was put in: an element or a field that a `{}` or a value left out. Each value of a type with `Drop` has a byte that says so; the check before a use is only made in a program that leaves such a place.

### `Linear`

22. A type that declares `Linear` is moved, never copied, and has to be given, by value, to a function of the type itself, on every path. Any other end is `E0510`: a block that ends, `return`, `try`, `break` and `continue`, another value put in its place, and `_ =`.
23. Inside a function of the type that takes it by value, the value may end.
24. Giving it to another function, or returning it, passes the duty on.
25. A path that ends in a trap, `panic` or an endless loop owes nothing.
26. A type cannot be `Linear` and `Drop`: `E0704`. A struct with a `Linear` field has to declare `Linear`: `E0510`.
27. A `Linear` value is not kept in an array, a slice, an optional, a collection or a pool, except the value of a `T!E`: `E0510`. It is not the `T` of a template: `E0702`.
28. A closure does not keep one, and a loop does not consume one from outside it, unless it leaves.

### What was left

29. A struct with a slice of itself compiles, in fields, optionals and enums, and is built, walked and compared (BUG-058).
30. The editor offers the parameter of a closure before a line that goes on with the chain (BUG-059).
31. What a deferred statement or a `drop` reads does not change before a `return`, a `break`, a `continue` or a `try` that leaves the block (BUG-060).
32. A value moved out by `take` keeps what it refers to, and `take` changes the place (BUG-061).
33. The block of an `else` after a `try` with no value follows the rules of any other block (BUG-062).
34. Who only reads a list or a pool, by a `const ref`, does not change its elements (BUG-063).
35. A value made for an expression that a later `try` leaves ends there, as a variable does (BUG-064).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Values that point to one another (Priority: P1)

**Independent Test**: `task-graph` of Chapter 23, and the sorted list of timers of Chapter 24.

1. **Given** the complete program of Chapter 23, **Then** it prints the four tasks.
2. **Given** `Tasks.remove(solder)` with no `has`, **Then** the trap is `handle`, at the line of `Tasks[need]`.
3. **Given** a value removed and another added in its place, **Then** the old handle is not good for the new one.
4. **Given** `Later[power]`, **Then** `E0205`.
5. **Given** `remove` inside a loop over `ids()`, directly or through three functions, **Then** `E0501`.

### User Story 2 - A tree that grows and one per document (Priority: P1)

1. **Given** a million nodes added to a growing pool, **Then** every handle finds its node.
2. **Given** two documents, **When** a handle of one is used in the other, **Then** the trap is `handle`.
3. **Given** a document that ends, **Then** its memory goes back, and the sanitizer finds no leak.

### User Story 3 - A resource that cleans itself (Priority: P1)

1. **Given** the program of `Guard`, **Then** `trabalhando`, `fim de b`, `fim de a`.
2. **Given** a value moved on one path and not on the other, **Then** `drop` runs once on each.
3. **Given** a `List`, a `Map`, a `Queue`, an array, an optional and an enum of resources, **Then** each `drop` runs once, also after `take`, `clear`, `remove` and an error in the middle.

### User Story 4 - A decision that cannot be forgotten (Priority: P1)

1. **Given** `pay` of Chapter 24, **Then** `E0510` at the `try`; with the `else`, it compiles.
2. **Given** an `if` that commits on one side only, **Then** `E0510`.

### Edge Cases

- A pool of capacity 1, and of 65,536; a pool of a type of size 0; a pool full, emptied and filled again.
- `Tasks[a]` changed with a value read from `Tasks[b]`; `add` with an argument that reads the pool.
- A `drop` that removes from the same pool, or adds to it, while `clear` runs.
- A `drop` that traps; a `drop` that changes a pool to which a reference is in use.
- A handle inside a value of its own pool, a list of handles, a handle as the key of a `Map`.
- A place that reaches its last use.
- Tests of `grizzly test`: each begins with empty pools.

## Requirements *(mandatory)*

- **FR-001**: Rules 1 to 28 are in the book, Chapters 18, 23, 24, 26 and 33 and Appendices A, C, D and E, with their translations.
- **FR-002**: Module pools follow rules 1 to 7. **FR-003**: Growing pools, rule 8. **FR-004**: Pools in a struct, rules 9 to 11.
- **FR-005**: References and what a function changes follow rules 12 to 15.
- **FR-006**: `Drop` follows rules 16 to 21. **FR-007**: `Linear` follows rules 22 to 28.
- **FR-008**: Rules 29 to 33.
- **FR-009**: Each rule has a case in `pass/`, and one in `fail/` where it refuses something.
- **FR-010**: `probe`, `ring_buffer` and `iter_chain` are measured, changed and measured again, with every check in place (IMP-075), and so is `list_ops` on the processors where it is slow (IMP-076).

## Success Criteria *(mandatory)*

- **SC-001**: `task-graph` and the programs of Chapter 24, except the one of `std.json`, run on the three systems, under the sanitizers on Linux and macOS.
- **SC-002**: A new program of `bench/`, a graph that is built, walked and loses nodes, takes at most 5% longer than the same handles written by hand in Rust.
- **SC-003**: Reading by handle in a pool that never loses a value generates the same machine code as reading an array with a proven position.
- **SC-004**: `list_ops`, `probe`, `ring_buffer` and `iter_chain` take at most 5% longer than Rust in its release mode, on a GitHub runner. What does not get there goes to the owner before the release candidate, with the cause.
- **SC-005**: No other program of `bench/` takes more than 3% longer than in `dev`, and a program with no pool and no `Drop` has the same machine code.
- **SC-006**: 10,000 generated programs of moves, `take` and early exits run each `drop` exactly once, against a count by hand.

## Assumptions

- The four plans before this one are in `dev`.
