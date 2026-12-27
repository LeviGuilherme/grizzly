# Feature Specification: Shared data

**Feature Branch**: `levix/project-thread-6ha4k4`

**Created**: 2026-12-27

**Status**: Approved

**Input**: The second of the six plans of stage 7 (`specs/028-tasks-and-channels/spec.md`), release v0.7.0:

- **FEAT-037**: `Atomic` and `Mutex` with the order of the locks.
- **FEAT-092**: a slice split into two parts that two tasks change at once.

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first. Chapter 26, "Dados divididos" and "Variáveis globais", already describes most of it.

## What the book promises and what exists today

| The book | Today |
| --- | --- |
| `Atomic<T>` with `get`, `set`, `add`, `sub`, `swap`, `compare_set` | Not in `std.sync` |
| `Mutex<T>` with `lock(closure)` | Not in `std.sync` |
| Two opposite orders of locks are `E0511`; so is a lock taken twice by one task | The code is in Appendix C, never given |
| `sync.lock_both(&a, &b, (x, y) => ...)` | Does not exist |
| A global may be `const`, `Atomic`, `Mutex`, `Channel` or a `pool` | Only `const` and `pool`; a plain global is `E0002`, a syntax error |
| `@pure` promises: no change of a pool, no lock, no wait | It promises only the pools |
| `grizzly doc` shows the locks a function takes and whether it waits | It shows the pools |
| Two tasks change the two halves of an array | Not in the book. Nothing in the library, though the rules of the references already allow it (research R5) |

Not in this plan: `Critical<T>` and interrupts (stage 8); what a task that fails alone does to a lock it holds (plan 4 of this stage); `--schedules` (plan 4).

## Clarifications

### Session 2026-12-27 (confirmed by the owner with the approval of the plan)

- Q: What does `add` do when the sum does not fit? → A: the trap `overflow`, as any sum of the language (rule 3).
- Q: May `lock` give a value back, as in `u32 n = stats.lock(s => s.count);`? The book only shows closures with no result. → A: yes (rule 6).
- Q: Does `stop()` end the wait for a lock? → A: no. A `lock` always runs its closure, so there is no result to check (rule 8).
- Q: How are two locks told apart when they are fields or elements of a list? → A: by the name of the field in its type, so all the accounts of a list are one lock for this rule, and two of them need `lock_both` (rule 10).
- Q: May a task wait for a channel while it holds a lock? → A: yes. If nobody can go on, the trap `deadlock` says so (rule 13).

## The rules

### `Atomic<T>`

1. `Atomic<T>` holds an integer of up to 64 bits or a `bool`; any other type is `E0205`. It begins at zero with `{}`, or at a value with `sync.atomic(value)`. It is never copied.
2. `get`, `set`, `swap` and `compare_set` receive the atomic for reading, so many tasks use it at once. `compare_set` gives whether it wrote. Every operation is seen by all the tasks in one same order.
3. `add` and `sub`, only for integers, give the value before. A result that does not fit is the trap `overflow`, at the line of the call.

### `Mutex<T>`

4. `Mutex<T>` owns a value of any type. It begins with `{}` when `T` has a zero, or with `sync.mutex(value)`, which moves the value in. It is never copied, and the value ends with it.
5. `lock(closure)` waits until the lock is free, gives the closure `ref T`, and frees the lock when the closure ends, also by `return` or `try` inside it. It receives the lock for reading, so many tasks use it at once.
6. `lock` gives what the closure gives.
7. The reference cannot leave the closure (`E0504`, `E0508`). What is stored through it lives longer than the lock, as a value sent through a channel does.
8. A task that waits for a lock leaves its thread to another. `stop()` does not end that wait. Who waits longest is the next one, and nobody waits for ever.

### The order of the locks

9. For each function the compiler finds which locks it takes and which ones it takes while it holds another, through every function it calls. Two orders that close a cycle in the program, of two locks or more, are `E0511`, at the second one, with the place of the other. The functions do not need to run in tasks.
10. A lock is known by its name: the global, the variable of a function, or the field of a type. Two values of one type behind the same field, or two elements of one list, are the same lock. A lock received as a parameter is the one of each caller. A reference has the name of the lock it was made from. When only running the program tells which one it is (the result of a function, the value of a case, a slice in a struct), it may be any lock, and is `E0511` when it is taken with another.
11. A lock taken while the same one is held is `E0511`.
12. `sync.lock_both(&a, &b, closure)` takes two locks of the same type in one fixed order, and gives the closure both values. The same lock twice is the trap `contract`.
13. While a lock is held, a call the compiler cannot see, of a stored `fn` or a `dyn`, is `E0511`, unless it promises `@pure`. A wait inside a lock is allowed.
14. `@pure` promises also that the function takes no lock and does not wait. `@changes` promises nothing about them.

### Global variables

15. A variable of a module may be an `Atomic`, a `Mutex` or a `Channel`, private or `pub`. It is made with `{}`, or with `sync.atomic` or `sync.mutex` of a constant. Any other type is `E0201`, with a help that names these three, `const` and `pool`.
16. A global is used without `&` by any function, and lives until the program ends. What it holds is not ended then, as with a pool.

### A slice in two parts

17. `slice.split(&data, at, (left, right) => ...)` gives the closure the elements before `at` and the ones from it on, both for changing. Two tasks of a group made in the closure may change one each. `at` past the end is the trap `bounds`. A part may be split again.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A counter of many tasks (Priority: P1)

**Independent Test**: a program with a global `Atomic<u32>`, on its own.

1. **Given** a hundred tasks that call `total.add(1)` a thousand times, **Then** the total is 100,000, each time.
2. **Given** `u8.max` in the atomic and `add(1)`, **Then** the trap is `overflow`.
3. **Given** `u32 counter = 0;` in the module, **Then** `E0201`.

### User Story 2 - A value of several parts (Priority: P1)

**Independent Test**: the program `Stats` of Chapter 26.

1. **Given** many tasks that call `record`, **Then** `count` and `highest` agree at the end.
2. **Given** a closure that keeps `s`, **Then** `E0508`.

### User Story 3 - Two locks (Priority: P1)

**Independent Test**: the accounts of Chapter 26.

1. **Given** `deposit` and `withdraw` as the book shows, **Then** `E0511` at line 15, with a note of line 6.
2. **Given** three functions that close a cycle of three locks, one through a call, **Then** `E0511`.
3. **Given** two accounts of a list and `lock_both`, in both orders in two tasks, **Then** the program ends with the right sum.

### User Story 4 - The two halves of an array (Priority: P2)

1. **Given** `split` and a task for each part, **Then** every element is filled.
2. **Given** two tasks that change `left`, **Then** `E0501`.
3. **Given** the array used inside the closure, **Then** `E0501`.

### Edge Cases

- `lock` in a program with no task; a lock inside a value inside another lock; a `Mutex` with a resource, a list, a `str`.
- `return` and `try` inside the closure of `lock`; a trap inside it.
- A lock taken by the `drop` of a value, by an iterator, by a closure given to a function of the library, and by a function of a dependency.
- A group made and joined while a lock is held, whose task takes the same lock: the trap `deadlock`.
- A template that locks its parameter, used with two different locks.
- `split` at 0 and at the length.

## Requirements *(mandatory)*

- **FR-001**: Rules 1 to 17 are in the book, Chapter 26 and Appendices A, C and D, with their translations.
- **FR-002**: `Atomic`, rules 1 to 3. **FR-003**: `Mutex`, rules 4 to 8.
- **FR-004**: The order of the locks, rules 9 to 14. **FR-005**: Globals, rules 15 and 16. **FR-006**: `split`, rule 17.
- **FR-007**: Each rule has a case in `tests/etapa-7/pass/`, and one in `fail/` or `trap/` where it refuses something.
- **FR-008**: `grizzly doc` shows, for each public function, the locks it takes and whether it may wait.
- **FR-009**: The editor completes, explains and formats what is new.

## Success Criteria *(mandatory)*

- **SC-001**: The programs of "Dados divididos" run, or are refused, as the book shows, on Linux, macOS and Windows.
- **SC-002**: The cases pass under the address, undefined behaviour and thread sanitizers, on Linux.
- **SC-003**: Each new program of tasks gives a right result in 1,000 runs on Linux and 100 on macOS and Windows.
- **SC-004**: A program that uses none of this gives the same machine code as before.
- **SC-005**: A lock nobody else wants, one that four tasks want, and `add`, are measured beside Go's. Past twice Go's, the cause goes to the owner.

## Assumptions

- Plan 1 is merged first: this plan builds on its scheduler and on `src/borrow/crossing.rs`.
