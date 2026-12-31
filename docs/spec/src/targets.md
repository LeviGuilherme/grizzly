# Targets

A **target** is what a program is compiled for: the computer (`host`), or a chip with no operating system, `esp32s3` or `atmega328p` (the chip of the Arduino Uno). A **board** here is either of the two chips. A package may describe [another chip](chips.md).

r[target.name]
The target is the one of `--target`, or `target` or the first of `targets` in the project file, or `host`. A project file shall name only targets that exist, and have `target` or `targets` and not both (`E0306`).
@ 31, 34: etapa-8/fail/f41 etapa-8/pass/p18

r[target.list]
`targets` is the list of what a package is made for. It shall name at least one target, and none twice (`E0306`). A `--target` outside the list is refused by the command.
@ 31: etapa-8/fail/f42 etapa-8/fail/f43 etapa-8/pass/p18

r[target.list.dependency]
A dependency that has a list shall have in it the target of the program (`E0307`). One without a list says nothing. The tests of a package that is only for a chip run on the computer with whatever it uses.
@ 31, 33: etapa-8/fail/f49 etapa-8/pass/p18

r[target.list.check]
`grizzly check --all-targets` checks the program once for each target of the list, and fails when one of the checks does.
@ 31: none, it is an option of the command: `tests/packages.rs` holds it

r[target.modules]
A program for a board shall not use `std.io`, `std.fs`, `std.process` or `mem.heap`, and a program for the computer shall not use `std.hardware` (`E0305`). An `import` alone is not a use, and neither is the name `io.Writer`.
@ 29, 31: etapa-8/fail/f01 etapa-8/fail/f02 etapa-8/fail/f03 etapa-8/fail/f137

r[target.modules.chip]
Each chip has a module with the name of its target, `esp32s3` or `atmega328p`, that comes with `grizzly`: its interrupts in `Irq`, its pins in `Gpio`, its `Watchdog` and the address of each. It shall be used only in a program for that target (`E0305`), and neither a module nor a package of the program shall have that name (`E0102`).
@ 30: etapa-8/fail/f88 etapa-8/fail/f89 etapa-8/pass/p49 etapa-8/pass/p50

r[target.modules.pin]
A pin that the chip does not have traps with `bounds`.
@ 30: etapa-8/trap/t09 etapa-8/trap/t10

r[target.modules.watchdog]
`start(limit)` of a `Watchdog` restarts the chip when `feed()` is not called again within the limit, rounded up to one that the chip counts. A limit past the longest one traps with `contract`.
@ 30: etapa-8/trap/t11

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
The stack of `main` on a board is calculated as the one of a task. It shall be possible to calculate, with room for the largest handler of an interrupt, and shall fit in the working memory that the variables of the program leave (`E0512`).
@ 30: none, only a build knows the size: `tests/boards.rs` holds it

r[target.trap]
A trap on the ESP32-S3 writes its message to serial port 0 and stops the chip. On the ATmega328P it stops the chip and leaves a number in memory, from which `grizzly run` writes the same message.
@ 29, 30: etapa-8/trap/t01

r[target.constants]
A constant gives the same value wherever it is kept. On the ATmega328P one that the program reads only by position takes no working memory.
@ 30: etapa-8/pass/p09
