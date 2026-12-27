# Feature Specification: Calculated stacks

**Feature Branch**: `feat/030-calculated-stacks`

**Created**: 2026-12-27

**Status**: Approved

**Input**: The third of the six plans of stage 7 (`specs/028-tasks-and-channels/spec.md`), release v0.7.0:

- **FEAT-038**: the stack of each task, calculated, with a ceiling a task declares.
- **IMP-007**: the size of each function comes from the report of the C compiler.
- **ADJ-003**: what a call through a `fn` or a `dyn` counts.

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first. Chapter 26, "A pilha de cada tarefa", already describes most of it.

## What the book promises and what exists today

| The book | Today |
| --- | --- |
| A stack that can be calculated has the exact size, and nothing is checked at run time | Every stack grows to 1 MiB, with an area below it that traps |
| `task.group_in(arena)` takes the stacks from an allocator | Does not exist |
| `workers.spawn_sized(4096, ...)` declares the size | Does not exist |
| `E0512`: a stack that can be neither calculated nor grown | The code is in Appendix C, never given |
| `grizzly build --stacks` shows the stack of each task | Does not exist |
| A call through a `fn` makes the calculation impossible | ADJ-003, approved: it counts the deepest function the program stores there |

Not in this plan: stacks of a microcontroller and functions imported from C (stage 8); `forbid = ["recursion"]` (stage 8).

## Clarifications

### Session 2026-12-27 (confirmed by the owner with the approval of the plan)

- Q: Does a task of `task.group()` also get the exact size on a computer? → A: no. It keeps the stack that grows, with the area that traps below it. The system gives memory by the page and only where it is touched, so an exact size would save nothing there and would lose the protection. The exact size is for `group_in`, where many stacks share a few pages (rules 3 and 4).
- Q: What is the ceiling of FEAT-038? → A: `spawn_sized` itself. When the stack can be calculated and passes the declared size, the program does not build (rule 6).
- Q: Can the memory of an allocator grow a stack? → A: no, on any target, so a task of `group_in` that cannot be calculated and declares no size is `E0512` on a computer too (rule 5).

## The rules

### The calculation

1. The stack of a task is the deepest path of calls from its function, with what the end of each value runs and what the runtime runs on that stack. The size of each function is the one the C compiler reports for that build, so a development build and `--release` have different numbers.
2. A call through a `fn` or a `dyn` counts the deepest function that the program stores in that type, or that implements that interface. The calculation is impossible when a function reaches itself, also through such a call.

### Where the size is used

3. A task of `task.group()` keeps the stack that grows up to 1 MiB, and passing it is the trap `stack`.
4. `task.group_in(allocator)` takes from the allocator what its tasks need, each with the calculated size. Nothing is checked when they run. When the allocator has no memory for one more, the trap is `stack`, at the line that creates the task. The allocator is lent until `join`.
5. In a group of `group_in`, a task whose stack cannot be calculated is `E0512`, at the line that creates it, with the function that calls itself.
6. `spawn_sized(bytes, closure)` and `start_sized(bytes, job)` declare the size, a constant, in either kind of group. When the calculation is possible and passes it, the build stops with `E0512`, which shows both numbers. When it is impossible, passing the size is the trap `stack`, at the function that did not fit, and never writes outside the stack.

### What is shown

7. `grizzly build --stacks` lists `main` and each task the program creates, with its size, or with why it has none.
8. What depends on the size of the functions, the ceiling of rule 6, is known only after the C is compiled: `build`, `run` and `test` say it, and `check` does not.

## User Scenarios & Testing

### User Story 1 - Many tasks in little memory (Priority: P1)

A service keeps ten thousand tasks waiting in an arena of a few megabytes.

**Acceptance**: **Given** ten thousand tasks of `group_in` that wait for a channel, **Then** they all run in an arena of 12 MiB with `--release`, on the three systems. (The plan said 8 MiB, before anything was measured: 656 bytes of stack and about 560 that the runtime keeps for each task make 11.6.)

### User Story 2 - The size is known before it runs (Priority: P1)

**Acceptance**: **Given** the `sensor-pipeline` program, **When** built with `--stacks`, **Then** the table has `Sensor.run` and `main`, and no run of the program uses more than it says.

### User Story 3 - What cannot be calculated is said (Priority: P2)

**Acceptance**: **Given** the program of Chapter 26 with `walk` in `group_in`, **Then** it is `E0512`; with `spawn_sized` it runs, and a tree too deep is the trap `stack`.

## Success Criteria

- **SC-001**: The programs of the book run or are refused as it says, on the three systems.
- **SC-002**: For every program with tasks in the suite, the stack used, measured by filling it first, is never more than the calculated one, in both kinds of build and on the five machines of the CI.
- **SC-003**: Ten thousand waiting tasks of `group_in` take no more memory each than a goroutine, measured beside Go.
- **SC-004**: A program without `group_in` and without a declared size has the same machine code as before.
- **SC-005**: What a call to the C library costs more in a task of `group_in` is measured; past 5 ns, the cause goes to the owner.

## Assumptions

- Plan 2 is merged first.
- Under the address and thread sanitizers every stack grows, because they change what a function uses.
