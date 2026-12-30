# Registers

r[register.access]
`Reg<T>` has `read()` and `write(value)`, and `ReadReg<T>` only `read()` (`E0205`). Each call is one access to the hardware, of the size of `T`, which is never removed, repeated, nor put in another order with other accesses.
@ 29, 30: etapa-8/pass/p06 etapa-8/pass/p07 etapa-8/fail/f21

r[register.type]
The type of a register shall be `u8`, `u16` or `u32` (`E0205`).
@ 30: etapa-8/fail/f20

r[register.value]
A register has no zero value, so a value that holds one shall not be made (`E0212`), and it shall not be copied nor moved (`E0503`).
@ 29: etapa-8/fail/f22 etapa-8/fail/f23

r[register.at]
`@at(offset)`, before a field of a struct, puts it at that number of bytes from the start of the struct. A field without it follows the one before, at its alignment. The attribute shall be on a field of a struct, have a constant number, and the type of the field shall have a known format (`E0217`).
@ 29: etapa-8/pass/p08 etapa-8/fail/f24 etapa-8/fail/f25 etapa-8/fail/f26

r[register.at.overlap]
Two fields shall not share a byte, and an offset shall be a multiple of the alignment of its field (`E0802`).
@ 29: etapa-8/fail/f27 etapa-8/fail/f28 etapa-8/fail/f29

r[register.address]
`hardware.at(address)` is an `unsafe` function that gives a `ref T` to what is at the address (`E0801` without the word). `T` is the type of the place that receives it, which shall say it.
@ 29: etapa-8/fail/f30 etapa-8/fail/f31 etapa-8/pass/p06 etapa-8/pass/p07

r[register.address.once]
Two calls of `hardware.at` in one program shall not have the same constant address (`E0501`).
@ 29: etapa-8/fail/f32
