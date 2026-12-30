# Feature Specification: Interrupts and tasks on the chip

**Feature Branch**: `feat/039-chip-tasks`

**Created**: 2026-12-30

**Status**: Waiting for the owner's approval

**Input**: The third of the six plans of stage 8 (`specs/037-boards/spec.md`), release v0.8.0:

- **FEAT-041**: what is left of `std.hardware`: bits with a name, the layout of a struct, interrupts, waits with a limit, memory given to the hardware.
- **FEAT-060**: `on_trap` and `std.trap`.
- **IMP-045**: `heartbeat` runs on the emulated boards in the integration round.
- **BUG-079**: `i64(-9223372036854775808.0)` ends in a trap.

The book in `docs/src/` stays the source of truth (ADR-0004) and changes first. Chapters 12, 26, 30 and 31 already describe most of the feature.

## What the book promises and what exists today

| The book | Where | Today |
| --- | --- | --- |
| `heartbeat` on the ESP32-S3 | Ch. 31 | `std.task` and `std.time` are refused on a board |
| `@as`, `@bits`, `@packed`, `@align`, the order of bytes | Ch. 30 | Only `@at` |
| `task.Handler`, `interrupt`, `Critical` | Ch. 30 | Nothing |
| `hardware.wait_until`, `hardware.Loan` | Ch. 30 | Nothing |
| `import esp32s3: Gpio, Pull;` | Ch. 30 and 33 | No module of a chip |
| `on_trap(trap.Info info)` | Ch. 12 | Nothing |

Not in this plan: `Ptr`, `import c`, `@export` (plan 4); `forbid` and `std.vector` (plan 5).

## Clarifications

### Questions for the owner

Each has the answer the plan follows if it is approved as it is.

- Q: Do target packages written by others come in this plan, as the table of plan 1 says? → A: no, in plan 4. They call C and assembly, which `import c` and `c_sources` bring there (R7). This plan writes the two packages that come with `grizzly` in the shape of `hardware.Chip`.
- Q: Does the program use the two processors of the ESP32-S3? → A: not in v0.8.0. It runs in one, as Chapter 30 says of a package without the fourth function (R8). It becomes a backlog item.
- Q: Does the Uno have tasks? → A: yes, with the same scheduler, which only enters a program that uses it. With 2 KB, two or three tasks fit.
- Q: What does `on_trap` receive on the Uno, where a trap has no text? → A: `info.kind`, an enum, on every target; `info.file` and `info.line` where the text exists; `info.number` on the Uno. Using the one that the target does not have is `E0305`.
- Q: Deep sleep, which Chapter 30 says the package offers? → A: not now: the emulators do not show it. The book says so, and it becomes a backlog item. The watchdog of each chip comes in this plan.

## The rules

### Bits and layout

1. `@as(T)` on a struct, with `T` in `u8`, `u16`, `u32` or `u64`, keeps it as a `T`. Every field has `@bits(start, width)`, and is an integer, a `bool`, a type with a range or an enum without data. The bits not named are zero. It is a `T` for `Reg` and `ReadReg`.
2. Two fields that share a bit, or a bit out of `T`, are `E0802`.
3. A field of an integer type holds the range of its width. A constant out of it is `E0214`. A value of the integer type is not assigned without a conversion (`E0202`), and reading gives the integer type.
4. A type with a range, or an enum, whose values do not fit in the width is `E0804`, with the width it needs.
5. No reference is made to a field with `@bits`: `E0802`.
6. `@packed` on a struct takes the spaces between the fields. A reference to a field that its place does not align is `E0802`; reading and writing the field are allowed.
7. `@align(n)` on a struct or a field, with `n` a power of two at least as large as the alignment of the type. Any other is `E0802`.
8. `to_be`, `to_le`, `from_be` and `from_le` exist for every integer type of 16 bits or more, and run while compiling too.

### The modules of the chips

9. `esp32s3` and `atmega328p` are modules that come with `grizzly`. Each exists only for its target (`E0305`), and a package or a module of the program cannot have the name.
10. Each has `Irq`, the interrupts of the chip; `Gpio`, with `output`, `input`, `set`, `get` and `toggle`, where a pin that the chip does not have is the trap `bounds`; and `Watchdog`, with `start(limit)` and `feed()`. `esp32s3` has also `Dma`, with `copy`.

### Tasks and time

11. `std.task`, `std.sync` and `std.time` exist on both chips. `task.group()` and `task.supervised()` need memory from a system and are `E0305` there; the help gives `task.group_in`.
12. A task that does not wait is stopped by a timer when another of the same or higher priority is ready.
13. With nobody ready, the processor sleeps until the next interrupt or the next instant that a task waits for. When neither can come, it is the trap `deadlock`.
14. The stack of each task and of `main` has room for the largest handler. One that cannot be calculated is `E0512`.
15. A program with no task, channel, time or interrupt has the same C as before.

### Interrupts

16. `interrupt(irq, handler)` of a `Group` made by `group_in` gives the handler to the group. `handler` declares `task.Handler`, whose `handle` runs at each interrupt. What it holds follows the rules of `start`. It exists only on a chip.
17. A handler runs with the interrupts off, and is not interrupted. `stop` turns its interrupt off, and `join` waits for `stop` of a group that has one.
18. A second handler for the same interrupt, while the first is there, is the trap `contract`.
19. `handle` that calls, itself or through other functions, what may wait is `E0803`, at the call in `handle`, with the way to the wait. A call through `dyn` or `fn` in a handler counts as every function it may be.
20. `Critical<T>` of `std.sync` gives its value inside `lock`, with the interrupts off. It exists only on a chip. A closure given to it that may wait is `E0803`.
21. `Atomic<T>` serves a handler, on both chips and for every size.

### Waits and memory given to the hardware

22. `hardware.wait_until(condition, limit)` calls the condition until it is true or the limit passes, and says whether it became true. Other tasks run in the meantime.
23. `hardware.Loan` holds a reference that writes to a buffer, and is `Linear`. It ends with `wait(limit)`, which gives the bytes that came or `hardware.Error.Timeout`, or with `cancel()`. In both the hardware has stopped before the buffer comes back. Using the buffer before is `E0501`; leaving the loan is the error of any `Linear`.
24. A loan is made by `unsafe hardware.lend(buffer, transfer)`, where `transfer` declares `hardware.Transfer` (`done`, `count`, `stop`): it is what the driver of a controller calls.

### Traps

25. `on_trap(trap.Info info)`, a function of the main module, runs when a trap would end the program, on every target. It never returns (`E0206`) and cannot wait (`E0803`). Another signature is `E0205`.
26. The message of the trap comes first, where there is one. Interrupts are off. A trap inside `on_trap` ends the program as if there were none. The trap `stack` calls it only where there is a stack for it.
27. A trap that ends one task of a supervised group does not call it.
28. In the emulator `grizzly run` gives `on_trap` one second, and ends with 101.

### Conversion

29. `i64(x)` of a floating-point number gives the smallest `i64` for -2^63, at both times, and so does every signed type (BUG-079).

## User Scenarios & Testing

### User Story 1 - One program, two targets (Priority: P1)

1. **Given** `heartbeat` as Chapter 31 has it, **When** it runs on the computer and with `--target esp32s3`, **Then** both write the lines of the book, one for each second.

### User Story 2 - The chip calls the program (Priority: P1)

1. **Given** the echo by interrupt of Chapter 30, **When** a line is typed, **Then** each byte comes back from the handler, the LED is inverted once, and the processor sleeps between them.
2. **Given** `send` in the place of `try_send`, **Then** `E0803` at the line of the book.

### User Story 3 - Registers with names (Priority: P1)

1. **Given** the `Uart` of Chapter 30 with `@as` and `@bits`, **Then** the driver works, and its C has the masks and shifts of the version with `field`.
2. **Given** each program marked "Não compila", **Then** the code and the line are the book's.

### User Story 4 - The hardware that does not answer (Priority: P2)

1. **Given** a register that never changes, **When** `wait_until` has a limit of 10 ms, **Then** the program goes on after it with an error to handle.
2. **Given** a copy by the DMA, **Then** the buffer is read only after `wait`, and a wait that ends by the limit leaves the hardware stopped.

### User Story 5 - The last words (Priority: P2)

1. **Given** an `on_trap` that turns on a LED, **When** a position passes the end, **Then** the LED is on, and `grizzly run` ends with 101.

### Edge Cases

- A field of 32 bits in `@as(u32)`; a width of zero; a signed field; `@bits` without `@as`; a struct with `@as` inside another.
- A packed struct in an array, in `==`, in `for` over its fields, and with a `u64` at an odd place.
- An interrupt during a change of task, during a lock, and in the first instruction of a task; two at the same time; one that comes at each byte while others calculate.
- A channel full in the handler; a handler that ends in a trap.
- A time larger than the counter of the Uno; an instant already past; a day of `heartbeat`.
- A task that never waits beside one that sleeps for 1 ms; ten tasks on the ESP32-S3; three on the Uno.
- `on_trap` that traps, that never ends, and in a program for the computer with tasks.

## Success Criteria

- **SC-001**: `heartbeat` and the echo by interrupt run in the emulator as the book shows, built on Linux, macOS and Windows.
- **SC-002**: The cases of stage 7 that use nothing of a computer give their output on the ESP32-S3, with `group_in`.
- **SC-003**: The echo by interrupt for the Uno, with no task, is within 1.3 times the size of the same C.
- **SC-004**: Ten minutes of tasks that calculate, talk and are interrupted, in each emulator, end with no wrong result.
- **SC-005**: The C of a program that uses nothing of the plan does not change, and the time to compile it grows at most 1%.
- **SC-006**: `write` of an `@as` struct made of constants is one store, as in C.
- **SC-007**: Every rule has a case in `tests/etapa-8/` and a paragraph in `docs/spec/`.

## Assumptions

- An emulator does not show wrong timing nor a missing register. The report says that no real board ran, unless the owner connects the ESP32-S3.
- The library takes `SYSTIMER` on the ESP32-S3 and timer 1 on the Uno, only in a program that uses time or tasks. Chapter 30 says so.
