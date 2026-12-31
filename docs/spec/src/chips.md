# Chips that a package describes

A **chip package** is a dependency whose project file has `[target]`. Its name is the name of a target.

r[chip.package]
`target`, `targets` and `--target` may name a chip package of the program. A name in the project file that is neither a target of `grizzly` nor a dependency with `[target]` is `E0306`, and one of `--target` is refused by the command. A package with `[target]` and no other target is checked for its own chip. A dependency that describes another chip than the target of the program is `E0307`.
@ 30: etapa-8/fail/f130 etapa-8/fail/f134

r[chip.fields]
`[target]` shall have `arch`, `cpu`, `os`, `pointer_bits` and `link_script`, and may have `c_flags`, `c_sources` and `run`. `os` is `none`, and `pointer_bits` is the one of the processor. A field that is missing, is unknown or has another value is `E0306`.
@ 30: etapa-8/fail/f128 etapa-8/fail/f129

r[chip.processor]
`arch` is `arm32`, `arm64`, `riscv32`, `riscv64`, `x64` or `xtensa`. Any other is `E0306`. `std.target` gives the values of the package, and `usize` has `pointer_bits` bits.
@ 30: etapa-8/fail/f128

r[chip.struct]
The `lib.grz` of a chip package shall have a `pub struct Chip` that is a `hardware.Chip` (`E0305`). Its fields shall have a zero (`E0305`): the program keeps one value of it, which starts with every field at zero.
@ 30: etapa-8/fail/f133 etapa-8/fail/f136

r[chip.scheduler]
A program that uses tasks, channels, `std.time` or `hardware.wait_until` needs a `Chip` that is a `hardware.Scheduler`, and one that uses `task.interrupt` needs one that is also a `hardware.Interrupts` (`E0305`).
@ 30: etapa-8/fail/f131 etapa-8/fail/f132

r[chip.never-waits]
The functions of these three interfaces, and what they call, shall not wait (`E0803`).
@ 30: etapa-8/fail/f135

r[chip.start]
The start of the package calls `grz_board_main`, on the stack between `grz_stack_low` and `grz_stack_top` of its linker script. Its vectors call `grz_interrupt` with the number of the interrupt and the address of the stack that was running, and go on with the stack that it returns. A symbol that the program needs and the package does not define is an error of the build, with its name.
@ 30: none, only a build shows it: `tests/chips.rs` holds it

r[chip.run]
`grizzly run` calls the program of `run` with the path of the executable, and ends with its code, which is 101 after a trap. Without `run` the program only builds.
@ 30: none, it is a command: `tests/chips.rs` holds it

r[chip.same]
Every other rule of this part is the one of a board: `main` does not return, a stack is calculated, and no check is turned off. A trap writes its message with `write`, calls `on_trap`, and then `end` with 101. A trap inside `write` ends the program with no message.
@ 30: none, only a run shows it: `tests/chips.rs` holds it
