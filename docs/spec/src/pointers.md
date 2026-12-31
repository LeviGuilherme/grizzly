# Raw pointers

r[pointers.make]
`Ptr.to(&place)` of `std.pointer` gives a `Ptr<T>`, and `Ptr.to(place)` a `Ptr<const T>`, to a variable, or to the first element of an array or a slice. It shall be given a place (`E0201`). `Ptr.at(address)` gives the pointer to an address, and address zero is the trap `contract`.
@ 30: etapa-8/fail/f110 etapa-8/pass/p58 etapa-8/trap/t28

r[pointers.void]
`Ptr<void>` does not say what it reaches: it has no `read`, `write` or `offset` (`E0805`). `cast<U>()` gives the same address as a `Ptr<U>`, and is not `unsafe`.
@ 30: etapa-8/fail/f108 etapa-8/pass/p58

r[pointers.unsafe]
`read` and `write` are `unsafe` (`E0801`). `offset(n)` gives the pointer `n` elements ahead, and passing the last address is the trap `overflow`.
@ 30: etapa-8/fail/f105 etapa-8/pass/p58

r[pointers.const]
A `Ptr<const T>` has no `write` (`E0207`). A `Ptr<T>` serves where a `Ptr<const T>` is asked, and not the other way (`E0201`).
@ 30: etapa-8/fail/f106 etapa-8/fail/f107 etapa-8/pass/p58

r[pointers.missing]
A `Ptr<T>` is never null. A `Ptr<T>?` has the size of an address, its `none` is the null pointer of C, and it shall be tested before it is used (`E0602`).
@ 30: etapa-8/fail/f111 etapa-8/pass/p58

r[pointers.loan]
A pointer is no loan, and its type shall hold no reference (`E0205`).
@ 30: etapa-8/fail/f109

r[pointers.checks]
What a pointer may have changed is read again: no check is left out for what was known of it before.
@ 30: etapa-8/trap/t25 etapa-8/trap/t26 etapa-8/trap/t27
