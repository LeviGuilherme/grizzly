# Bits and the form of a struct

r[bits.struct]
`@as(T)` before a struct keeps all of it in one integer `T`, which shall be `u8`, `u16`, `u32` or `u64`. Each field of the struct shall have `@bits`, and `@bits` shall be only on a field of such a struct (`E0217`). The type of a field shall be an integer, `bool`, a type with a range or an enum with no data.
@ 30: etapa-8/pass/p37 etapa-8/pass/p41 etapa-8/fail/f78

r[bits.field]
`@bits(start, width)` keeps a field in `width` bits from the bit `start`, the lowest one being 0. The bits shall be inside the integer, and no bit shall be of two fields (`E0802`). The bits that no field names are zero.
@ 30: etapa-8/pass/p37 etapa-8/fail/f74

r[bits.value]
A value written to a field shall fit in its bits. One that is known shall fit (`E0214`), one of a type with more bits shall be converted (`E0202`), and a conversion checks the value and may trap with `convert`.
@ 30: etapa-8/fail/f75 etapa-8/pass/p37

r[bits.type]
Every value of a type with a range or of an enum shall fit in the bits of its field (`E0804`). In a struct that a register holds, the type shall have a value for every number of those bits (`E0804`), since the hardware may put any there.
@ 30: etapa-8/fail/f76 etapa-8/pass/p40

r[bits.reference]
A field with `@bits` has no address, and there shall be no reference to it (`E0802`).
@ 30: etapa-8/fail/f77

r[bits.register]
A register whose type is a struct with `@as` is read and written whole, in one access of the size of its integer.
@ 30: etapa-8/pass/p40

r[layout.packed]
`@packed` before a struct leaves no space between its fields. A field that its place does not align is read and written as any other, and there shall be no reference to it (`E0802`).
@ 30: etapa-8/pass/p38 etapa-8/fail/f77

r[layout.align]
`@align(n)`, before a struct or a field, gives it an alignment of `n` bytes. `n` shall be a constant power of two, and shall not be smaller than the alignment of the type (`E0802`).
@ 30: etapa-8/pass/p38 etapa-8/fail/f78

r[layout.once]
Each of these attributes shall be on what it is about, and at most once (`E0217`).
@ 30: etapa-8/fail/f78

r[layout.order]
Each integer of 16 bits or more has `to_be()` and `to_le()`, which give the number whose bytes in the memory of the target are in the order of the network or in the contrary one, and its type has `from_be(n)` and `from_le(n)`, which undo them. They give the same while compiling. An integer of 8 bits has none of them (`E0207`, `E0101`).
@ 30: etapa-8/pass/p39 etapa-8/fail/f79
