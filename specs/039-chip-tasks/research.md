# Research: Interrupts and tasks on the chip

R1 to R4 were built and run on Linux x86_64 on 2026-12-30, with hand-written C and assembly in the shape the runtime would have. No real board was used.

**R1. Interrupts on the ESP32-S3.** A table of vectors of our own, in the fast memory, serves the windows of registers and the interrupts. On an interrupt it saves the registers of the program on the stack of who was running, with the 16 bytes below the stack pointer where the window of the caller may be spilled, and calls a C function. In Espressif's QEMU 9.2.2 the serial port and the timer of the system (`SYSTIMER`) interrupt a program in recursion and in sums of `f32`, and both keep giving the right result.

**R2. Tasks on the ESP32-S3.** The same C function changes from one stack to another, so a task that never waits is stopped by the timer. `main` and three tasks, two that calculate without waiting and two that sleep, ran for a second with about 1,200 changes and no wrong result. With nobody ready, `waiti` stops the processor until the next interrupt: 254 stops in 300 ms with a tick of 1 ms. The library needs no tick when nobody is ready: it asks the timer for the next instant only.

**R3. Interrupts and tasks on the Uno.** Timer 1, the reception of the serial port, `sleep`, and `main` with three tasks whose stacks have 160 bytes, work in QEMU's `arduino-uno`. The whole test has 2,128 bytes of program memory. A change of task saves 18 registers. QEMU has no timer of 8 bits, so the library takes timer 1.

**R4. Memory given to the hardware.** The DMA controller of the ESP32-S3 copies from memory to memory in the emulator, and says how many bytes came. It is what tests `Loan` without a peripheral. The Uno has no such controller.

**R5. The scheduler of the computer does not serve.** `grz_sched.c` has 2,575 lines, for many threads, stacks that grow and stealing of work. A chip has one processor and one lock, which is to turn the interrupts off. A second file gives the functions of `grz_sched.h` that a chip needs. The emitter, the library in Grizzly and the checks of tasks are the same.

**R6. The stack of who is interrupted.** A handler runs on the stack of the task that was running, so each stack needs room for what the interrupt saves (256 bytes on the ESP32-S3, about 35 on the Uno) and for the largest handler. The sum of ADR-0058 adds both. The alternative, a stack only for handlers, saves memory with many tasks and costs instructions in every interrupt. It is measured in milestone 4, and the smaller one stays.

**R7. Target packages written by others need C.** The start, the memory map and the change of task are C or assembly in the package, and the functions of `hardware.Chip` have to call them. That is `import c` and `c_sources`, of plan 4.

**R8. The second processor.** It would ask for a lock between processors in every channel, a start of its own and a way to wake it. The rules of the language already serve for it. No program of the book needs it.
