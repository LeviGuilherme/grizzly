# Templates and interfaces

## Templates

{{grammar generic_params generic_param generic_args generic_arg}}

r[template.parameter]
A struct, a function or an interface with names between `<` and `>` is a template. `T` stands for a type, and `usize N`, or another integer or `bool`, for a value known at compile time.
@ 18: etapa-4/pass/p01 etapa-4/pass/p13 etapa-4/pass/p61

r[template.argument]
A template takes as many arguments as it has parameters (`E0205`): a type for a type (`E0103`), and for a value a number, a parameter or the name of a constant, also of another module, of its type (`E0205`).
@ 18: etapa-4/fail/f07 etapa-4/fail/f08 etapa-5/pass/p01 etapa-5/fail/f07

r[template.same]
Two uses with the same arguments are one type.
@ 18: etapa-4/pass/p10 etapa-4/pass/p12 etapa-4/fail/f11

r[template.deduce]
The arguments of a function are deduced from those of the call and from the type expected of its result. When they are not written and cannot be deduced, or when two arguments disagree, the call is `E0205`.
@ 18: etapa-4/pass/p02 etapa-4/pass/p03 etapa-4/pass/p61 etapa-4/pass/p62 etapa-4/fail/f01 etapa-4/fail/f09 etapa-4/fail/f17

r[template.written]
They may be written, as in `pick<u32>(...)`, and only for a template (`E0201`).
@ 18: etapa-4/pass/p02 etapa-4/fail/f15

r[template.copy]
The compiler makes one version of the template for each list of arguments.
@ 18: etapa-4/pass/p09 etapa-4/pass/p10

r[template.depth]
A template that needs versions of itself without end is refused at 64 levels (`E0707`).
@ 18: etapa-4/fail/f03 etapa-6/fail/f113 etapa-6/fail/f124

r[template.condition]
`where` with a condition on the parameters of value refuses the arguments that do not meet it (`E0703`).
@ 18: etapa-4/pass/p01 etapa-4/fail/f02 etapa-4/fail/f16 etapa-5/fail/f02 etapa-5/fail/f06

r[template.checked]
A template is checked once, for every argument: it uses of a `T` only what its bounds promise (`E0701`).
@ 18: etapa-4/fail/f19 etapa-4/fail/f30 etapa-4/fail/f112 etapa-6/fail/f73 etapa-6/fail/f86

r[template.move]
A `T` without the bound `Copy` is moved, and not copied (`E0503`). `take(place)` gives the value of a place and leaves its zero value there.
@ 18: etapa-4/pass/p05 etapa-4/pass/p11 etapa-4/pass/p22 etapa-4/fail/f33 etapa-4/fail/f113

r[template.take]
`take` shall not be used on a type without zero value (`E0212`). A place left by a resource is empty.
@ 18, 24: etapa-4/pass/p05 etapa-4/fail/f06 etapa-5/fail/f51 etapa-6/fail/f37 etapa-6/pass/p49

r[template.method]
A function of a template may have parameters of its own, and a `where` that bounds those of the type: it is then only of the versions that meet it (`E0702`).
@ 18: etapa-4/pass/p67 etapa-6/pass/p18 etapa-4/fail/f25 etapa-4/fail/f112

r[template.type-function]
A function of a template that does not take the value is called on the type with its arguments, as in `Pair<u32>.of(7)`.
@ 18: etapa-4/pass/p01

r[template.reference]
A version whose argument is a reference is one, and follows its rules.
@ 18: etapa-4/pass/p46 etapa-4/fail/f73 etapa-4/fail/f74

## Interfaces

{{grammar interface_decl bounds}}

r[interface.declare]
`interface` names a list of functions, with `Self` for the type that has them.
@ 18: etapa-4/pass/p14

{{grammar implements extend_decl}}

r[interface.meet]
A type meets an interface when it declares it after its name and has each of its functions, with the same signature (`E0704`). Functions with the same names are not enough.
@ 18: etapa-4/pass/p14 etapa-4/fail/f21 etapa-4/fail/f20 etapa-6/fail/f64 etapa-6/fail/f67

r[interface.extend]
`extend Type : Interface { ... }` declares it for a type that exists, in the module of the type or of the interface and in no other (`E0706`).
@ 18: etapa-4/pass/p16 etapa-4/pass/p17 etapa-4/pass/p47 etapa-4/fail/f23

r[interface.once]
A type declares an interface once (`E0102`), also with other arguments (`E0705`), and not two interfaces that ask for a function of the same name (`E0705`).
@ 18, 22: etapa-4/fail/f24 etapa-4/fail/f22 etapa-6/fail/f65 etapa-6/fail/f66

r[interface.condition]
`struct Pair<T> : Show if T: Show` meets the interface only when the condition holds.
@ 18: etapa-4/pass/p18 etapa-4/pass/p21

r[interface.bound]
`T: A + B` asks that the argument meet both interfaces (`E0702`).
@ 18: etapa-4/pass/p14 etapa-4/pass/p16 etapa-4/fail/f20 etapa-4/fail/f31 etapa-4/fail/f39 etapa-6/fail/f70

r[interface.parameter]
An interface may have parameters, which are given where it is declared and asked for, as many as it has (`E0205`).
@ 22: etapa-6/pass/p17 etapa-6/pass/p19 etapa-6/fail/f68 etapa-6/fail/f69

r[interface.given]
A function of an interface with a body is given to every type that meets it, and uses only what the interface asks for (`E0701`). A type may write its own, with the same signature.
@ 22: etapa-6/pass/p17 etapa-6/pass/p20 etapa-6/fail/f73 etapa-6/fail/f74 etapa-6/fail/f76

r[interface.operators]
`==` and `!=` call `eq` of `Eq`, `<`, `<=`, `>` and `>=` call `less` of `Ord`, and `+`, `-` and `*` call `add`, `sub` and `mul` of `Add`, `Sub` and `Mul`.
@ 18: etapa-4/pass/p15 etapa-4/pass/p21 etapa-4/fail/f19

r[interface.show]
A type is written by `{}` when it meets `Show` (`E0201`). Numbers, letters, `bool` and texts do.
@ 18: etapa-4/pass/p18 etapa-6/pass/p77 etapa-6/fail/f46 etapa-6/fail/f47

r[interface.derived]
`Eq`, `Hash` and `Copy` are met without a declaration by a struct or an enum when all its parts meet them. Two equal values have the same hash during one run.
@ 18: etapa-4/pass/p21 etapa-4/pass/p32 etapa-4/fail/f40

r[interface.promise]
`Zero`, `Copy` and `Linear` ask for no function.
@ 18, 24: etapa-4/pass/p08 etapa-6/pass/p51

## One version for every type

r[interface.dyn]
`ref dyn I` and `const ref dyn I` refer to a value of any type that meets the interface `I` (`E0702`), and a call chooses the function of that type while running. `dyn I` is not a type without the reference (`E0103`).
@ 18: etapa-4/pass/p19 etapa-4/pass/p42 etapa-4/fail/f27 etapa-4/fail/f29 etapa-6/fail/f71

r[interface.dyn.call]
By a `dyn`, only the functions that take the value by reference and have no parameters of template are called (`E0207`). An interface that compares two values of the type has no `dyn` (`E0103`).
@ 18, 22: etapa-4/pass/p47 etapa-4/fail/f26 etapa-6/fail/f72

r[interface.dyn.reference]
It is a reference: one that only reads does not change the value nor become one that does (`E0502`, `E0505`), and it does not outlive its origin.
@ 18: etapa-4/fail/f28 etapa-4/fail/f32 etapa-4/fail/f56 etapa-4/fail/f62 etapa-4/fail/f63 etapa-4/fail/f93 etapa-4/fail/f94
