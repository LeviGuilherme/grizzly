# Structs

{{grammar struct_decl member}}

r[struct.type]
`struct` declares a type with named fields, each of a type of its own. Its name starts with a capital letter. Two structs are two types, also with the same fields.
@ 8: etapa-1/pass/p05 etapa-2/pass/p02

r[struct.self]
A struct shall not contain itself, through any number of fields, arrays and optionals (`E0201`).
@ 8: etapa-5/fail/f52

r[struct.literal]
`{ .field = value, ... }` is a value of the struct expected there, and the fields that are left out have their zero value. A field is always given by its name (`E0002`), and the name shall be of a field (`E0207`).
@ 8: etapa-1/pass/p05 etapa-1/fail/f17 etapa-1/fail/f09

r[struct.expected]
A value in braces takes the type expected where it is, which shall be known (`E0201`).
@ 8: etapa-2/pass/p02 etapa-4/fail/f41

{{grammar field_init}}

r[struct.zero]
`{}` has every field zero. A type has no zero value when it is a resource that is opened or made, such as a file, a handle, a function or a reference that is not a slice, when it is a range without the zero, and when it contains one of these. `{}` for such a type, and a field of it that is left out, are `E0212`.
@ 8, 10, 12, 22: etapa-6/pass/p09 etapa-4/fail/f110 etapa-6/fail/f12 etapa-6/fail/f13 etapa-6/fail/f14 etapa-6/fail/f15 etapa-6/fail/f16 etapa-6/fail/f35 etapa-6/fail/f36 etapa-6/fail/f171 etapa-6/fail/f172 etapa-5/fail/f50 etapa-3/fail/f28

r[struct.zero.optional]
The zero value of an optional is `none`, so an optional of a type without zero has one.
@ 8, 10: etapa-6/pass/p09

r[struct.field]
`value.field` is the field, a place that is read, assigned and lent as a variable. The field shall exist (`E0207`).
@ 8: etapa-1/pass/p05 etapa-1/fail/f09 etapa-2/fail/f13

r[struct.constant]
No field of a constant changes (`E0208`).
@ 8: etapa-2/fail/f06 etapa-1/fail/f10

r[struct.copy]
A struct is copied when every field is plain data, and is moved otherwise.
@ 8: etapa-2/pass/p02 etapa-6/fail/f57 etapa-6/fail/f212

r[struct.equal]
`==` is true when every field is equal, an array inside being compared element by element. A struct with a field that has no comparison, such as a function or a resource, has none (`E0201`).
@ 8: etapa-2/pass/p02 etapa-2/pass/p06 etapa-4/fail/f111 etapa-4/pass/p21

r[struct.table]
A constant array of structs is a table made by the compiler.
@ 8: etapa-2/pass/p02 etapa-5/pass/p04

r[struct.own-field]
A struct shall not keep a reference to a field of itself, nor receive a value that refers to what it replaces (`E0509`).
@ 8: etapa-2/fail/f18 etapa-6/pass/p46 etapa-6/fail/f119

r[struct.private]
A field is known only in the module of the struct, unless it is `pub` (`E0303`).
@ 8, 13: etapa-1/pass/p08 etapa-1/fail/f19

## Functions of a type

r[method.declare]
A function inside a struct or an enum belongs to the type. When its first parameter is the type, it is a **method**, and is called on a value with a dot, which is its first argument. Otherwise it is called on the name of the type, as in `Time.from_minutes(750)`.
@ 8: etapa-2/pass/p02 etapa-6/fail/f75

r[method.receiver]
What is before the dot is lent or copied as the first parameter says. The dot gives the `&` of a `ref` one, and the value shall then be one that may change (`E0208`, `E0505`).
@ 8: etapa-2/pass/p02 etapa-2/fail/f06 etapa-6/fail/f111

r[method.only]
A method is called only with a dot (`E0101`), and a function outside a type only by its name (`E0207`).
@ 8: etapa-2/fail/f11 etapa-1/fail/f26

r[method.self]
`Self` is the type inside its own declaration.
@ 8: etapa-2/pass/p02 etapa-4/pass/p14

r[method.name]
A field and a function of the same type shall not have the same name, and two functions shall not either (`E0102`). Two types may each have a function of one name.
@ 8: etapa-2/fail/f12 etapa-2/pass/p02 etapa-6/fail/f74
