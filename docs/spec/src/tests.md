# Tests

r[attribute.place]
An attribute has its place, its arguments and what it is written on. Elsewhere it is `E0217`. Appendix D has the list.
@ 20, D: etapa-3/fail/f35 etapa-4/fail/f34 etapa-4/fail/f52

r[attribute.library]
Some attributes are of the library only, and `E0217` in a program.
@ D: etapa-4/fail/f52 etapa-6/fail/f224 etapa-6/fail/f225

r[test.form]
A function marked `@test` is a test. It takes nothing and returns `void` or `void!E` (`E0217`).
@ 20: etapa-3/test/t01 etapa-3/fail/f36 etapa-3/fail/f39

r[test.run]
`grizzly test` runs each test apart from the others. A trap or a failure in one does not reach another.
@ 20: etapa-3/test/t01 etapa-3/test/t02 etapa-3/test/t04

r[test.fail]
A test fails when it traps or returns an error, and passes when it reaches its end.
@ 20: etapa-3/test/t02 etapa-3/test/t03

r[test.assert]
`assert(condition)`, with or without a text, traps with `panic` when the condition is false. It is used in any function.
@ 20: etapa-3/pass/p17 etapa-3/trap/t07 etapa-3/test/t02

r[test.trap]
`@trap(kind)` before `@test` makes a test that passes only when it traps with that kind, one of those of Appendix C (`E0217`).
@ 20: etapa-3/test/t04 etapa-3/fail/f37 etapa-3/fail/f38 etapa-3/fail/f40

r[test.out]
A test, and what only tests use, is checked with the program and is not in what `grizzly build` makes.
@ 20: etapa-3/pass/p18

r[test.choose]
A text after the package runs the tests whose name has it. `--list` writes the names and runs none.
@ 20: etapa-3/test/t05 etapa-3/test/t06

r[test.folder]
Each file of the folder `tests` of a package is a module apart, which imports the package by its name, sees what is `pub` in it and may import its dependencies, but not those of these. Only `grizzly test` reads the folder.
@ 20: etapa-5/test/t04 etapa-5/test/t05 etapa-5/test/t06 etapa-5/test/t07 etapa-5/test/t11 etapa-5/test/t12 etapa-5/pass/p24

r[test.folder.name]
Such a file shall not have the name of a module of the package, nor of the package (`E0102`).
@ 20: etapa-5/test/t08

r[test.own]
The tests of a dependency are not run with those of the package.
@ 20: etapa-5/test/t01

r[test.bytes]
A test may take one `const u8[]`, and nothing else (`E0217`). It runs once with no bytes and once with each input saved in `tests/inputs/` and its name, and has no `@trap` (`E0217`).
@ 20: etapa-5/test/t09 etapa-5/test/t10 etapa-5/fail/f47 etapa-5/fail/f48

r[test.examples]
An example in a documentation comment, which is text indented by four spaces, is a test of the package.
@ 33: etapa-5/test/t02 etapa-5/test/t03
