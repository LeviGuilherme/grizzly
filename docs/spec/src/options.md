# Options of a package

An **option** is a value that a package leaves to who builds it. The package declares it, with a default value, under `[options]` in its project file.

r[option.declare]
The value of an option is a `bool`, an integer or a text, and that is also its type. Any other value is `E0306`.
@ 32: etapa-8/pass/p16 etapa-8/fail/f44 etapa-8/fail/f73

r[option.read]
`import options` gives the options of the package where it is written, as constants: `options.name`. An option that the package does not declare is `E0904`.
@ 32: etapa-8/pass/p16 etapa-8/pass/p17 etapa-8/fail/f38

r[option.value]
An option is as its value written in its place. An integer takes the type that the place asks for, and shall fit in it (`E0214`); a `bool` and a text keep theirs (`E0201`). An option is known (`known.condition`).
@ 32: etapa-8/pass/p16 etapa-8/fail/f39 etapa-8/fail/f40

r[option.module]
A package shall not have a module of its own named `options` (`E0102`).
@ 32: etapa-8/fail/f45

r[option.give]
`--option name=value` gives a value to an option of the package being built. A name or a value that does not serve is refused by the command.
@ 32, 34: none, it is an option of the command: `tests/packages.rs` holds it

r[option.dependency]
A dependency receives its values in `options = { ... }`. The name shall be of an option that it declares (`E0904`) and the value of the type of the option (`E0306`).
@ 32: etapa-8/pass/p17 etapa-8/fail/f46 etapa-8/fail/f47

r[option.dependency.one]
A program has one copy of each package, so two packages shall not give an option of a third two values (`E0306`), unless the program itself gives one, which is then the value.
@ 32: etapa-8/pass/p17 etapa-8/fail/f48

r[option.check]
`grizzly check --all-options` checks the package with the values it has, and then with each of its `bool` options changed alone, and fails when one of the checks does.
@ 32: none, it is an option of the command: `tests/packages.rs` holds it
