# Known at compile time

A value is **known** when the compiler has it: a literal, a constant, or an operation over known values. What is known decides what enters the program, and the rest of the program never pays for it.

r[known.condition]
A condition is known when it is made of literals, constants, the constants of `std.target` and `std.build`, the options of the package, and values of the template it is in, with operators and with calls (`eval.condition`). `a && b` is known when `a` is known and false, and `a || b` when `a` is known and true.
@ 31, 32: etapa-8/pass/p10

r[known.if]
An `if` with a known condition keeps one side. The other gives no code, is not checked for types, ownership or target, and does not count for the paths of the function. A `while` with a known condition keeps its body.
@ 31, 32: etapa-8/pass/p10 etapa-8/fail/f34 etapa-8/fail/f36

r[known.switch]
A `switch` over a known value keeps the first case that takes it, as the `if` keeps a side. It shall still cover every value (`E0601`).
@ 32: etapa-8/pass/p11 etapa-8/fail/f35

r[known.names]
In what is left out, a name shall be of something that exists: a variable, a parameter, an item, a module or an item of a module (`E0101`, `E0103`). Fields and methods need a type, and are not looked up.
@ 31: etapa-8/fail/f33

r[known.module]
A module whose uses were all left out does not enter the program: it gives no code, and only its names are checked. A single use that stays keeps the whole module.
@ 31: etapa-8/pass/p12 etapa-8/pass/p15 etapa-8/fail/f37

r[known.template]
Inside a template, what depends on a parameter is known in each copy, and each copy keeps a side of its own. A side that depends on a type is checked in each copy: in the template on its own, only its names are looked up. What does not serve there is an error at the use of the template (`E0702`).
@ 32: etapa-8/pass/p14 etapa-8/pass/p32 etapa-8/pass/p33 etapa-8/fail/f67 etapa-8/fail/f70

r[known.target]
`std.target` has `os`, `arch`, `endian`, `pointer_bits` and `name` of the target.
@ 32: etapa-8/pass/p11 etapa-8/pass/p12 etapa-8/pass/p13

r[known.build]
In `std.build`, `debug` is true without `--release`, `release` is true with it, and `test` is true under `grizzly test`. `grizzly check` has `debug`. No check of the language depends on them.
@ 32: etapa-8/pass/p10
