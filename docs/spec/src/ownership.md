# Ownership and references

## Owners

r[owner.one]
A value has one owner: the variable, the field or the element that holds it. The value ends when its owner does, and a variable ends with its block.
@ 6: etapa-2/pass/p03 etapa-6/pass/p28

r[owner.plain]
A type made only of numbers, `bool`, letters, texts seen through a `str` and other plain types is plain data. Assigning, passing and returning it copy it.
@ 6: etapa-2/pass/p02 etapa-1/pass/p05

r[owner.resource]
A type that is cleaned up at the end of its life, such as a file, and a type that contains one, is a resource. Assigning, passing and returning it move it, and the variable that had it shall not be used after that (`E0503`).
@ 6, 8: etapa-2/pass/p03 etapa-2/fail/f07 etapa-4/fail/f12 etapa-6/fail/f132 etapa-3/fail/f09

r[owner.moved.path]
A variable that was moved on one path to a point is moved at that point, also by an earlier turn of a loop.
@ 6: etapa-2/fail/f07 etapa-6/fail/f168 etapa-6/fail/f166

r[owner.moved.again]
A variable that was moved may receive another value, and is then used again.
@ 6: etapa-2/pass/p03

r[owner.inside]
A resource shall not be moved out of a field, an element, a reference or a value that closures refer to (`E0503`). `mem.take` leaves the zero value there and gives what was in it.
@ 6, 16: etapa-4/pass/p05 etapa-4/fail/f113 etapa-5/fail/f38 etapa-5/pass/p16 etapa-6/fail/f29 etapa-6/pass/p49

r[owner.end.order]
The variables of a block end in the reverse of the order in which they were declared.
@ 6, 24: etapa-6/pass/p47

r[owner.once]
A resource is cleaned up once: by its owner, or not at all after it was moved.
@ 6: etapa-2/pass/p03 etapa-3/pass/p06 etapa-4/pass/p11

r[owner.unnamed]
A value that no variable holds and to which something refers lasts to the end of the block.
@ 6: etapa-6/pass/p28 etapa-6/fail/f120

## Parameters

r[reference.parameter]
A parameter `ref T` is the variable of the caller, which the function reads and changes. A parameter `const ref T` is the variable of the caller, which it only reads (`E0505`).
@ 6: etapa-2/pass/p02 etapa-2/pass/p01 etapa-5/fail/f32 etapa-6/fail/f221

r[reference.mark]
What a `ref` parameter changes is written with `&` in the call, and nothing else is (`E0502`). The same mark goes where a `ref` or a slice that changes its elements is returned, kept in a variable or put in a field.
@ 5, 6: etapa-2/pass/p01 etapa-2/fail/f01 etapa-2/fail/f02 etapa-2/fail/f16 etapa-5/fail/f33 etapa-5/fail/f34 etapa-6/fail/f108 etapa-8/fail/f82

r[reference.constant]
A constant shall not be lent to be changed (`E0208`), and a `const ref` shall not either (`E0505`).
@ 6, 8: etapa-2/fail/f06 etapa-5/fail/f32 etapa-6/fail/f44 etapa-6/fail/f45 etapa-5/fail/f35

## Slices

r[slice.type]
`T[]` is a slice: the place of the first element and how many there are. It owns no element. `const T[]` only reads them, and `T[]` also changes them. Both have `.len()`.
@ 6: etapa-2/pass/p02 etapa-5/pass/p05 etapa-4/pass/p65

r[slice.make]
`a[i..j]` is a slice of the elements from `i` to before `j` of an array, a slice or a list, and only reads. `&a[i..j]` also changes them, and shall not be given to what only reads (`E0502`).
@ 6: etapa-2/pass/p02 etapa-2/fail/f16

r[slice.range]
The ends of the range are `usize` (`E0202`, `E0203`). A range that passes the end, or ends before it starts, is `E0401` when the compiler knows the numbers, and traps with `bounds` otherwise.
@ 6: etapa-2/fail/f09 etapa-2/fail/f17 etapa-2/trap/t02 etapa-4/trap/t05 etapa-6/trap/t05

r[slice.index]
`s[i]` and `for (x in s)` work as in an array. A position that the slice does not have traps with `bounds`.
@ 6: etapa-2/pass/p02 etapa-2/trap/t01

r[slice.write]
What is read through a `const T[]` shall not be changed (`E0505`).
@ 6: etapa-2/fail/f10

r[slice.parameter]
A parameter shall be `const T[]` or `ref T[]`, and not `T[]` alone (`E0201`). It takes an array, a slice or a list.
@ 6: etapa-2/pass/p02 etapa-2/fail/f05 etapa-4/pass/p62

r[slice.array]
An array is accepted where a slice that reads is expected, and is then all its elements.
@ 6: etapa-2/pass/p02 etapa-4/pass/p62

r[slice.const]
In a type, `const` goes only before a slice or `ref` (`E0002`).
@ 6: etapa-5/fail/f11

## Text

r[str.type]
A `str` is a slice of bytes that only reads and whose bytes are always valid UTF-8. Its length, its positions and its `for` count bytes. Its bytes shall not be changed (`E0505`, `E0201`).
@ 6: etapa-6/pass/p01 etapa-6/fail/f09 etapa-6/fail/f128

r[str.bytes]
A `str` is accepted where a `const u8[]` is expected. Bytes are not accepted where a `str` is (`E0202`), nor written as text (`E0201`).
@ 6: etapa-6/pass/p01 etapa-6/fail/f01 etapa-6/fail/f02 etapa-6/fail/f03 etapa-6/fail/f04 etapa-6/fail/f08 etapa-6/fail/f11

r[str.check]
`str.from_utf8(bytes)` gives the text of the bytes or the error `ParseError.Invalid`, and `str.utf8_prefix(bytes)` the longest beginning that is text and cuts no letter. Neither copies.
@ 6: etapa-6/pass/p03 etapa-6/pass/p04 etapa-6/pass/p05 etapa-6/pass/p06 etapa-6/pass/p26

r[str.cut]
A part of a `str` is a `str`, and shall not begin or end inside a letter. Such a cut is `E0402` when the compiler knows the text and the positions, and traps with `utf8` otherwise.
@ 6: etapa-6/pass/p02 etapa-6/fail/f05 etapa-6/fail/f06 etapa-6/fail/f07 etapa-6/trap/t01 etapa-6/trap/t02 etapa-6/trap/t03 etapa-6/trap/t04

## References

r[reference.type]
`ref T` and `const ref T` may be the result of a function, the type of a variable of a function and the type of a field. They are not the type of an element, of a constant, of an argument of a template or of a value inside another type (`E0201`, `E0103`).
@ 6: etapa-5/pass/p12 etapa-5/fail/f27 etapa-5/fail/f28 etapa-4/fail/f55 etapa-8/pass/p46

r[reference.place]
A reference names one place for its whole life. Assigning to it changes what is in the place.
@ 6: etapa-5/pass/p12 etapa-5/pass/p14 etapa-5/pass/p26 etapa-5/pass/p19

r[reference.value]
A reference always refers to a value: a field that is one shall be given (`E0212`).
@ 6: etapa-6/fail/f16 etapa-8/fail/f82

r[reference.optional]
`ref? T` and `const ref? T` are references that may be `none`. They are not the type of a parameter (`E0201`).
@ 6, 10: etapa-5/pass/p17 etapa-5/fail/f26

r[reference.copy]
A value read through a reference is copied when it is plain data, and is not moved otherwise (`E0503`).
@ 6: etapa-5/pass/p16 etapa-5/pass/p25 etapa-5/fail/f38

## What a reference refers to

A slice, a `str`, a `ref`, a closure that refers to variables and a value that holds one of these are called references below. The **origin** of a reference is the variable or the parameter in which the data is.

r[reference.outlive]
A reference shall not be used after the end of its origin, nor returned by the function in which the origin is a variable or a parameter passed by value, nor kept in something that lasts longer (`E0504`).
@ 6: etapa-2/fail/f14 etapa-5/fail/f09 etapa-5/fail/f29 etapa-5/fail/f30 etapa-5/fail/f37 etapa-4/fail/f83 etapa-4/fail/f85 etapa-4/fail/f87 etapa-4/fail/f88 etapa-4/fail/f89 etapa-4/fail/f90 etapa-7/fail/f08

r[reference.outlive.unnamed]
A value with no name is such an origin, and ends with the block.
@ 6: etapa-6/pass/p28 etapa-6/fail/f120

r[reference.frozen]
While a reference that reads is to be used again, its origin shall not be changed, moved or lent to be changed (`E0501`).
@ 6: etapa-2/fail/f08 etapa-5/fail/f36 etapa-5/fail/f41 etapa-5/fail/f42 etapa-6/fail/f115 etapa-6/fail/f145 etapa-8/fail/f95 etapa-8/fail/f104

r[reference.locked]
While a reference that changes its origin is to be used again, the origin shall not be read, changed or lent (`E0501`).
@ 6: etapa-5/fail/f39 etapa-4/fail/f57 etapa-8/fail/f83 etapa-8/fail/f94

r[reference.last-use]
A reference is in use until the last place where it may be used, and not until the end of the block. In a loop, a use in the next turn counts.
@ 6: etapa-2/pass/p01 etapa-5/pass/p15 etapa-5/pass/p18 etapa-4/pass/p49 etapa-8/pass/p53 etapa-5/pass/p21 etapa-8/pass/p57

r[reference.call]
Two arguments of a call shall not refer to the same place when one of them is lent to be changed (`E0501`).
@ 6: etapa-2/fail/f08 etapa-4/fail/f99

r[reference.fields]
Two fields of a struct are two places, and may be lent to be changed at the same time. Two elements of an array are the same place.
@ 8: etapa-2/pass/p02 etapa-8/fail/f95 etapa-4/pass/p58

r[reference.expression]
The rules hold inside an expression: a part that refers to a place is in use until the whole is computed (`E0501`).
@ 6: etapa-6/fail/f117 etapa-6/fail/f118 etapa-6/fail/f121 etapa-6/fail/f122 etapa-6/fail/f123 etapa-7/fail/f53 etapa-7/fail/f54 etapa-7/fail/f55 etapa-7/fail/f56 etapa-7/pass/p41 etapa-7/pass/p42 etapa-7/pass/p43 etapa-7/pass/p44

r[reference.static]
A text written in the program and a constant have no origin, and a reference to one may be kept anywhere.
@ 6, 8: etapa-2/pass/p02 etapa-6/pass/p15

r[reference.holder]
A struct, an enum, an array, an optional or a collection with a reference inside follows the rules of the reference, with the origin of each part.
@ 8: etapa-2/fail/f15 etapa-4/pass/p46 etapa-4/fail/f71 etapa-4/fail/f73 etapa-4/fail/f74 etapa-4/fail/f78 etapa-8/fail/f83 etapa-4/pass/p66

r[reference.copied-place]
A reference that was passed by `ref` may be made to refer to another place, and its origin is then the new one.
@ 6, 27: etapa-7/pass/p10

## What a function says of its references

{{grammar from from_item from_path}}

r[reference.result]
The origin of a reference that a function returns is every reference and every `ref` or `const ref` that it received, when it says nothing else.
@ 6, 18: etapa-5/pass/p13 etapa-5/pass/p20 etapa-4/fail/f68 etapa-5/fail/f08

r[reference.result.from]
`from(a, b)` after the parameters says that the result refers only to what `a` and `b` refer to, and `from(a.field)` to what that field does. A result that refers to something else is `E0506`.
@ 18: etapa-4/pass/p46 etapa-5/pass/p13 etapa-4/fail/f69 etapa-4/fail/f72 etapa-5/fail/f10 etapa-5/fail/f31

r[reference.store]
A function that keeps a reference it received in something that lasts after the call shall say so with `from(where: origin)` (`E0508`). Who calls it then has `origin` in use while `where` is.
@ 18: etapa-4/pass/p46 etapa-4/fail/f70 etapa-4/fail/f71 etapa-4/fail/f76 etapa-4/fail/f77 etapa-4/fail/f78 etapa-4/fail/f79 etapa-4/fail/f80 etapa-4/fail/f81 etapa-4/fail/f82 etapa-6/fail/f40

r[reference.from.name]
What `from` names shall be a parameter, or a field of one (`E0101`).
@ 18: etapa-4/fail/f75 etapa-4/fail/f84
