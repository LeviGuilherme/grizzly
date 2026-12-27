# Research: Calculated stacks

Measured on 2026-12-27, Linux x86-64, 4 processors, Clang 18.

## R1. The size of each function

- **Found**: `-fstack-usage` gives one line per function, also with `--release`, where the program is one unit of C. For `sensor-pipeline` with `-O2`: the task 152 bytes, `main` 440, `grz_select` 248, `grz_chan_wait` 72. A function that was put inside its caller has no line of its own, and its size is in the caller.
- **Decision**: the graph of calls is read from the C itself, after the preprocessor (`clang -E`), so it has the functions of the runtime, the ones that end values, and only the parts of the system it is built for. A function with no line in the report is inside its caller and counts zero. A call through a table of an interface or a `fn` goes to every function that may be there, which the compiler knows by name.
- **Proved on Linux x86-64**: 21 of the 23 programs of tasks of the suite (`p07` starts no task that ends, and `p06` is long), with the C library on another stack and the stack filled before. In 156 measures, with Clang with and without optimization and with GCC, no task used more than the sum, which is 1.7 times what was used on average and at most 1,520 bytes. The only one that passes is the task of `p09` that calls itself, which cannot be calculated.
- **Found**: without the calls through the tables of the interfaces the sum was too small for the tasks that ask an allocator for memory, so ADJ-003 is needed and not a refinement.
- **Proved on the five machines** (Linux x86-64 and arm64, Windows, macOS on Intel and arm64): 530 measures, none above the sum, whose mean is 1.5 to 2.1 times what was used. `tests/tasks/stacks.py` now takes the sum from the compiler itself, builds each program with `task.group_in`, and runs in the `Tasks` workflow, also with GCC by hand. One function used 16 bytes below its frame, so the sum has 128 bytes more for that area.
- **GCC** says `dynamic,bounded` for some functions, with the most they may use, which is what the sum needs.

## R2. What the runtime and the C library use

- **Found**: the largest functions of the scheduler use 248 bytes. The C library is another matter: nobody says what `fwrite` or `malloc` use, and the first call of each goes through the loader, which saves the registers on the stack.
- **Decision**: a task of `group_in` calls the C library on the stack of the thread, not on its own. Measured with `malloc` and `free`: 8.4 ns called directly, 10.2 ns on the other stack.
- **Found**: the runtime has two functions that call themselves: the one that asks a group and its inner groups to stop, and the one that lists the tasks of a `deadlock`. They run on the stack of the thread too.

## R3. The stack that grows stays as it is

- **Found**: the system gives a stack by the page, 4 KiB on Linux and 16 KiB on macOS with arm64. A task that sleeps uses one page or two whatever its size, and an exact size without an area below it would turn a mistake in the calculation into a write in the memory of another task.
- **Decision**: `group()` does not change. `group_in` packs the stacks side by side, which is where the exact size saves memory.

## R4. The end of a declared stack

- **Found**: memory from an allocator has no page that traps. Only a function that reaches itself can pass a declared size, since the ones without a cycle are calculated.
- **Decision**: each function in a cycle checks, on entry, that what is left holds the deepest path until the next check. Only programs with a declared size have it.

## R5. Windows

- **Found**: tasks there are fibers, whose stack the system makes, never smaller than 64 KiB, so an allocator cannot give it.
- **Decision**: a task of `group_in` uses, on Windows too, the change of stack written in assembly, with the limits of the stack that the system keeps for the thread changed with it. `tests/tasks/switch.c` does it alone: a thousand tasks of 2 KiB each in the memory of the program, which call the C library with 20 KB of variables. Proved on the five machines in the `Tasks` workflow.

## R6. Two compilations

- **Found**: the size a task asks for is only known after the C is compiled.
- **Decision**: the program reads the sizes from a small table, compiled last, after the report is read. Only programs with `group_in` or a declared size have it, and the cache keeps the report with the object.

## R7. What was built, beside Go and beside before

`tests/tasks/speed.py` on Linux x86-64, 4 processors, Go 1.27.5:

| | Grizzly | Go | Grizzly / Go |
| --- | --- | --- | --- |
| A task created and ended, in `task.group()` | 1123 ns | 699 ns | 1.61 |
| The same in `task.group_in` | 1194 ns | 681 ns | 1.75 |
| Memory of a task asleep, of 10,000, in `task.group()` | 4.5 KiB | 2.7 KiB | 1.64 |
| Memory of a task asleep, of 10,000, in `task.group_in` | 1.1 KiB | 2.7 KiB | 0.41 |

- **SC-003**: met, with less than half the memory of a goroutine. The memory is now read while the tasks sleep: the number the system keeps for a process that ended included the one of the Python that started it, so the 3.0 and 1.3 KiB of `specs/028-tasks-and-channels` were both too low, and by the same amount.
- **US1**: ten thousand tasks that wait for a channel fit in an arena of 12 MiB with `--release`, and not in the 8 MiB the plan guessed. A copy of what starts a thread, put by the C compiler inside every function that wakes a task, took 144 bytes of each stack and is gone. What is left to save is the 256 bytes for the text that one call prints.
- **SC-005**: a `malloc` and a `free` take 32.0 ns in `task.group()` and 34.2 ns in `task.group_in`, so each call costs about 1 ns more.
- **SC-004**: a program without tasks is the same file, byte by byte. In one with tasks and without `group_in`, 3 of 87 functions differ, all of the runtime: `grz_group_start`, which shares its parts with the new one; `grz_sched_trap`; and `grz_group_stop`, which no longer calls itself, so that `main` and every task that stops a group has a size to show. None of them runs in a loop of the program, and creating a task did not become slower.
- **Found on Windows and macOS**: `mem.heap` refused a stack, because `max_align_t` asks for 8 bytes there while `malloc` gives 16.
