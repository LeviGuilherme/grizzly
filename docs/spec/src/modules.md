# Modules and packages

## Modules

r[module.path]
The path of a module is the folders from the root of the package and its name, with dots between them: `util/text.grz` is `util.text`. A folder is not a module.
@ 13, 14: etapa-1/pass/p08 etapa-5/pass/p07

r[module.import]
`import a.b;` makes the module known by the last name of the path, and `import a.b as c;` by the name `c`.
@ 14: etapa-1/pass/p08 etapa-5/pass/p10

r[module.import.items]
`import a.b: X, Y;` also makes the items `X` and `Y` of the module known by their names alone. They shall exist in it (`E0101`).
@ 13, 14: etapa-4/pass/p04 etapa-4/fail/f13

r[module.import.name]
A name brought by an import shall not be in use in the module already (`E0102`).
@ 14: etapa-5/fail/f25

r[module.import.search]
The first name of a path is looked for among the modules and folders of the package, then among its dependencies, and then is `std`. A path that leads nowhere is `E0301`.
@ 14: etapa-5/pass/p08 etapa-5/fail/f24 etapa-1/fail/f16

r[module.import.meaning]
An import makes names known and does nothing else: it runs no code and changes the meaning of none.
@ 14: etapa-1/pass/p08

r[module.cycle]
Two modules may import each other.
@ 14: etapa-5/pass/p28

## What others see

r[module.private]
What a module declares is private to it, unless it is marked `pub`. A private item of another module shall not be used (`E0302`).
@ 13, 14: etapa-1/fail/f13 etapa-4/fail/f10 etapa-5/fail/f05 etapa-5/fail/f20 etapa-6/fail/f222

r[module.private.part]
A field and a function of a type are private in the same way, also of a `pub` type (`E0303`, `E0302`).
@ 13, 14: etapa-1/pass/p08 etapa-1/fail/f19

r[module.method]
Who imports a type has its `pub` functions with it.
@ 13: etapa-5/pass/p07 etapa-6/pass/p70

r[module.private.type]
The signature of a `pub` item shall have no private type (`E0302`). A function exported to C is `pub` for C, and may have one.
@ 14: etapa-5/fail/f53 etapa-5/fail/f54 etapa-5/pass/p29 etapa-8/fail/f125

r[module.zero]
A struct with private fields is made outside its module only by its functions, or with `{}` when it declares `Zero` (`E0304`). The same holds for what contains one, and for `take` of it.
@ 14: etapa-4/pass/p08 etapa-4/fail/f04 etapa-4/fail/f18 etapa-4/fail/f58

r[module.ref-struct]
A `pub struct` that holds references shall be declared `pub ref struct` (`E0507`). The mark changes nothing else, and a struct that is not `pub` may have it.
@ 14: etapa-4/pass/p07 etapa-4/fail/f05 etapa-6/fail/f48

r[module.c-name]
Two items of two modules may have one name, also in C.
@ 14: etapa-5/pass/p11

## Packages

r[package.kinds]
A package is a folder of modules: a program, with `main.grz`, or a library, with `lib.grz`. With a file `grizzly.toml` the modules are in its folder `src`, and without it in the folder itself.
@ 14: etapa-1/pass/p08 etapa-5/pass/p07 etapa-5/pass/p24

r[package.file]
`grizzly.toml` has the table `package`, with `name` and a `version` of three numbers. A field, a restriction or a value that is not known is `E0306`.
@ 14: etapa-5/pass/p07 etapa-5/fail/f13 etapa-5/fail/f14 etapa-5/fail/f15 etapa-5/fail/f16 etapa-5/fail/f17

r[package.version]
The field `grizzly` is the version of the language that the package needs, by the rule of [`package.git`](#package.git). Another version of the compiler stops before it reads the code (`E0310`), also for a dependency.
@ 14: etapa-7/fail/f50 etapa-7/fail/f51 etapa-7/fail/f52

r[package.dependency]
A dependency is a library declared under `dependencies` with the name it gives itself. `import name;` is its `lib.grz` and `import name.x;` its module `x`, with `_` where the name has a hyphen.
@ 14: etapa-5/pass/p07 etapa-5/pass/p09

r[package.dependency.invalid]
A dependency whose folder does not exist, that is a program, that has another name, or that depends on who depends on it is `E0307`.
@ 14: etapa-5/fail/f18 etapa-5/fail/f21 etapa-5/fail/f22 etapa-5/fail/f23

r[package.dependency.scope]
A package knows its own modules and the dependencies that it declares, and not those of a dependency. Of a dependency it sees only what is `pub`.
@ 14: etapa-5/pass/p09 etapa-5/fail/f20 etapa-5/test/t12

r[package.one]
A program has one package of each name.
@ 14: none, `tests/packages.rs` shows it with repositories of Git

r[package.git]
A dependency in Git is taken from its tags `vX.Y.Z`. `version = "2.1"` accepts that one and the newer ones with the same first number, or before `1.0` the same second one, and the newest is used. Requests that no tag meets are `E0308`.
@ 14: none, `tests/packages.rs` shows it with repositories of Git

r[package.lock]
`grizzly.lock` records the version, the commit and a hash of each dependency, and a build uses what it records. A file that cannot be read is `E0306`, and files that do not match the hash are `E0309`. The hash covers every file of the package, a link by the path it leads to, and a link that leaves the package is `E0309` too. The commit is its whole name, in hexadecimal, and another text is `E0306`.
@ 14: etapa-5/fail/f19
