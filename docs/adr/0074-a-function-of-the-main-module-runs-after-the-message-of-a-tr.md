---
id: 74
title: A function of the main module runs after the message of a trap, and never returns
status: accepted
date: '2026-12-30'
version: v0.8.0
subsystems: [compiler, runtime, targets]
supersedes: []
superseded_by: []
amends: [66]
amended_by: []
---

# ADR-0074: A function of the main module runs after the message of a trap, and never returns

## Context

A trap ends the program. A device has to be left in a safe state, or at least to say that it stopped, and a service may want the cause in a file. Chapter 12 shows `on_trap(trap.Info info)`, and says that a trap cannot be caught.

## Decision

- **`on_trap` of the main module is called by its name**, as `main` is. It never returns (`E0206`) and never waits (`E0803`), so it cannot be a way to go on. `trap.end()` ends the program as the trap would, and for the checks nothing runs after it, as after a `panic`.
- **It runs once, after the message.** A trap inside it writes its own message and ends the program.
- **On a chip it runs from the top of the stack of `main`**, with the interrupts off. Nothing under it will run again, so it takes no memory of its own, and the build checks that its deepest call fits (`E0512`). A copy of the DMA is stopped first.
- **On a computer with tasks it runs on the stack of the thread**, as a task of its own. The other threads stop when they would next wait or change of task: to stop them at once could leave a lock of the C library held, and `on_trap` would never write its line.
- **It is not called** for a failure that a supervised group keeps, under `grizzly test`, and when the trap is the end of a stack found by the system.
- **`trap.Info` has the same type on every target**, and a field that the target does not have is `E0305`: `number` where a trap has a message, `file` and `line` where it has none.
- **The emulator waits a second** for it. The first number of a trap stays in memory, and the end of `on_trap` is a second number.

## Alternatives Considered

- **A function registered while running** (`trap.set(f)`): what runs would depend on when the trap came.
- **Memory of its own for the stack**: up to a third of the working memory of the Uno, for what may never run.
- **Stopping the other threads with a signal**: see above, and Windows has another way.

## Consequences

A program with no `on_trap` has the same C as before. The kinds `assert`, `io` and `input` entered the table of traps of Appendix C, which had left them out.
