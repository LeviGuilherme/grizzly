# Looking at a type

r[types.constants]
`T.name` is the text of the type as a program writes it. `T.kind` is a `Kind` of `std.types`, whose module does not have to be imported to ask for it. In a template they are known in each copy.
@ 32: etapa-8/pass/p32

r[types.is]
`T is Interface` is true when the type is one, by its declaration, by an `extend` or by the language. What follows `is` shall be an interface (`E0103`, `E0201`).
@ 32: etapa-8/pass/p33 etapa-8/fail/f68

r[types.lists]
`T.fields` is the list of the fields of a struct and `T.variants` the one of the variants of an enum, in the order they are written (`E0201` for another type). A list serves only for a `for` and for `len()` (`E0201`).
@ 32: etapa-8/pass/p31 etapa-8/pass/p35 etapa-8/fail/f68

r[types.visible]
Outside the module of a struct, `T.fields` has only its public fields. The module that counts is the one where `T.fields` is written.
@ 32: etapa-8/pass/p36

r[types.for]
A `for` over a list is written out while compiling: its body is there once for each field or variant, checked with it. `continue` goes to the next one and `break` past the last.
@ 32: etapa-8/pass/p30 etapa-8/pass/p31

r[types.field]
The name of the `for` is not a value (`E0201`). Over fields it has `name`, `label`, `skip` and `kind`; over variants `name` and, when no variant of the enum carries data, `value` (`E0201`, `E0207`).
@ 32: etapa-8/pass/p34 etapa-8/pass/p35 etapa-8/fail/f68

r[types.get]
`value.get(field)` is the field in place, of a value of the type whose fields are walked (`E0201`). `value.set(field, x);` is `value.get(field) = x;`, a statement.
@ 32: etapa-8/pass/p31 etapa-8/fail/f67 etapa-8/fail/f68

r[types.named]
`@named("text")` before a field gives its `label`, which is its name without it. `@skip` makes its `skip` true. They change nothing else. Two fields with the same label, an attribute twice, without its text or in another place are errors (`E0217`).
@ 32: etapa-8/pass/p34 etapa-8/fail/f69
