# The `grizzly` command

Throughout the book, a single command compiled, ran, tested, formatted, documented and published its programs. This chapter brings it together in one place. It is a chapter to consult, not to read in one sitting.

Two ideas apply to the entire command.

**One command, and no other tool to install.** Formatter, tests, documentation and dependencies are part of it, in the same compiler version. A Grizzly project is built the same way on any machine.

**Silence means it worked.** A command that has nothing to say writes nothing, and ends with code 0. Any error ends with a code other than 0, and that is what continuous integration checks. The output can be cut short by another program, as in `grizzly emit-c probe.grz | head`: the command stops there, in silence, with code 141.

## What the command acts on

Almost every subcommand accepts a job target, which can take three forms:

| Shape | Example | What it is |
| --- | --- | --- |
| Nothing | `grizzly test` | The package of the folder you are in, or of the first folder above it that has a `grizzly.toml` |
| A folder | `grizzly test wire` | The package in that folder |
| A file | `grizzly run hello-world.grz` | A single-file program, without a project file |

## The subcommands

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

### Common options

These options apply to `check`, `build`, `run` and `test`:

| Option | What it does |
| --- | --- |
| `--target nome` | Chooses the target, in place of the first one in the list of the project file: `host`, which is the computer, `esp32s3` or `atmega328p`, the chip of the Arduino Uno. `test` always runs on the computer |
| `--release` | Compiles with optimization. The checks stay on |
| `--option nome=valor` | Gives a value to an option of the package. It may appear several times |
| `--cpu name` | Compiles for a processor newer than the oldest of the family, such as `x86-64-v3`, or for the one of this computer, with `native`. It applies to `build`, `run` and `test`, and only on the computer. The program checks the processor when it starts |

### `grizzly new`

```console
$ grizzly new ranger
```

| Option | What it does |
| --- | --- |
| `--lib` | Creates a library, with `src/lib.grz` |
| `--container` | Adds the `.devcontainer` folder, with a ready Linux environment |

### `grizzly check`

Checks the program and stops. It is the fastest command, because it does not call the C compiler, and the one you will run the most. Only a program with `import c` needs it here, to read each header once.

| Option | What it does |
| --- | --- |
| `--all-targets` | Check once for each target in the project file |
| `--all-options` | Checks with the default values, and then with each boolean option of the package switched, one at a time |
| `--traps` | Lists places where the program can still stop with a trap; in a folder, warns about the files the program does not import, which were left out |
| `--unsafe` | Lists each `unsafe` of the program and dependencies, and each line of the `.bind.toml` files |
| `--docs` | Points out public items without documentation |
| `--deny-warnings` | Ends with an error if there is any warning, such as those of `--docs` |

### `grizzly build`

Compiles the package. The result goes to the `build` folder, in the root of the package, which `.gitignore` created by `grizzly new` already ignores. For a single-file program, the executable is next to the file.

| Option | What it does |
| --- | --- |
| `--stacks` | Shows the stack calculated for each task and for `main` |
| `--lib` | Generates a library and a C header with the functions marked with `@export`, for a package with `src/lib.grz`. The library comes in two forms: the one that is joined to a program in C, and the one that other languages open while they run. Without any `@export`, it is an error |

The C compiler comes with the command. The one of each chip is downloaded the first time that chip is the target. The environment variable `CC` chooses another one for the computer. The section `grizzly toolchain` says what happens when it is missing.

For a chip, `build` writes two files in the folder `build/` followed by the name of the target, as in `build/esp32s3/`: the program, `.elf`, which a debugger reads, and what goes to the board, `.bin` on the ESP32-S3 and `.hex` on the Uno. And it says how much memory the program takes:

```console
$ grizzly build uart-driver
program memory: 799 of 4128768 bytes
working memory: 4 of 386048 bytes, and up to 480 for the stack
```

A program that does not fit in the memory of the chip is an error, and so is a stack of `main` that does not fit in what is left.

Development compilation does not optimize C, so it is fast. With `--release`, C is optimized, and compilation takes longer. The conferences are the same in both.

The compiler keeps a summary of each module's public interface. A change within a function recompiles only its module, and the modules are compiled at the same time, one per processor core.

### `grizzly run`

Compiles and runs. The program's arguments come after the file or the folder:

```console
$ grizzly run hex-dump.grz sample.txt
```

An option that starts with `-` belongs to the `grizzly` command, anywhere on the line. What comes after `--` is handed to the program without being looked at, options included:

```console
$ grizzly run counter-server -- --port 8080
```

Inside the package's folder, `grizzly run -- a b` runs the package with `a` and `b`: without the `--`, the first name would be the folder's.

With a target that is not the computer, `run` opens an emulator, shows what comes out of the serial port and hands it what you type. A trap ends the command with code 101, as on a computer.

With `--port name`, `run` writes the program to the board that is on that port, such as `COM3` or `/dev/ttyUSB0`, and talks to it. The writing is done by the manufacturer's program, which must be on the `PATH`: `esptool` for the ESP32-S3, `avrdude` for the Uno.

With `--watch`, the command keeps running, and compiles and runs again each time a file of the package, or of a dependency that is in a folder, is saved. Only what changed is redone. The option also works with `check` and `test`.

### `grizzly test`

```console
$ grizzly test wire wraps
```

A text after the package chooses the tests whose name contains it.

| Option | What it does |
| --- | --- |
| `--list` | Shows the names of the tests, without running |
| `--schedules n` | Run each test with the tasks in `n` different orders |
| `--seed n` | Repeats the order of tasks that made a test fail. Cannot be combined with `--schedules`, `--list` or `--fuzz` |
| `--fuzz nome` | Looks for inputs that crash a test that receives bytes |
| `--seconds n` | Limits the time of `--fuzz` |
| `--max-len n` | Limits the size of the inputs `--fuzz` generates, 4096 bytes if not given |
| `--checked` | Monitors each raw pointer and reports incorrect use |
| `--watch` | Runs again each time a file is written |

The documentation examples run alongside the tests. The generated C is compiled with the C compiler's memory error detectors.

### `grizzly bench`

```console
$ grizzly bench stock finds
```

Runs the functions `@bench` from the package, compiled as in `--release`. A text after the package chooses the measurements whose name contains it. `--save` stores the results in `build/`, and subsequent runs show the difference for them.

### `grizzly fmt`

Rewrites files in the language's unique style, which has no options. With `--check`, it doesn't change anything and ends with an error if any file is out of style, which serves continuous integration.

### `grizzly fix`

Many compiler messages end with a `help:` which tells you exactly what to write. `grizzly fix` applies these fixes to the code:

```console
$ grizzly fix stock
stock/src/main.grz:14  E0603  removed a `case` that is never reached
stock/src/items.grz:31  E0505  `const ref` became `ref`
2 fixes applied, 1 error left
```

Only fixes that do not change what the program does and that have a single right form are applied:

| Code | The fix |
| --- | --- |
| `E0002` | Adds the missing `;` at the end of the statement |
| `E0205` | Replaces the misspelt parameter name with the name that exists |
| `E0210` | Gives the unused result to `_` |
| `E0302` | Marks `pub` the function of another module of the package |
| `E0505` | Replaces `const ref` with `ref` on the parameter that is changed |
| `E0603` | Removes the `case` that is never reached, with its body |

After each round of fixes, the command checks the program again, because one fix can reveal another, and stops when there is nothing left to fix. A fix that would leave the file unable to compile is not applied. The other fixes stay with you: the errors that remain appear after the count, as in `check`. `--dry-run` shows what would be changed, without changing it. In the editor, the same fixes appear next to each error.

### `grizzly doc`

Writes the package's documentation pages into the `build/doc` folder, from the `///` comments: an `index.html` with the modules and the summary of each, and one page per module, with each public item, its signature and its text. The pages need neither a server nor JavaScript. The first lines of a file that start with `//!` are the documentation of the module itself.

| Option | What it does |
| --- | --- |
| `--list` | Write the public interface in the terminal, without generating pages |
| `--open` | Open the result in the browser |

### `grizzly add`, `remove`, `update` and `vendor`

```console
$ grizzly add queue --git https://example.com/voce/queue.git
$ grizzly add ansi --path ../ansi
$ grizzly remove ansi
$ grizzly update
```

`add` and `remove` edit section `[dependencies]` of the project file and change only the dependency's line: the comments and the order of the rest of the file stay as you wrote them. If the new dependency cannot be used, the file goes back to what it was. Without `--version`, `add --git` chooses the newest tag and writes its first two numbers to the project file. `update` looks for newer versions within what the project file supports, and rewrites `grizzly.lock`; with names, only for those dependencies. Without `update`, versions never change on their own. `vendor` copies the Git dependencies to the project's `vendor` folder, and the build no longer depends on the network or on `git`.

Git dependencies are downloaded with the `git` installed on the machine, into the `cache` folder inside `GRIZZLY_HOME`, which is `~/.grizzly` when the variable is not set.

### `grizzly publish`

Run all conferences, compare the public interface with the previous version, and mark the version in the Git repository. With `--dry-run`, it does everything except publish.

### `grizzly emit-c`

Shows the C that the compiler generates. C is readable on purpose: functions come out as `modulo_funcao`, and variables keep their name.

### `grizzly toolchain`

```console
$ grizzly toolchain
$ grizzly toolchain esp32s3
```

With nothing else, downloads the Clang of this version of Grizzly into the `toolchain` folder of the installation. The file is checked against a hash before it is opened, and the new Clang only takes the place of the old one after it runs. If something fails along the way, the installation stays as it was. If the right Clang is already there, the command says so and ends. The download uses the system's `curl` or `wget`.

The command looks for a C compiler in this order:

| Order | Where | Supported |
| --- | --- | --- |
| 1 | The environment variable `CC` | No |
| 2 | The Clang of the installation | Yes |
| 3 | `clang` on the `PATH` | Only for those who built Grizzly from source |
| 4 | `gcc` and then `cc` on the `PATH` | No |

With a compiler that is not supported, each build warns which one is in use. The `--fuzz` option of `grizzly test` only works with Clang. If `CC` names a program that does not run, that is an error, and no other is tried in its place.

With no compiler at all, `build`, `run` and `test` show the places where they looked. In a terminal, they tell the size of the download and ask whether they may do it, and then go on with the build. Outside a terminal, as in continuous integration, nothing is asked, and the error ends with the command to run.

The `toolchain` folder is only downloaded for an installed Grizzly, on the systems where it brings its own Clang: Linux and Windows on x86_64, and macOS on arm64. In the other cases, the message says which compiler to install.

With the name of a chip, downloads what is missing to compile for it, with the same care: a Clang that knows the chip, when the one of the installation does not, and the emulator of the ESP32-S3. The emulator of the Uno is the common QEMU, which comes from your system's package installer, and the message says how to get it. `grizzly build` and `grizzly run` also offer the download, when there is someone at the terminal to answer.

### `grizzly help`

```console
$ grizzly help test
$ grizzly help E0501
```

With the name of a subcommand, shows its options. With an error code, it shows a longer explanation than the message, with an example of the error and the fix.

## The project file

The `grizzly.toml` file sits at the root of the package. A field name that the command does not know is an error, and is not ignored. Errors in the project file and in `grizzly.lock` have the code `E0306` and point to the line they are on. When the `grizzly` field asks for another version, only that error appears, because the other fields may belong to it.

### `[package]`

| Field | What is it for | Mandatory |
| --- | --- | --- |
| `name` | The name of the package, by which it is imported | Yes |
| `version` | The version, with three parts | Yes |
| `grizzly` | The version of Grizzly the package needs, in two or three numbers. `"0.7"` accepts any `0.7.x`. Another version is the error `E0310`. Without the field, any version will do | No |
| `description` | A line about what the package is | To publish |
| `license` | The license | To publish |
| `repository` | The repository address | To publish |
| `unsafe` | `true` if the package contains `unsafe`. The default is `false` | No |
| `forbid` | What the package prohibits itself: `recursion`, `allocator`, `float`, `panic`, `trap` | No |

### `[build]`

| Field | What is it for |
| --- | --- |
| `target` | The target of the package, when it is just one |
| `targets` | The list of targets. The first is the default |
| `c_sources` | C files compiled along with the package |
| `c_include` | Folders where the headers of `import c` are looked for |
| `c_flags` | Options of the C compiler for the files and headers of the package: `-D`, `-U`, `-W`, `-O`, `-std=`, `-m` and the ones of `-f` that change only the generated code. Any other is an error |
| `libraries` | Libraries of the system that the program is linked with, by name |
| `const_steps` | The limit of steps to compute each constant. The default is 10 million |

Without `target` or `targets`, the target is `host`, the computer where the command runs. A target that does not come with Grizzly is the name of a dependency that has the section `[target]`, as in Chapter 30. Both together, an empty list or a repeated target are errors. `--target` accepts only a target of the package.

### `[dependencies]`

```toml
[dependencies]
ansi = { path = "../ansi" }
wire = { git = "https://example.com/voce/wire.git", version = "1.2", options = { stats = true } }
```

| Field | What is it for |
| --- | --- |
| `path` | A folder on your computer |
| `git` | The address of a repository |
| `version` | The accepted version. `"1.2"` accepts any `1.x` from `1.2` |
| `options` | Values for dependency options |

### `[mirror]`

The `url` field gives a second place to download the dependencies from: the dependency `crc` is at `url/crc.git`. The content is checked against `grizzly.lock`, and the mirror only serves the versions it already records.

### `[options]`

The options of the package itself, each with its default value, which also defines the type. The accepted types are `bool`, integer and text. Two different values for the same dependency are an error, unless the program itself gives its own.

### The other files

| File | Who writes | Save to repository |
| --- | --- | --- |
| `grizzly.toml` | You | Yes |
| `grizzly.lock` | The command | Yes |
| `nome.bind.toml` | You, next to a C header | Yes |
| `build/` | The command | No |

## Debugging

The executable points to the code Grizzly, not the generated C. Use the debugger you already use, such as GDB or LLDB:

- breakpoints are marked by file `.grz` and line;
- variables have the name you gave them;
- slices, optionals, enums and handles appear as in the code, and not as the C structs that represent them: a `u8` is a number, a `str` is quoted text, a slice is `[1, 2, 3]`, an empty optional is `none`, an error is `error(Err.Bad)` and an enum is `Shape.Circle(3)`.

Two scripts that come with Grizzly, in the `share/grizzly/debug` folder of the installation, show the values this way. GDB finds its own, because the development build carries it inside the executable; it only asks, once, that the program's folder be trusted, with `add-auto-load-safe-path` in the `~/.gdbinit` file. LLDB loads its own with `command script import`, in a line of `~/.lldbinit`. In VS Code, the Grizzly extension does this in the debug configurations of CodeLLDB and of the C/C++ extension. A build with `--release` carries none of this.

A C compiler message should never appear. Every bug in your program is found before the C is generated, and a C compiler complaint is a compiler defect Grizzly, to be reported.

## In continuous integration

Four lines give an entire project:

```console
$ grizzly fmt --check
$ grizzly check --all-targets --all-options --docs
$ grizzly test --schedules 100
$ grizzly publish --dry-run
```

The latter only applies to libraries, and warns of a change breaking before the day of publishing.

## Summary

- One command does it all, with one project file and one exact versions file.
- `check` checks, `build` compiles, `run` runs, `test` tests, `fmt` formats, `doc` documents and `publish` publishes.
- `--target`, `--release` and `--option` are valid for the first four.
- No option turns off conferences.
- `grizzly help` explains any subcommands and any error codes.

Chapter 35 closes the book, with a map of the path taken and suggestions on where to follow.
