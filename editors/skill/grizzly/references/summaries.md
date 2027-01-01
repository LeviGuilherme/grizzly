# What each chapter teaches

The summary at the end of each chapter of *The Grizzly Language* that has one.

## Chapter 2: First steps

- what the installation put on the computer, and why Grizzly brings a C compiler;
- that a program is made up of modules, that `import` contains a module and that `main` is where it all starts;
- that the program is verified and translated into C before becoming an independent executable;
- use `run`, `build`, `check`, `emit-c` and `fmt`;
- how to name a file and how this name becomes the name of the module.

## Chapter 4: Common programming concepts

- Every variable has a type and is born with a value. What doesn't change is `const`.
- Integers have a fixed and declared size. A literal assumes the type that the place calls for.
- An account that doesn't fit the type is a trap, unless you request other behavior with `wrap` or `sat`. If the compiler already knows the result, it is a compilation error.
- Conversions that may lose information are always written by you.
- Positions and sizes are `usize`, which follows the size of the machine's memory. For other numbers, use a type of fixed size.
- Bits are read and changed by name, with `bit`, `field`, `with_bit` and `with_field`, and the position is checked.
- An array knows its size, and an invalid position is never read.
- A function declares what it receives and returns, and receives copies.
- Conditions are `bool`, keys are mandatory, and `for` traverses ranges.

## Chapter 6: Understanding the single owner

- Every value has a single owner, which is the variable that stores it. When the owner reaches the end of the scope, the value ends.
- Simple data is copied. Resources, such as an open file, are moved, and the old variable is no longer valid.
- `ref` lends to read and change, and the call marks this with `&`. `const ref` lend it just to read.
- Several can read at the same time, but whoever writes is alone.
- A slice is a piece of an unrelated array, with the size attached. `str` is a slice of bytes that form text.
- A reference points to data from another owner. It does not live longer than the origin, and the origin does not change from the outside while the reference will still be used. This also holds inside a single line.
- A function can return a `const ref` or a `ref`, and a variable can store one. The `&` marks whoever writes, and the variable points to the same place throughout life.

## Chapter 8: Structs and methods

- A `struct` creates a new type with named fields. The type name starts with a capital letter.
- A value is created with `{}`, which resets everything, or with the fields given by name, as in `{ .hour = 12 }`. Fields not mentioned receive zero.
- A field is reached with point. In a struct `const`, no fields change.
- A struct made of simple data is copied. A struct that contains a resource is moved.
- Structs can contain other structs and be elements of arrays. An array `const` of structs is a table assembled at compilation. A struct that holds a reference follows the rules of references: it does not outlive its origin.
- A method is a function written inside the struct, and only it is called with a dot. The value before the dot is the first argument, and the dot gives the `&` when the parameter is `ref`.
- Each struct has its methods, and two types can have methods with the same name. Within a struct, a field and a method do not have the same name. A free function is called by name.
- A function within the struct that does not receive it is called on type: `Time.from_minutes(750)`.
- A struct does not store a reference to a field of itself. Save the position and size.
- A call can name arguments, as in `set_alarm(&clock, .hour = 7, .minute = 30)`.
- A function's response must be used, or dismissed with `_ =`.

## Chapter 10: Enums, `switch` and optionals

- An `enum` is a type whose value is one of several variants. It is not a number. When you declare the type of the number, as in `enum Baud : u32`, each variant has a value, and the conversion is always written: `u32(Baud.Fast)` for the number and `Baud.from(9600)` for the variant, which comes in a `Baud?` because not every number has a variant.
- A variant can carry data, which exists only when the value is that variant.
- The `switch` runs a single case, requires that all the values be handled and delivers the data of the variant in variables.
- A pattern can have names, fixed values and `_`. The cases are tested in order.
- `is` tests a value against a single pattern, in any condition.
- An enum has methods, written inside the braces, after the variants.
- `T?` is a value of `T` or `none`. A type without `?` is never `none`.
- The value of an optional is reached with `is some`, with `else` or with `switch`.
- `const ref? T` and `ref? T` are references that may be missing, of the size of a pointer.

## Chapter 12: Handling errors

- An expected failure is an error value. A program defect is a trap.
- A trap to the program at the point of the defect, informs the type and location, and cannot be captured. The trap handler is a function that the program can define.
- `panic` causes a trap for a defect that only the program knows how to recognize.
- `T!E` is a value or an error. The error type is declared by you.
- You can leave a `T!E` with `try`, which passes the error forward, with `try ... else`, which solves it instead, or by examining it with `is` and `switch`.
- `try` converts the error when the outside type has a variant that carries the inside.
- `defer` schedules a command for the end of the block, for any output.
- `checked(calculation)` gives back an optional, which is `none` when the result does not fit in the type.
- A contract, with `where`, writes in the signature what the role requires of the caller. A ranged type, such as `type Percent = u8 in 0..101;`, takes the rule along with the value.
- `grizzly check --traps` lists places where the program may still stop.
- There are no exceptions. Every output of a function appears written.

## Chapter 14: Packages and modules

- A module is a file. A package is a folder of modules, with a `main.grz` if it is a program or a `lib.grz` if it is a library.
- `import` brings up a module, used by the last path name or by the name given with `as`. After a colon, it also has items from it by name: `import wave: Wave;`.
- The path is looked for in the package itself, then in the dependencies, then in `std`.
- Everything is private unless marked with `pub`. What is public is a promise.
- A struct field is also private without `pub`. A public struct with private fields is only changed by the module itself, and is only created from outside with `{}` if it declares `Zero`.
- A public struct that holds references is declared as `pub ref struct`.
- Dependencies go in `grizzly.toml`, and the versions used in `grizzly.lock`. The `grizzly` field says the version of the language that the package asks for.
- Modules are compiled in parallel, and a change that does not touch the interface recompiles a single module.

## Chapter 16: Collections and allocators

- The most used collections are `List`, `Text` and `Map`.
- Each has two forms: with capacity in the type, which is a common value, and with allocator, which is a reference to the allocator.
- Every operation that may not have space returns an error, and every search that may not find returns an optional one.
- A collection is frozen while it is traversed or while a slice or reference to it is in use.
- `Map.get` copies the value. `find` and `edit` return a reference to it, which locks the map while it is in use.
- `str` is a reference to a text, and `Text` is where the text lives. Functions receive `str`.
- `find`, `trim`, `strip_prefix` and the other search functions give a position or a part of the text, without copying. `to_` in the name is a copy, and `_ascii` limits the function to the letters from `A` to `Z`.
- `T.parse(text)` converts text to a number, and returns an error when the text is not a number or does not fit the type.
- An allocator is a value passed as an argument. No memory is secretly allocated.
- The arena delivers pieces in sequence and returns everything at once. Requesting memory does not require `&`, and restarting does.
- `mem.heap` is system memory, available only where there is an operating system.

## Chapter 18: Generics, interfaces and the origin of references

- A type parameter, `T`, or value, `usize N`, transforms a struct or function into a template. The compiler generates a version for each use, at no cost when running.
- The parameters of a function are deduced from the arguments. `where` imposes conditions on value parameters.
- Within a mold, a `T` can only be saved and delivered. `take` removes a value from a place and leaves the value at zero.
- An interface is a list of functions. A type satisfies it when it declares it, in `struct Nome : Interface` or with `extend` in the interface module, and brings the functions inside the curly braces. `T: Interface` demands this in a mold.
- The error appears on the side of the person who failed to comply: in the mold, if he uses what he did not require, or in the use, if the type does not comply.
- The operators are calls to interface functions: `==` is `eq`, `<` is `less`.
- A type fulfills each interface in a unique way. A second order or comparison gains its own type, which wraps up the first.
- `dyn Interface` exchanges one copy per type for a single version, at the cost of one table read per call.
- The result of a function can come from any reference received. `from` restricts the origin, and declares when a reference is stored in a parameter.

## Chapter 20: Tests

- The compiler checks the integrity of the program. The tests check if it does what it should.
- A test is a function `@test`. It fails with a `assert` false, an error returned, or a trap.
- `assert` accepts text to explain the failure. `@trap(tipo)` before a test expects a trap.
- Unit tests live in the module and see what is private. Integration tests live in `tests/`, import the package by its name, and its dependencies, and see only what is public.
- The supporting code is common functions, and what only the tests use is left outside the program.
- A case table and a loop replace many similar tests.
- A test that receives bytes asserts that no input causes a trap. `--fuzz` searches for one that does, reduces it and saves it; the saved inputs run in every `grizzly test`.
- With the allocator and dependencies delivered as arguments, failure paths test themselves without gimmicks.
- `grizzly test` runs the tests isolated and in parallel, and ends with 1 if any fail.
- A function `@bench` measures the time of a section, and `grizzly bench` compares it with the saved measurement.

## Chapter 22: Closures and iterators

- A closure with square brackets, like `[n] x => x + n`, copies what it captures and can be kept in a `Closure<F, N>`. With `auto` in place of `N`, the compiler calculates the size.
- `bool fn(u8)` is the type of a function. The name of a function, without parentheses, is a value of this type.
- A closure is a function without a name, written like `b => b + 1`. The types come from the `fn` expected in the place.
- A closure captures variables by borrowing, for reading or writing, and follows the rules of references. The one captured for writing is not copied.
- A closure lives at most until the end of the block in which it was written. No closure allocates memory. What needs to last longer becomes a struct with a method.
- `fn` as the type of a parameter gives one version and an indirect jump. `F: bool fn(u8)` gives one version per closure and no jump.
- An iterator is a type that satisfies `Iterator<T>`, with a method `next`. The `for` goes through ranges, slices and iterators.
- An interface can bring methods that come ready. The ones of `Iterator` chain together, are lazy and do not create intermediate collections.
- `s.runes()` walks the letters of a text. Each one is a `rune`, and `t.push(r)` adds it to a `Text`. `s.words()`, `s.split(sep)` and `s.lines()` walk larger pieces, without copying.
- `r.is_letter()` and the ones like it say what a letter is, in any language. With `_ascii` in the name, they only look at ASCII and have no table.
- An item that is a reference is valid until the next `next`, unless `from(it.campo)` says it comes from elsewhere.

## Chapter 24: Pools, handles and resources

- `pool Nome : Tipo[N];` declares a pool, which exists once in the program, with fixed capacity and memory reserved at compilation.
- `pool Nome : Tipo[] in mem.heap;` declares a pool that grows. The handles remain valid when he grows up.
- A pool declared within a struct exists once per value. The handle of another value is a trap `handle`. `json.Document`, which stores free-form JSON, is such a struct.
- The handle `Nome.Id` belongs to the pool. It does not accept bills, has no zero value and is not used in any other pool.
- One handle has the slot and occupancy number. An expired handle is the trap `handle`, and `has` checks first.
- The conference is a comparison, dispensed with when pool never loses values or when handle comes from the iterator.
- A pool follows the rules of references like a variable, and its values only store references that last the entire program.
- Linked and looped structures use optional handles in place of pointers.
- Inside a loop over `ids()`, the values can change, and only adding and removing are refused.
- `Drop` gives a type a method called when the value ends. The type becomes a resource, which is moved. What is still in the pools ends with `main`.
- A place emptied with `take` does not run `drop`, and using it is the trap `empty`.
- A type that declares `Linear` cannot be forgotten: it needs to be handed to a method of the type that receives it by value.

## Chapter 26: Tasks, channels and shared data

- A task is any function running on its stack. Every task belongs to a group, and the group needs to reach `join`.
- The reference rules apply between tasks, and they are what prevent data racing. Pools and arenas count as variables.
- A value reaches another task by borrow, with `spawn`, or by delivery, with `start` or by a channel.
- `std.net`, `std.tls`, `std.http` and `std.crypto` bring the network over the same model, without special type functions. An HTTP body is read in chunks, and every request is timed.
- `std.process` runs other programs. The command is a list of arguments, the wait has a limit, and a forgotten process is terminated by `Drop`. `process.start_in` starts a process with only the permissions granted, and refuses when the system cannot fulfill them.
- `std.serial` opens a serial port on the computer. Reading has a limit, and the port is released by `Drop`.
- A channel has a fixed capacity and closes itself. `select` waits for several, and requires both results of each.
- The stack of a task is calculated by the compiler. With `task.group_in`, each one takes only that size. When it cannot be calculated, it grows on demand or has a declared size, and an overflow is a trap.
- `Atomic<T>` is good for a number, and `Mutex<T>` for any value, reached only within `lock`.
- Locks taken in opposite orders do not compile.
- A long loop does not stop other tasks from running, and one task can take priority.
- The compiler notes what each function does with pools, locks, waits and the stack. In a call through a stored `fn` or a `dyn` it assumes the worst, unless the type promises `@pure` or `@changes`.
- In a supervised group, the trap of a task ends only that task, with its `defer`s and `drop`s, and whoever made the group decides what to do.
- A global is `const`, a type of `std.sync` or a pool.
- Tasks that wait forever are the trap `deadlock`. Order errors are looked for with `grizzly test --schedules`.

## Chapter 28: Designing a program

- Every piece of data has an owner, and the owners form a tree. Two owners of the same data are the source of most difficulties.
- Prefer, in this order: loan, delivery, pool, owner task with channel, `Atomic`, `Mutex`.
- An impossible state must not fit the type. Different units and roles are different types.
- Check the data in the input and transform it into a more restricted type.
- Start with everything private. Private fields, public methods.
- No input from outside generates trap. Errors are decided close to those who can act, and translated at the module boundary.
- Separate the decision from the effect, and test the decision.
- Every memory limit has an answer written into the program.

## Chapter 30: Low level

- The language and standard library serve all hardware. What belongs to a chip stays in the target package, which also adjusts the size of guarantees for small chips.
- `unsafe` goes before an expression and is your signature for a fact that the compiler cannot check. It allows you to call `unsafe` functions, follow raw pointers, and call C, and it doesn't turn off any conferences.
- `grizzly check --unsafe` lists all `unsafe` of the program and dependencies, and a package must declare that it contains them.
- `Ptr<T>` is the raw, library pointer. It is never null, and only reading and writing through it requires `unsafe`.
- `@as` and `@bits` describe bit fields with fixed position. Each field has its own width range, which is why there are no types like `u3`. `@packed`, `@align` and `@at` control the format of a struct, and `T.size` and `T.align` tell it.
- An interrupt handler is a value with `task.Handler`, handed to a group. He follows the rules of the tasks and can never wait. When all tasks wait, the processor sleeps.
- `Critical<T>` protects data shared with a handler.
- A hardware wait has a limit, with `hardware.wait_until`, and the watchdog is the last defense.
- `hardware.Loan` lends a buffer to the chip. While the loan exists the buffer cannot be used, and it must end in `wait` or `cancel`.
- A target package brings the start, the memory map, the interrupts and the peripherals of a chip, and fulfils the interfaces that the library asks of a chip, beginning with `hardware.Chip`.
- `std.vector` does the same operation on several numbers at once, with the same result on every processor. `--cpu` compiles for a newer processor.
- `std.quant` keeps numbers in 16 bits or less, and the arithmetic is done in larger types.
- `forbid` in the project file forbids the package recursion, allocators, floating-point numbers, `panic` or any trap, and the compiler checks it. `@no_traps` does that for one function.
- `import c "file.h"` reads a C header, and its functions are `unsafe`. A `.bind.toml` file describes what the header does not say, and the compiler generates safe functions.
- `@export` offers a function to C, also as the function that C calls back. `grizzly build --lib` generates the library and the header, for C and for the other languages.

## Chapter 32: At compile time

- A constant is known at compilation and lives in read-only memory.
- A common function can calculate a constant, if it depends only on its arguments. A trap in this account is a compilation error.
- An `assert` outside functions is checked at compilation.
- An `if` with a constant condition keeps only one side, and a `switch` on a constant keeps only one case. The conditions come from `std.target`, `std.build`, the options of the package and, in a template, the type.
- No compilation mode turns off conferences.
- A package's options are declared in `grizzly.toml`, have a type, and are read by the `options` module.
- In a template, `T.fields` and `T.variants` let you go through a type at compilation. They only look, and `pub` is respected. `@named` and `@skip` tell whoever goes through it the outside name of a field and which ones stay.
- There is no preprocessor or macros.

## Chapter 34: The `grizzly` command

- One command does it all, with one project file and one exact versions file.
- `check` checks, `build` compiles, `run` runs, `test` tests, `fmt` formats, `doc` documents and `publish` publishes.
- `--target`, `--release` and `--option` are valid for the first four.
- No option turns off conferences.
- `grizzly help` explains any subcommands and any error codes.
