# Research: C both ways, and chips described by others

R1 to R5 were built and run on Linux x86_64 on 2026-12-31, with programs written by hand in the shape the compiler would give. No GPU and no real board was used.

**R1. Who reads the header.** Clang writes the declarations it read as JSON (`-ast-dump=json`), with every type resolved, the storage and the name in the object file. The compiler already has a reader of JSON, for the editor. The pinned Clang 23.1.5 took 0.02 to 0.06 s on each of these:

| Header | JSON | Functions | With `...` | With a callback | Struct by value |
| --- | --- | --- | --- | --- | --- |
| `ggml.h` | 1.9 MB | 450 | 19 | 10 | 2 |
| `sqlite3.h` | 0.9 MB | 291 | 8 | 44 | 0 |
| `zlib.h` | 0.8 MB | 129 | 4 | 1 | 0 |
| `CL/cl.h` | 17.3 MB | 718, of which 408 `static inline` | 0 | 15 | 0 |

The counts include the headers of the system that each one brings. A parser of C of our own would repeat every extension that the headers of three systems use. The same Clang reads for AVR, Xtensa, Windows and macOS, because the front of Clang has every target. Headers of Windows and macOS themselves were not read here.

**R2. Constants.** A macro is asked for by name, in a second reading that declares a constant and an `enum` with it. Clang gives the value and the type: `SQLITE_IOERR_READ` is 266, `CRC_INIT` is an `unsigned int`, `SQLITE_VERSION` is a text. One that is no constant is an error of that name alone.

**R3. The program does not include the header.** A macro of a header may change any name of the generated C, as `min` of Windows does. The generated C declares what it uses, and a second C file includes the header and declares the same: Clang refuses a different signature (`conflicting types for 'crc_close'`), and `_Static_assert` holds the sizes and the places of the fields. That file also has the functions that are `static inline`, or that the header renames.

**R4. A library.** The C of a program with two functions exported, compiled with `-shared`, has 8.8 KB. Python called it with `ctypes`, received the right sum of a million bytes, and a position past the end ended the process with `trap: bounds` and the line. The static library is one object in the `ar` format, which the compiler writes: the toolchain has no archiver, and gains none.

**R5. A chip described by others.** The pinned Clang has ARM and RISC-V. On the `lm3s6965evb` of QEMU 8.2.2, `main` and two tasks that never wait took turns for 100 ticks of the timer, over a function that receives the stack that was running and gives the next one. That is the shape of `grz_interrupt` in rule 33. The division of 64 bits is a function that no library of the toolchain has for this chip, so the package brings it.

**R6. Threads.** What a program keeps outside its functions (the text being formatted, the path of an error, pools) is of one thread, or of the scheduler. A library that any thread may call would need each of them by thread, and a scheduler with no `main`. The check of rule 27 is one exchange of a number at each entry.

**R7. Flags of a dependency.** `-fplugin=` and `-B` make the C compiler run a file of the package. A list of what is accepted is safer than a list of what is refused.
