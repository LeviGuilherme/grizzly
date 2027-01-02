<p align="center"><img src="docs/brand/grizzly-icon.svg" alt="Grizzly" width="120"></p>

# Grizzly

Grizzly is a C-like systems programming language, as fast and light as C and as safe and robust as Rust, for people who want C's control without its undefined behaviour. If you write C, C++, C#, Java, Go or JavaScript, you already read Grizzly: declarations, operators, control flow, structs and functions are written as in C, with no macros and no headers, and the new rules are few.

The compiler translates Grizzly to C11 and calls a C compiler, so a program runs wherever C runs. A project in C moves to Grizzly one module at a time: each side calls the other directly. Every integer calculation, index and conversion is checked: a mistake stops the program with a message that names the Grizzly file and line, instead of silently producing a wrong result.

**Documentation**: [*The Grizzly Language*](https://grizzly-lang.org/en/), the book that teaches and defines the language, in Portuguese, English, French and Spanish ([book being written](https://grizzly-lang.org/dev/en/)), and the [specification](https://grizzly-lang.org/dev/spec/), its rules one by one with the tests that prove them, written stage by stage.

## Features

- Fixed-width integers (`i8` to `i64`, `u8` to `u64`, `usize`), `f32`, `f64` and `bool`, with no implicit narrowing.
- Overflow, division by zero, out-of-range indexes and conversions stop the program with a trap; `wrap(...)` and `sat(...)` choose wrapping or saturating arithmetic where it is wanted.
- Bits read and changed by name, with checked positions: `x.bit(3)`, `x.with_bit(3, true)`, `x.field(4, 3)`, `x.with_field(4, 3, 5)`.
- Bits counted by one instruction of the processor, with an answer for every value: `x.trailing_zeros()`, `x.leading_zeros()`, `x.count_ones()`.
- Functions, `if`, `while`, `for` over ranges and over the elements of arrays, arrays and structs.
- Slices and text (`u8[]`, `str`, `a[i..j]`), with checked positions; checks proven unnecessary are left out. A `str` is always valid UTF-8: a cut in the middle of a letter stops the program, or does not compile when the text is constant, and `str.from_utf8`, `str.utf8_prefix` and `s.fit(n)` make one from bytes or from a size.
- `ref` and `const ref` parameters, marked with `&` at the call when the function changes the argument, and references to one value as results and locals (`ref Sensor top = busiest(&sensors);`, `ref? V` when it may be missing).
- Single ownership checked at compile time: a reference never outlives its origin, its origin does not change while it is in use, and a resource such as an open file is moved, never copied, and closed exactly once.
- Methods, functions called on the type, `Self`, named arguments (`set_alarm(&clock, .hour = 7, .minute = 30)`), results that must be used or discarded with `_ =`, struct equality and constant tables.
- Enums with data and an exhaustive `switch` with patterns; `is` to test a value against a pattern.
- Optionals (`T?`, `none`, `is some`, `else`) instead of null, and errors as values (`T!E`, `try`, `try ... else`), with the path of an error that reaches `main`.
- `defer` for cleanup at every exit of a block, `checked(...)` for arithmetic that gives `none` instead of trapping, and `panic`.
- Contracts (`u8 double(u8 percent) where percent <= 100`), checked at compile time when the arguments are known and at the call otherwise, and types with a range (`type Percent = u8 in 0..101;`); both remove the checks they make unnecessary.
- Modules, one per file, with `pub` for what other modules may use, and `import a.b as c` to give one another name.
- Packages: `grizzly.toml`, dependencies on a folder or on a Git repository with a version (`crc = { git = "...", version = "1.4" }`), a lock with the commit and a SHA-256 of each dependency, a mirror for locked versions, `vendor/` for builds without the network, and incremental builds that compile again only the modules that changed, in parallel.
- Collections with no hidden memory: `List<T, N>`, `Text<N>` and `Map<K, V, N>` with a fixed capacity, and `List<T>`, `Text` and `Map<K, V>` that grow in an allocator you pass, an arena (`mem.Arena`, reset in rounds) or `mem.heap`; a collection never outlives its arena, `Map.find` and `Map.edit` reach a value where it is, and `sort`, `format` and `parse` work on them.
- Generics checked once where they are written: `struct Queue<T, usize N> where N > 0`, functions whose types are deduced (`pick(true, 10, 20)`), and each use compiled to its own code, as if written by hand for its types.
- Interfaces declared on purpose (`struct Thermometer : Sensor`, or `extend u32 : Sensor` beside the interface), conditional ones (`Pair<T> : Show if T: Show`), the library's `Eq`, `Ord`, `Hash`, `Show`, `Add` and `Copy` behind the operators, and `ref dyn Sensor` for one copy of the code over values of several types.
- Functions as values and closures: `u32 fn(u32) add = x => x + step;` borrows the variables around it, with the rules of any reference; `Closure<F, N>` keeps one that takes copies with it, with no memory allocated; and a template that receives a closure (`F: bool fn(u8)`) has its body in the loop, with no call.
- Iterators: a type with a `next` method works in `for`, and `filter`, `map`, `limit`, `skip`, `any`, `all`, `find` and `count` chain over lists, slices and iterators of your own, compiled to a single loop. Interfaces take parameters (`Iterator<u64>`) and may bring methods already written.
- Letters of any language: `for (r in text.runes())` gives each one as a `rune`, always a valid code point, and `text.push(r)` writes it.
- Texts in any language compared, ordered, searched, trimmed, changed and walked by words, parts and lines, with no copy unless the name says so and in time that never grows faster than the text; and `r.is_letter()` and the others, by Unicode 17.0.
- `from(...)` in a signature to say where a returned reference comes from, or which parameter keeps a reference to another (`from(items: arena)`), when the default rule is too cautious.
- `std.io` for output (`io.println("{x}")`), reading numbers (`io.ask_u32("...")`) and lines (`io.read_line(&buffer)`), and formats for tables (`{b:02x}`, `{b:c}`); `std.fs` to open, create, write and read files, by line or in blocks of bytes, where opening and reading give errors as values.
- The arguments of the program in `void main(const str[] args)`, already checked as text.
- Errors with a code, the source line and a mark under the problem, all reported in one run.
- Functions that run while the program is compiled: a constant, a length or an `assert` outside functions may call the program's own functions, with every check on and a limit of steps, so a table of 256 numbers is in the program and the function that made it is not.
- One program for several targets, with no preprocessor: `targets` in `grizzly.toml`, `std.target`, `std.build` and options of the package in an ordinary `if`, which leaves the other side out, and `grizzly check --all-targets` and `--all-options` to check every one.
- Templates that look at their type: `T.size`, `T.name`, `T.kind`, `T is Interface`, and a `for` over `T.fields` or `T.variants` that becomes the same C as the lines written by hand for each field.
- Programs for a chip with no operating system, the ESP32-S3 and the Arduino Uno (`--target esp32s3`, `--target atmega328p`): `grizzly toolchain esp32s3` brings its compiler and its emulator, and `grizzly run` shows the serial port of the emulator, or of the board with `--port`. The checks stay on, a stack that does not fit is an error of the build, and blink and a serial echo for the Uno take 1.02 and 1.11 times the C.
- Tasks and interrupts on both chips: the same `task.group_in`, channels and `sleep` of a computer, switched by a timer of the chip, with stacks whose size the compiler works out; a value whose `handle` runs at each interrupt, where a wait is a compile error; `Critical` for the data they share, `hardware.wait_until` for a wait with a limit and `hardware.lend` for memory given to the hardware.
- `on_trap`, the function a program writes to say what happens at a trap: on a computer it receives the kind, the file and the line, and on the Arduino Uno a number that `grizzly` translates.
- Structs with an exact form: named bits (`@as(u32)`, `@bits(8, 1)`), `@packed`, `@align(n)`, and `to_be` and `from_be` for the order of the bytes.
- Registers described by a struct (`@at(0x14) Reg<u32> divider;`) and reached by a signed line, `unsafe hardware.at(0x6000_0000)`: `unsafe` turns no check off, and `grizzly check --unsafe` lists every one in the program and in its dependencies.
- Raw pointers (`Ptr<T>`, never null, and `Ptr<T>?` where one may be missing), read and written only under `unsafe`, and `grizzly test --checked`, which says where one used memory that is not its own.
- Calls to C with nothing written again by hand: `import c "sqlite3.h" as sqlite;` reads the header, and a small file beside it (`sqlite3.bind.toml`) says what a header cannot, so that a pointer and its length become a slice and `unsafe` leaves the call.
- Functions for C and for any language that calls it: `@export("name")`, also for the ones that C calls back, and `grizzly build --lib`, which writes a header, a static library and a shared one.
- Chips that Grizzly does not know: a package with the start, the memory map and a few functions of the chip is a target like the others, with tasks and interrupts; the two of `tests/chips/`, an ARM Cortex-M3 and a RISC-V of 64 bits, run the acceptance suite.
- Restrictions: `forbid = ["recursion", "trap"]` in `grizzly.toml`, or `@no_traps` on one function, and the compiler refuses the place that breaks it, calls to other packages included.
- Vectors: `Vector<i32, 8>` adds, subtracts and multiplies lane by lane with one overflow check for all of them, `vector.dot` is the step of a neural network, also on the vector unit of the ESP32-S3, and `F16`, `Bf16` and `Packed` keep weights in 16, 8, 4, 2 or 1 bits. The digits of a result are the same in every processor, and `--cpu` compiles for a newer one.
- Debug information that points to the Grizzly lines, so `gdb` and `lldb` stop on them, and scripts for both that show `str`, slices, optionals, errors, enums, letters and closures as Grizzly writes them.
- Tests in the language: functions marked `@test`, `assert(cond, "text {x}")`, `@trap(bounds)` for a test that must stop with a trap, and `grizzly test`, which runs each test in its own process, in parallel, with the sanitizers on Linux and macOS; tests never reach the executable. The files of a package's `tests/` folder are integration tests that import the package by its name, and a test that receives bytes (`const u8[] data`) runs with its saved inputs; `grizzly test --fuzz <test>` searches, guided by the paths the code takes, for an input that makes it trap, reduces it and saves it.
- `grizzly fmt`, the one style of the language, which keeps comments and the author's line breaks.
- Tools that read the compiler: diagnostics and traps as JSON Lines with the edits that fix them (`--format json`), `grizzly help <code>` for every error code, `grizzly fix`, `--watch`, `check --traps` (the checks the compiler could not prove), `grizzly doc` with examples that run as tests, and `grizzly lsp`, the language server.

The language is being built stage by stage, following the book; today the compiler covers Chapters 1 to 18, 21 to 27, 29, 30 and 32, the packages of Chapter 14, the tests of Chapter 20 that a single program can use, `grizzly fmt` and the tools of Chapter 34. See `docs/ROADMAP.md`.

## How Grizzly compares

The [same code in six languages](https://grizzly-lang.org/compare.html), side by side, shows what each compiler does with 24 short programs.

Grizzly aims to be as fast and light as C and as safe and robust as Rust, and it is measured in public. At the end of every stage the same programs and the same classic defects are written in Grizzly, C, C++, Rust, Go and Blood, built and run the same way, and the report is committed as it is. These are the tables of the latest one, [v0.8.0](bench/results/v0.8.0-evaluation.md), on Linux; <!-- readme-ok --> the report also has memory, executable size, start-up, build time and the list of weak points with their causes.

Time of each program as a ratio to C (lower is faster; every check of Grizzly is on):

| Program | C | Grizzly | C++ | Rust | Rust, overflow checked | Go | Blood |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `c_callbacks` | 1.00 | 1.01 | 1.02 | 1.01 | 1.01 | 30.19 | 1.00 |
| `c_calls` | 1.00 | 0.99 | 1.00 | 1.46 | 1.46 | 21.50 | 1.44 |
| `generic_queue` | 1.00 | 0.89 | 0.98 | 1.03 | 0.97 | 2.16 | 1.14 |
| `graph` | 1.00 | 0.90 | 1.19 | 0.93 | 0.94 | 1.03 | 0.84 |
| `hailstone` | 1.00 | 1.02 | 1.01 | 1.00 | 1.68 | 1.57 | 1.66 |
| `iter_chain` | 1.00 | 0.46 | 1.05 | 0.79 | 0.69 | 1.16 | 0.77 |
| `letters` | 1.00 | 0.88 | 1.20 | 0.89 | 0.90 | 1.51 | 2.73 |
| `list_ops` | 1.00 | 0.95 | 1.19 | 1.12 | 1.35 | 1.72 | 4.37 |
| `loop_proven` | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 2.21 | 1.00 |
| `loop_runtime` | 1.00 | 1.00 | 1.00 | 0.98 | 0.98 | 1.16 | 0.74 |
| `map_lookup` | 1.00 | 0.13 | 0.72 | 0.67 | 0.67 | 1.11 | 0.13 |
| `modules` | 1.00 | 0.76 | 1.01 | 0.75 | 1.26 | 1.17 | 1.23 |
| `print_heavy` | 1.00 | 0.86 | 1.00 | 0.88 | 1.33 | 1.55 | 1.18 |
| `probe` | 1.00 | 0.45 | 0.96 | 0.63 | 0.56 | 0.56 | 0.61 |
| `quant_dot` | 1.00 | 0.30 | 0.62 | 0.62 | 1.52 | 2.66 | 0.78 |
| `registry` | 1.00 | 0.69 | 1.47 | 1.06 | 1.02 | 1.26 | 1.13 |
| `ring_buffer` | 1.00 | 0.60 | 1.00 | 0.67 | 0.77 | 1.96 | 0.70 |
| `text_build` | 1.00 | 0.21 | 0.67 | 0.55 | 0.56 | 0.45 | 0.30 |
| `text_parts` | 1.00 | 0.91 | 1.05 | 1.39 | 1.40 | 1.66 | 2.91 |
| `vector_dot` | 1.00 | 1.12 | 1.01 | 1.24 | 1.24 | 7.46 | 1.01 |
| `vector_sum` | 1.00 | 1.63 | 0.67 | 0.54 | 1.65 | 4.45 | 1.46 |

Grizzly is within 2% of C's time or under it in 19 of the 21 programs and behind in `vector_sum` and `vector_dot`. Its executables are 4 to 12 KB larger than C's. The goal is equality with C and Rust on every program.

Time of the programs with tasks as a ratio to Go; a program that Blood cannot express has no number:

| Program | Go | Grizzly | Blood |
| --- | --- | --- | --- |
| `counter_server` | 1.00 | 0.79 | 0.64 |
| `sensor_pipeline` | 1.00 | 0.62 | 1.23 |
| `task_idle` | 1.00 | 1.09 | - |
| `task_ping` | 1.00 | 0.93 | 2.32 |
| `task_start` | 1.00 | 1.20 | 1.27 |
| `task_workers` | 1.00 | 0.58 | 0.93 |

What happens to a program with a classic defect (`compile`: refused by the compiler; `run, line`: stopped at run time, naming the line; `run`: stopped without naming it; `silent`: the program went on):

| Defect | C | Grizzly | C++ | Rust | Rust, overflow checked | Go | Blood |
| --- | --- | --- | --- | --- | --- | --- | --- |
| data_race | silent | compile | silent | compile | compile | silent | compile |
| div_zero | run | run, line | run | run, line | run, line | run, line | run, line |
| index | silent | run, line | silent | run, line | run, line | run, line | run, line |
| narrowing | silent | compile | silent | compile | compile | compile | compile |
| null | silent | compile | silent | run, line | run, line | run, line | compile |
| overflow | silent | run, line | silent | silent | run, line | silent | run, line |
| uninitialized | silent | compile | silent | compile | compile | silent | compile, other line |
| use_after_free | silent | compile | run | compile | compile | silent | compile |

To run it again: `python3 bench/evaluate.py` ([bench/README.md](bench/README.md)).

### One module at a time

A project in C does not have to be written again to use Grizzly. This is the whole of `crc.c`, one module of a project, in Grizzly:

```c
import std.pointer: Ptr;

@export("crc32_update")
pub u32 crc32_update(u32 crc, Ptr<const u8> data, usize len) {
    u32 rest = ~crc;
    for (i in 0..len) {
        rest ^= u32(unsafe data.offset(i).read());
        for (_ in 0..8) {
            bool low = rest.bit(0);
            rest >>= 1;
            if (low) {
                rest ^= 0xEDB88320;
            }
        }
    }
    return ~rest;
}
```

`grizzly build crc --lib --release` writes `libcrc.a` and `crc.h`, and the Makefile of the project takes the library in the place of `crc.c`. Nothing else changes, and the tests of the project are the same ([tests/c/project](tests/c/project)). Calling C from Grizzly costs what it costs in C, and a call from C adds a check of the thread (`c_calls` and `c_callbacks` in [bench](bench/README.md)).

## Requirements

- Linux (x86_64), macOS (Apple silicon) or Windows (x64).
- Nothing else to build programs: the installers bring Grizzly's own Clang, the only supported C compiler. On Linux it needs the C library's development files (`libc6-dev` or `glibc-devel`) and on macOS Apple's command line tools; the installer offers both.
- [Git](https://git-scm.com), only for packages that depend on a Git repository.
- [Rust](https://rustup.rs), only to build the compiler from source.

## Installation

**Windows**: download `grizzly-<version>-x86_64-windows-setup.exe` from the [releases page](https://github.com/LeviGuilherme/grizzly/releases/latest) and run it. It installs for your user without administrator rights (or for every user, if you choose), and adds Grizzly to the `PATH`. It also downloads Grizzly's Clang (LLVM-MinGW, 182 MB), checks it and installs it with Grizzly, which uses it automatically; check "Also add Clang to the PATH" to call `clang` yourself. The installer is not signed yet, so Windows may show "Windows protected your PC": choose **More info**, then **Run anyway**. If you unchecked it, or the download failed, the last page offers a checked box to download and install Clang before closing; you can also install the same Clang yourself:

```
winget install -e --id MartinStorsjo.LLVM-MinGW.UCRT
```

For scripts: `setup.exe /VERYSILENT /CURRENTUSER`. Uninstall from Settings > Apps > Installed apps.

**Linux, macOS and the Unix shells of Windows**:

```
curl -fsSL https://grizzly-lang.org/install.sh | sh
```

The script checks the download against the release's `SHA256SUMS`, installs `grizzly` and `grz` in `~/.grizzly/bin`, Grizzly's Clang in `~/.grizzly/toolchain` (about 100 MB on Linux, 65 MB on macOS), and adds `~/.grizzly/bin` to the `PATH` in your shell profile. If the system lacks what that Clang needs, it asks whether to install it and does it in the same terminal: the C library's development files with the package manager and `sudo` on Linux, Apple's command line tools on macOS. Options go after `sh -s --`: `--version v0.1.0` for another release, `--prefix <dir>` for another folder, `--no-modify-path` to leave the profiles alone, `--uninstall` to remove it, `--with-c-compiler` or `--no-c-compiler` to answer that question in advance. Run `sh install.sh --help` for the full list.

The same command works in MSYS2, Git Bash and Cygwin on Windows: it installs the Windows build in `~/.grizzly/bin` and offers Clang through `pacman` in MSYS2 or `winget` in the other shells. The `PATH` change reaches that kind of shell only; for cmd and PowerShell, use the `setup.exe`.

**By hand**: download the archive for your system from the [releases page](https://github.com/LeviGuilherme/grizzly/releases) (`x86_64-linux`, `aarch64-macos` or `x86_64-windows`), check it against `SHA256SUMS`, unpack it and put `grizzly` and `grz` on the `PATH`.

**From source**, on any system with Rust and Clang, in a clone of this repository (a Grizzly built this way uses `clang` from the `PATH`):

```
cargo install --path .
```

Open a new terminal and check the install:

```
grizzly --version
```

## Quick Start

1. Write `hello.grz`:

   ```
   import std.io;

   void main() {
       io.println("Hello, world!");
   }
   ```

2. Run it:

   ```
   grizzly run hello.grz
   ```

3. Build an executable next to the file with `grizzly build hello.grz`.

## Usage

| Command | What it does |
| --- | --- |
| `grizzly build <file.grz or folder>` | Compiles to an executable next to the input; `-o <path>` chooses another place |
| `grizzly run <input> [argument]... [-- <argument>...]` | Compiles and runs with these arguments, without leaving the executable behind; everything after `--` goes to the program, options too |
| `grizzly check <input>` | Checks the program without generating C |
| `grizzly emit-c <input>` | Writes the generated C to standard output |
| `grizzly test <input> [text]` | Runs the `@test` functions whose full name (`module.name`) contains the text, or all of them; `--list` shows the names without running them |
| `grizzly test <input> --fuzz <test> [--seconds n] [--max-len n]` | Searches for an input that breaks a test that receives bytes, reduces it and saves it in `tests/inputs/<test>/`; needs Clang |
| `grizzly new <name> [--lib] [--container]` | Creates a package: `grizzly.toml`, `src/main.grz` (or `src/lib.grz`), a test, a `.gitignore` and a Git repository |
| `grizzly add <name> --path <folder>` or `--git <url> [--version X.Y]` | Adds a dependency and updates `grizzly.lock`; `grizzly remove <name>` takes it out |
| `grizzly update [names]` | Chooses again the newest accepted versions of the Git dependencies, or of the ones named |
| `grizzly vendor` | Copies the Git dependencies into `vendor/`, so the package builds without `git` or the network |
| `grizzly fmt <files or folders> [--check]` | Rewrites every `.grz` file in the one style; `--check` changes nothing and exits with 1 when a file is out of style |
| `grizzly fix [input] [--dry-run]` | Applies the fixes the diagnostics carry, then reports the errors left; `--dry-run` only counts them |
| `grizzly doc [folder] [--list] [--open]` | Writes the pages of the public modules to `build/doc/`; `--list` prints the public items |
| `grizzly help <code or subcommand>` | Explains an error code (`grizzly help E0210`), with a failing program and the same program fixed |
| `grizzly lsp` | The language server, for editors, over standard input and output |

`check` also takes `--traps`, which lists the places where the program can still stop with a trap, and `--docs`, which warns about public items without documentation (`--deny-warnings` turns warnings into errors). `--all-targets` checks a package once for each target of its `grizzly.toml`, and `--all-options` once more for each boolean option changed. `--option name=value` gives an option of the package its value, in `build`, `run`, `check`, `test` and `emit-c`. `--format json` makes `check`, `build`, `run` and `test` write diagnostics and traps as JSON Lines on standard error. `--watch` makes `check`, `run` and `test` run again when a file of the package changes.

`--release` makes `build`, `run` and `test` compile the C with optimization (`-O2`); every check stays on. Without it the C is not optimized (`-g -O0`), so a debugger stops on every Grizzly line.

`grz` is the same command with a shorter name. Without an input, a command uses the package of the nearest folder above with a `grizzly.toml`, whose program is `src/main.grz` and is built into `build/<name>`. A folder without a project file is a program whose entry point is `main.grz`, with its modules next to it. The exit code is 0 on success and 1 on a compile error, a failed test or, with `fmt --check`, a file out of style. A program stopped by a trap exits with code 101 and writes `trap: <kind> at file:line`.

## Packages

A package is a folder with a `grizzly.toml` and its modules in `src/`:

```sh
grizzly new probe          # grizzly.toml, src/main.grz, a test, a Git repository
cd probe
grizzly add ansi --path ../ansi
grizzly add crc --git https://github.com/example/crc.git --version 1.4
grizzly run                # builds build/probe and runs it
```

`import ansi;` reads the dependency's `src/lib.grz` and `import ansi.color;` its `src/color.grz`. A Git dependency takes the newest tag `vX.Y.Z` its version accepts (`1.4` means any 1.x from 1.4), and `grizzly.lock` records its commit and a SHA-256 of its files, so every build uses the same code until `grizzly update`. Git repositories are fetched with the installed `git` into the cache (`~/.grizzly/cache`); `grizzly vendor` copies them into `vendor/` for builds without the network. A second build compiles again only the modules that changed. Chapter 14 of the book describes it all.

## Editors

Every release attaches `grizzly-<version>.vsix`, which colors Grizzly code in VS Code, VSCodium and Cursor: install it with `code --install-extension grizzly-<version>.vsix`. The grammar it uses, `editors/grizzly.tmLanguage.json`, also works in Sublime Text and JetBrains IDEs. The extension starts `grizzly lsp`, for errors as you type, completion, hover, go to definition, rename and fixes, and gives the debugger scripts to CodeLLDB and the C/C++ extension. Neovim, Helix and Zed use the Tree-sitter grammar in `editors/tree-sitter/`. Every release also attaches `grizzly-skill-<version>.zip`, a skill in the `SKILL.md` format, generated from the book, that describes the language and the loop of `check`, `fix` and `test` ([editors/README.md](editors/README.md)).

## Configuration

| Variable | Default | Effect |
| --- | --- | --- |
| `CC` | Grizzly's Clang (`~/.grizzly/toolchain`), else `clang`, `gcc` or `cc` on the `PATH` | Another C compiler to call, without support; Grizzly warns when it is set |
| `GRIZZLY_HOME` | `~/.grizzly` (`%LOCALAPPDATA%\grizzly` on Windows) | Where the cache of Git dependencies is kept, in `cache/` |
| `GRIZZLY_CFLAGS` | empty | Extra flags for the C compiler, added after `-std=c11 -g -O0` (or `-std=c11 -O2` with `--release`) |

## Troubleshooting

- **`no C compiler found`**: run `grizzly toolchain`, which downloads the Clang of your version of Grizzly into the installation (Linux x86_64, macOS arm64 and Windows x86_64); `grizzly --version` shows the C compiler it uses.
- **`grizzly` is not found after installing**: open a new terminal, so it reads the new `PATH`. On Linux and macOS you can also run `. ~/.grizzly/env` in the current one.
- **`install.sh` says there is no build for your system**: build from source with `cargo install --path .`.
- **`E0307` because `git` is not found**: Git dependencies are fetched with the `git` on the `PATH`; install it, or build from a `vendor/` folder made with `grizzly vendor`.
- **`the C compiler failed; this is a defect of the Grizzly compiler`**: the program is valid Grizzly and the generated C should always compile. Please open an issue with the program.

## Documentation

### The book

Read it online at [grizzly-lang.org/en](https://grizzly-lang.org/en/), the book of the latest release (`main`). The book being written (`dev`) is at [grizzly-lang.org/dev/en](https://grizzly-lang.org/dev/en/).

The language is described in a book written with [mdBook](https://rust-lang.github.io/mdBook/), in `docs/`. It is written in Portuguese (`docs/src`) and published in Portuguese, English, French and Spanish. The translations are kept in `docs/po`, one catalog per language, and are produced by machine translation.

To build it you need `mdbook`, `mdbook-i18n-helpers` and Python:

```
cargo install mdbook mdbook-i18n-helpers
pip install -r docs/tools/requirements.txt
```

| Command | What it does |
| --- | --- |
| `python docs/tools/book.py sync` | Translates the Portuguese text that is new or has changed |
| `python docs/tools/book.py build` | Builds the four languages into `docs/site/` |
| `python docs/tools/book.py all` | Does both |
| `python docs/tools/spec.py check` | Holds the specification (`docs/spec/`) to its rules; `book.py build` builds it with the book |
| `python docs/tools/check_grammar.py` | Parses every code block of the book with the grammar in `docs/grammar/grizzly.lark` |
| `python docs/tools/continuity.py check` | Holds the pages to the continuity sheet (`docs/continuity.toml`): the box of each chapter, and what it assumes, presents and promises |
| `python docs/tools/page_links.py check` | Checks that each translation names the same chapters as the Portuguese; the build turns those mentions into links |
| `python docs/tools/transcripts.py` | Runs the programs of the book in the four languages and compares the output with the one each page shows (after `cargo build`) |

Edit only the Portuguese text. A translation can be corrected by hand in its `.po` file, and the correction is kept as long as the Portuguese sentence does not change. Terms listed in `docs/po/glossary.txt` are never translated, and what repeats in the book (the title of a page, a fixed label, a word of the book's project) has one translation in each language, in `docs/po/terms.toml`.

### Technical documentation

- `TECDOC.md`: index of the architecture pages and decision records.
- `docs/product/`: vision and technical specification.
- `tests/README.md`: the acceptance suite.

## How Grizzly is built

Grizzly is built with coding agents, and not by vibe coding. Every feature follows the same path, the [Dev Cycle Protocol](https://github.com/Levix-Digital/dev-cycle-protocol) with [Spec Kit](https://github.com/github/spec-kit): a written specification, a plan the owner approves, the implementation, the tests the book defines and a release candidate the owner accepts or refuses. A small fix or a correction to the documentation takes a shorter path, named in its pull request. Nothing is merged without the owner.

What keeps the result honest is in this repository, for anyone to check:

- The book defines the language, and every example in it is a case of the acceptance suite (`tests/`), which also runs with the C compiler's sanitizers.
- Each feature has its specification (`specs/`), its plan (`docs/plans/`) and its decisions with the alternatives refused (`docs/adr/`); what is still to do is in `docs/BACKLOG.md` and `docs/ROADMAP.md`.
- Every stage ends with an integration round that runs everything delivered so far and fuzzes the compiler, and with an evaluation against C, C++, Rust, Go and Blood committed as it is, including the programs where Grizzly is behind (`bench/results/`).
- The owner uses the language as each stage lands, following the book, and part of the backlog comes from that use.

Commits and pull requests carry no tool attribution: a change is signed by the person who answers for it, whether it was written by hand or with an agent (see [CONTRIBUTING.md](CONTRIBUTING.md)).

## Contributing

Until v1.2.0 is released, when the compiler is written in Grizzly, the project takes from outside reports of defects, failing cases for the acceptance suite and programs for the performance suite and the safety set, and no change to the compiler or the language; after it, code and proposals for the language are welcome too. <!-- readme-ok --> Read [CONTRIBUTING.md](CONTRIBUTING.md) first.

| Command | What it does |
| --- | --- |
| `cargo test` | Unit tests, the debugger test and the acceptance suite |
| `cargo test --test suite -- <filter>` | Only the suite cases whose path contains the filter |
| `python3 docs/tools/extract_cases.py` | Regenerates `tests/book/` from the book's programs |
| `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` | Format and lint, as CI runs them |
| `python3 bench/run.py` | Times the performance suite against C, Rust and Go ([bench/README.md](bench/README.md)) |

## License

Grizzly is source-available, not open source. You can read, use, study and modify it.

- **Compiler, tools, documentation and tests:** [Functional Source License 1.1, ALv2 Future License](LICENSE) (FSL-1.1-ALv2). Any use is allowed except offering it in a commercial product or service that competes with Grizzly. Each version becomes Apache-2.0 two years after its release.
- **Runtime (`src/rt/`):** [MIT No Attribution](LICENSE-RUNTIME) (MIT-0).
- **Your programs:** programs compiled with Grizzly, including the generated C code, are yours, with no obligation toward this project.

Copies and forks must keep the [NOTICE](NOTICE) and may not use the Grizzly name or logo; see [TRADEMARKS.md](TRADEMARKS.md).

Versions published before this change remain available under the MIT license.
