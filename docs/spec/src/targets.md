# Targets

A **target** is what a program is compiled for: the computer (`host`), or a chip with no operating system, `esp32s3` or `atmega328p` (the chip of the Arduino Uno). A **board** here is either of the two chips.

r[target.name]
The target is the one of `--target`, or the first of `target` or `targets` in the project file, or `host`. A project file shall name only targets that exist (`E0306`).
@ 34: none, a project file and an option of the command are not a program: `tests/boards.rs` and the tests of `src/project.rs` hold it

r[target.modules]
A program for a board shall not use `std.io`, `std.fs`, `std.process` or `mem.heap`, nor, in this version, `std.task`, `std.sync` or `std.time`, and a program for the computer shall not use `std.hardware` (`E0305`). An `import` alone is not a use, and neither is the name `io.Writer`.
@ 29, 31: etapa-8/fail/f01 etapa-8/fail/f02 etapa-8/fail/f03 etapa-8/fail/f04

r[target.usize]
`usize` has 64 bits on a computer of 64 bits, 32 on the ESP32-S3 and 16 on the ATmega328P. Its operations overflow at that size.
@ 4: etapa-8/pass/p01 etapa-8/pass/p02 etapa-8/trap/t01

r[target.usize.constant]
A constant and the length of an array shall fit in the `usize` of the target (`E0214`), and the bytes of an array too (`E0703`).
@ 4: etapa-8/fail/f07 etapa-8/fail/f08

r[target.usize.from-u32]
A `u32` becomes a `usize` on its own only where `usize` has 32 bits or more. Elsewhere it shall be written `usize(n)` (`E0202`).
@ 4: etapa-8/fail/f09 etapa-8/pass/p01 etapa-8/pass/p02

r[target.main]
On a board `main` shall not return, since nothing is there to return to (`E0206`), and shall not have parameters (`E0305`).
@ 29: etapa-8/fail/f05 etapa-8/fail/f06

r[target.main.stack]
The stack of `main` on a board is calculated as the one of a task. It shall be possible to calculate, and shall fit in the working memory that the variables of the program leave (`E0512`).
@ 30: none, only a build knows the size: `tests/boards.rs` holds it

r[target.trap]
A trap on the ESP32-S3 writes its message to serial port 0 and stops the chip. On the ATmega328P it stops the chip and leaves a number in memory, from which `grizzly run` writes the same message.
@ 29, 30: etapa-8/trap/t01

r[target.constants]
A constant gives the same value wherever it is kept. On the ATmega328P one that the program reads only by position takes no working memory.
@ 30: etapa-8/pass/p09
