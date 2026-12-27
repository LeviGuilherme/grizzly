# Research: Calculated stacks

Measured on 2026-12-27, Linux x86-64, 4 processors, Clang 18.

## R1. The size of each function

- **Found**: `-fstack-usage` gives one line per function, also with `--release`, where the program is one unit of C. For `sensor-pipeline` with `-O2`: the task 152 bytes, `main` 440, `grz_select` 248, `grz_chan_wait` 72. A function that was put inside its caller has no line of its own, and its size is in the caller.
- **Decision**: the graph of calls is the one of the typed program (as `src/changes.rs` and `src/locks.rs` follow it), and the sizes come from the report. A function with no line counts zero. The sum is never less than the real one, because a path of the C is a path of the program.
- **To prove first (M1)**: that this holds for the functions the C compiler makes on its own (copies with a constant argument), on the three systems and for GCC.

## R2. What the runtime and the C library use

- **Found**: the largest functions of the scheduler use 248 bytes. The C library is another matter: nobody says what `fwrite` or `malloc` use, and the first call of each goes through the loader, which saves the registers on the stack.
- **Decision**: a task of `group_in` calls the C library on the stack of the thread, not on its own. Measured with `malloc` and `free`: 8.4 ns called directly, 10.2 ns on the other stack.
- **Decision**: the functions of the runtime are in the graph by a table in the compiler, which a test compares with the C.

## R3. The stack that grows stays as it is

- **Found**: the system gives a stack by the page, 4 KiB on Linux and 16 KiB on macOS with arm64. A task that sleeps uses one page or two whatever its size, and an exact size without an area below it would turn a mistake in the calculation into a write in the memory of another task.
- **Decision**: `group()` does not change. `group_in` packs the stacks side by side, which is where the exact size saves memory.

## R4. The end of a declared stack

- **Found**: memory from an allocator has no page that traps. Only a function that reaches itself can pass a declared size, since the ones without a cycle are calculated.
- **Decision**: each function in a cycle checks, on entry, that what is left holds the deepest path until the next check. Only programs with a declared size have it.

## R5. Windows

- **Found**: tasks there are fibers, whose stack the system makes, never smaller than 64 KiB, so an allocator cannot give it.
- **Decision**: a task of `group_in` uses, on Windows too, the change of stack written in assembly, with the limits of the stack that the system keeps for the thread changed with it. To prove first (M1).

## R6. Two compilations

- **Found**: the size a task asks for is only known after the C is compiled.
- **Decision**: the program reads the sizes from a small table, compiled last, after the report is read. Only programs with `group_in` or a declared size have it, and the cache keeps the report with the object.
