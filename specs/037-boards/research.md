# Research: The two boards

Everything below was built and run on Linux x86_64 on 2026-12-30, with hand-written C in the shape the compiler emits. No real board was used.

**R1. The ESP32-S3 needs nothing of the ESP-IDF.** An image with one header, written by 20 lines of Python, is accepted by the ROM of the chip in Espressif's QEMU 9.2.2 (20260417). A start of about ten register writes turns off the three watchdogs, and the program prints, echoes, recurses 40 levels and traps with its line. So `grizzly` writes the image itself, and needs neither `esptool` nor a second-stage loader.

**R2. The compiler of the Xtensa.** The pinned LLVM 23.1.5 of Grizzly has AVR and has no Xtensa. Upstream has the Xtensa as experimental, without `esp32s3` as a processor. Espressif's Clang 22.1.4 (20260825) has it, and Espressif's GCC is 16.1.0 (20260609). The same source of the test gives 822 bytes with Clang `-Os`, 686 with `-Oz` and 520 with GCC `-Os`. Speed was not measured: an emulator does not tell it. A defect is known in vector comparisons (espressif/llvm-project issue 151), to look at again in plan 5. Clang, `lld` and the headers, trimmed, are 61 MB compressed, against 430 MB of the whole archive. The archives exist for the three systems.

**R3. Code and constants in flash.** The start maps pages of flash with the table of the memory unit (`0x600C5000`) and turns on the two buses of the cache. A function at `0x4200_0000` that reads a constant at `0x3C00_8000` ran in the emulator. A real cache has more to set up than the emulator asks for, so this is the part to watch on a real board.

**R4. The Uno needs nothing of `avr-gcc`.** The echo built by the pinned Clang and linked by its `lld`, with a start of 15 lines of assembly and no `avr-libc`, runs on the `arduino-uno` machine of QEMU 8.2.2. Clang calls helpers for products and divisions of 16 and 32 bits (`__mulsi3`, `__udivmodhi4`, `__udivmodsi4`), which come from LLVM's compiler-rt, built when the toolchain is packed.

**R5. Windows.** The LLVM-MinGW 20261202 that Grizzly installs there has no AVR in its `libLLVM-23.dll`. The official LLVM 23.1.5 for Windows, trimmed as in ADR-0021, is the source for the Uno on that system. Confirmed in the first milestone, with one change: only the AVR target of that LLVM is needed, so a workflow builds it from the pinned sources, and the archive has 38 MB.

**R6. The size on the Uno.** Program memory in bytes, `-Os`, with linker relaxation where GNU `ld` linked:

| Serial echo | avr-gcc 7.3 | Clang 23.1.5 |
| --- | --- | --- |
| Plain C | 254 | 276 |
| Trap with kind and line | 326 | 342 |
| Trap with one number | 316 (1.24) | 332 (1.20) |
| The same, sent by the serial port | 378 (1.49) | 414 (1.50) |

One number for each place that can trap, with a table kept by `grizzly` beside the program, says kind, file and line, and is smaller than the kind and the line of the risk prototype. Blink goes from 194 to 216 bytes with `avr-gcc` (1.11); it was not measured with Clang, which has no `__builtin_avr_delay_cycles`, so the wait of blink is written by the target package.

Measured at the end, with the compiler of the branch and Clang 23.1.5, against C written for the same compiler:

| Program | Grizzly | C, Clang 23.1.5 | C, avr-gcc 7.3 |
| --- | --- | --- | --- |
| Blink | 206 | 202 (1.02) | 172 |
| Serial echo | 398 | 360 (1.11) | 314 |

`tests/boards.rs` holds both to 1.3 times the C of Clang (SC-002). The downloads of SC-006: the ESP32-S3 has 72 MB on Linux, 39 MB on macOS and 99 MB on Windows; the Uno has 1 MB on Linux and macOS and 38 MB on Windows.

**R7. Reading the trap of the Uno.** QEMU's control protocol (QMP), over a local socket, reads two bytes of the memory of the chip while it runs: 0 before the trap, and its number after. `grizzly run` uses that, with the standard library of Rust only.

**R8. Constants on the Uno.** Program memory and working memory have separate addresses. Clang reads a `__flash` table with `lpm`. A slice or a `str` is one pointer, and cannot say in which memory it points, so a constant given as a slice is copied to working memory at the start, as in C. Two kinds of slice would go into every signature of the library.

**R9. The stack.** `-fstack-usage` works in both compilers, so the sum of ADR-0058 serves `main`. On the Xtensa each frame has at least 32 bytes.

**R10. The emulators.** Espressif's QEMU is 16 MB on Linux, 4 MB on macOS and 36 MB on Windows, downloaded from Espressif with a pinned hash, because it is GPL and we do not redistribute it. On Linux it asks for SDL2, pixman, slirp and PulseAudio of the system, which a small server does not have: the error names the packages. `qemu-system-avr` comes from the system (`apt`, `brew`, the installer of QEMU on Windows).

**R11. What the compiler assumes of a computer.** `IntTy::bits` takes `usize` as 64 bits, `emit/expressions.rs` casts every position to `uint64_t`, and `grz_rt.h` includes `stdio.h` and `errno.h`. The generated C does not compile today for either chip. The runtime of a board is the part of `grz_rt.h` with the checks, without the part with files, console and heap.
