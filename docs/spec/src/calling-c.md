# Calling C

r[c.header]
`import c "file.h" as name;` reads a header of C. It is looked for beside the module, then in the folders of `c_include`, and then where the compiler of C looks. One that is not found is `E0301`, and one with an error in C is `E0805`. The header is read for the target of the compilation, with the options of the package.
@ 30: etapa-8/fail/f112 etapa-8/fail/f113 etapa-8/pass/p60

r[c.names]
Its functions, variables, structs, `typedef`, constants of `enum`, and macros whose value is a number or a text are the names of the module, also in the list after `:`. A name that it does not have is `E0101`. A name of C that is a word of Grizzly gains a `_` at its end.
@ 30: etapa-8/fail/f114 etapa-8/pass/p59

r[c.types]
A type of C is the one of Grizzly with its size in the target. `T *` is `Ptr<T>?`, `const T *` is `Ptr<const T>?`, `void *` is `Ptr<void>?` and `char` is `u8`. A struct of C has its fields, its size and its alignment, and two headers of a package that reach one struct give one type. `c.int`, `c.uint`, `c.long` and `c.ulong` of `std.c` are other names of the types that have the sizes of those of C.
@ 30: etapa-8/pass/p59 etapa-8/pass/p60 etapa-8/pass/p61 etapa-8/pass/p86

r[c.blind]
A struct whose fields the header does not have is a type that exists only behind a pointer: a value of it, and a `read` or a `write` of it, are `E0805`. A `union` has its size and alignment, and is read with `cast`.
@ 30: etapa-8/fail/f117 etapa-8/pass/p59

r[c.formless]
What Grizzly has no form for is `E0805` where it is used, and not where the header is imported: a bit field, a `long double`, a complex number, a vector, a `va_list`, a macro with parameters and a `static` variable.
@ 30: etapa-8/fail/f117 etapa-8/pass/p59

r[c.call]
Every function of C is `unsafe` (`E0801`). An argument has the type of its parameter (`E0205`), and a `Ptr<T>` serves where a `Ptr<T>?` is asked. A variable of C is a `Ptr` to it. What C names is always the one of C: no function or constant of Grizzly takes its place, whatever its name is.
@ 30: etapa-8/pass/p79 etapa-8/fail/f115 etapa-8/fail/f116 etapa-8/fail/f118 etapa-8/pass/p59

r[c.more]
A function with `...` takes, after its parameters, numbers, `bool`, `Ptr<T>` and `Ptr<T>?`, and nothing else (`E0805`).
@ 30: etapa-8/fail/f118 etapa-8/pass/p59

r[c.stack]
A task whose stack has a size runs a function of C on the stack of its thread. On a chip, the functions of C count in the size of the stack that calls them.
@ 30: etapa-8/pass/p61 etapa-8/pass/p62

r[c.package]
`c_sources`, `c_include`, `c_flags` and `libraries` of `[build]` are of the package that writes them: the C of a dependency has the options of the dependency. An option in `c_flags` that does not define a name, warn, optimize or choose the processor is `E0306`.
@ 30: etapa-8/fail/f119 etapa-8/pass/p60

r[c.described]
`file.bind.toml`, beside the header or beside the module that imports it, says what the header does not. Each table is a function and each line a parameter or `return`, with `slice(len)`, `not_null`, `text` or `owned(f)`. A function or a parameter that the header does not have, a line that cannot be said of its pointer, a `len` that is not a number and a function with `...` are `E0306`, at the line.
@ 30: etapa-8/fail/f120 etapa-8/pass/p63

r[c.described.safe]
A function whose every pointer is described, or that has none and is in the file, is called without `unsafe`. One with a pointer left keeps `unsafe` and takes the others as described. The lines of the file are signatures: the package has `unsafe = true` (`E0801`), and `grizzly check --unsafe` lists them.
@ 30: etapa-8/fail/f121 etapa-8/fail/f123 etapa-8/pass/p63

r[c.described.slice]
`slice(len)` turns the pointer and `len` into a `const T[]`, or a `ref T[]` where C may write, of `u8` for a `void *`. A length that the type of `len` cannot hold is the trap `convert`. Two slices with one `len` have the same length, or the call is the trap `contract`.
@ 30: etapa-8/pass/p63 etapa-8/trap/t29 etapa-8/trap/t33

r[c.described.not-null]
`not_null` turns a parameter into a `ref T` or a `const ref T`, and a result into a `Ptr<T>` with no `?`. A result that is null is the trap `contract`.
@ 30: etapa-8/pass/p63 etapa-8/trap/t30

r[c.described.text]
`text` turns a parameter into a `str`, of which C gets a copy that ends in zero and lasts for the call, and a result into a `str` that lasts for the program. A zero inside the text, and a result that is not valid UTF-8, are the trap `contract`. On a chip the text is known at compile time (`E0805`).
@ 30: etapa-8/fail/f124 etapa-8/pass/p63 etapa-8/pass/p64 etapa-8/trap/t31 etapa-8/trap/t32

r[c.described.owned]
`owned(f)` turns a result into a resource named after its type in C with `_owned` at the end, which calls `f` when it ends. It is a `?` without `not_null`. A function of C that asks for that pointer with `not_null` takes the resource by reference, and `pointer()` gives the pointer.
@ 30: etapa-8/fail/f122 etapa-8/pass/p63

r[c.export]
`@export("name")` gives a `pub` function of a module that name in the object file. It is `E0217` on what is not such a function, without a name, twice, or on one that is `unsafe`. A name that is not one of C, or that two functions have, is `E0805`, and so is a template.
@ 30: etapa-8/fail/f125 etapa-8/pass/p65

r[c.export.types]
The parameters and the result of an exported function are integers, floats, `bool`, `Ptr<T>`, `Ptr<T>?` and structs made of them and of arrays of them. Any other is `E0805`.
@ 30: etapa-8/fail/f125 etapa-8/pass/p65

r[c.export.null]
A null that C gives where the function says `Ptr<T>`, also inside a struct, is the trap `contract`.
@ 30: etapa-8/trap/t34

r[c.export.waits]
A function that C calls never waits (`E0803`). A trap in one ends the program, also in a task of a supervised group.
@ 30: etapa-8/fail/f127 etapa-8/trap/t36

r[c.export.thread]
Without tasks, one thread at a time is inside the functions that C calls, and one of them may call C that calls another. With tasks, it is a thread that runs a task. Any other thread is the trap `contract`.
@ 30: etapa-8/pass/p65 etapa-8/pass/p66 etapa-8/trap/t35

r[c.callback]
Where C asks for a pointer to a function, the name of an exported function serves. Its types are the ones that C gives and takes (`E0201`), except that a parameter may be a `Ptr<T>` where C may give a null, or a `Ptr<const T>` where C lets it write. A function that is not exported, and a closure, are `E0805`.
@ 30: etapa-8/fail/f126 etapa-8/pass/p65

r[c.callback.stack]
On a chip, a call of C through a pointer counts as the deepest of the exported functions and of the functions of C whose address the C of the package takes. In a program that exports none, it has no size (`E0512`).
@ 30: etapa-8/pass/p67
