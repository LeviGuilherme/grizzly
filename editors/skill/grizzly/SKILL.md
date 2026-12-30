---
name: grizzly
description: Write, check, fix and test programs in Grizzly, the C-like systems language as fast and light as C and as safe and robust as Rust (.grz files, grizzly.toml packages, the grizzly command). Use when a task reads, writes or changes Grizzly code or runs the grizzly command.
---

# Grizzly

Generated from the book *The Grizzly Language* by `docs/tools/skill.py`; do not edit by hand.

Grizzly looks like C: braces, semicolons, the type before the name, `if`, `while`, `for` and `switch`. The compiler checks what C leaves to the programmer: every value has one owner, a reference never outlives what it points to, an index outside a slice and an integer that overflows stop the program with a trap that names the file and the line, and a failure the program expects is a value of type `T!E` that must be handled. There is no undefined behaviour and no `null`: an optional is `T?`. The compiler translates the program to C11 and calls a C compiler.

## The loop

1. Write the code. Before writing a construct you have not used, read its rule in `references/` (the summaries say which chapter teaches what).
2. `grizzly check --format json` checks the program without building it. Each line on stderr is one diagnostic as JSON, with its code (`E0205`), file, line and column, and the edits that fix it when the compiler knows them.
3. `grizzly help <code>` explains a code, with a program that fails and the same program fixed. `references/errors.md` lists every code.
4. `grizzly fix` applies the edits the diagnostics carry (`--dry-run` only counts them); then check again.
5. `grizzly test` runs the `@test` functions and the examples in the documentation comments; `grizzly run` builds and runs the program.
6. `grizzly fmt` gives the code the book's layout.
7. `grizzly check --traps` lists the places where the program can still stop with a trap: a check the compiler could not prove. Each one is a proof the code can make, such as a test of the length before an index, or a trap to accept.

## The commands

`grizzly <subcommand> [package or file]`. With no argument, the package of the current folder; a `.grz` file is a program of one file with no `grizzly.toml`.

| Subcommand | What it does | Chapter |
| --- | --- | --- |
| `new` | Create a package | 14 |
| `check` | Check the program, without generating anything | 2 |
| `build` | Compiles | 1 |
| `run` | Compile and run | 1 |
| `test` | Run the tests | 19 and 20 |
| `bench` | Run time measurements | 20 |
| `fmt` | Fix the formatting | 2 |
| `fix` | Apply the corrections that the compiler knows how to make |  |
| `doc` | Generate documentation | 33 |
| `add`, `remove`, `update`, `vendor` | Take care of dependencies | 14 |
| `publish` | Publish a version of a library | 33 |
| `emit-c` | Shows the generated C | 1 |
| `clean` | Deletes what the compilation generated |  |
| `toolchain` | Downloads Grizzly's C compiler, if it is not installed, or what is missing to compile for a chip | 2 |
| `lsp` | Serves the editor: errors when typing, completing, going to definition | 2 |
| `help` | Explains a subcommand or error code |  |

## References

| File | What it holds |
| --- | --- |
| `references/summaries.md` | What each chapter of the book teaches |
| `references/command.md` | The `grizzly` command, its options and the project file |
| `references/words.md` | The keywords, the basic types and the built-in functions |
| `references/operators.md` | The operators and their precedence |
| `references/errors.md` | Every error code and trap |
| `references/attributes.md` | The attributes, such as `@test` |
| `references/grammar.md` | The grammar of the language |
| `references/from-c.md` | What changes for code that comes from C |
