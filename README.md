# Grizzly

Grizzly is a systems programming language written like C and checked like Rust, for people who want C's control without its undefined behaviour.

The compiler translates Grizzly to C11 and calls a C compiler, so a program runs wherever C runs. Every integer calculation, index and conversion is checked: a mistake stops the program with a message that names the Grizzly file and line, instead of silently producing a wrong result.

## Features

- Fixed-width integers (`i8` to `i64`, `u8` to `u64`, `usize`), `f32`, `f64` and `bool`, with no implicit narrowing.
- Overflow, division by zero, out-of-range indexes and conversions stop the program with a trap; `wrap(...)` and `sat(...)` choose wrapping or saturating arithmetic where it is wanted.
- Bits read and changed by name, with checked positions: `x.bit(3)`, `x.with_bit(3, true)`, `x.field(4, 3)`, `x.with_field(4, 3, 5)`.
- Functions, `if`, `while`, `for` over ranges, arrays and structs.
- Modules, one per file, with `pub` for what other modules may use.
- `std.io` for output (`io.println("{x}")`) and for reading numbers (`io.ask_u32("...")`).
- Errors with a code, the source line and a mark under the problem, all reported in one run.
- Debug information that points to the Grizzly lines, so `gdb` and `lldb` stop on them.

The language is being built stage by stage, following the book; today the compiler covers Chapters 1 to 4. See `docs/ROADMAP.md`.

## Requirements

- Linux, macOS or Windows.
- [Rust](https://rustup.rs), to build the compiler.
- A C compiler: Clang, the reference, or GCC. On Windows, Clang from LLVM (with the Visual Studio Build Tools) or MinGW-w64 GCC, on the `PATH`.

## Installation

Download the archive for your system from the [releases page](https://github.com/LeviGuilherme/grizzly/releases) (`x86_64-linux`, `aarch64-macos` or `x86_64-windows`), check it against `SHA256SUMS`, unpack it and put `grizzly` and `grz` on the `PATH`. You still need a C compiler (see Requirements).

Or build it from a clone of this repository:

```
cargo install --path .
```

Check the install:

```
grizzly --version
```

## Quick Start

1. Write `hello.grz`:

   ```
   import std.io;

   void main() {
       io.println("Olá, mundo!");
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
| `grizzly run <input>` | Compiles and runs, without leaving the executable behind |
| `grizzly check <input>` | Checks the program without generating C |
| `grizzly emit-c <input>` | Writes the generated C to standard output |

`grz` is the same command with a shorter name. A folder is a program whose entry point is `main.grz`, with its modules next to it. The exit code is 0 on success and 1 on a compile error. A program stopped by a trap exits with code 101 and writes `trap: <kind> at file:line`.

## Configuration

| Variable | Default | Effect |
| --- | --- | --- |
| `CC` | the first of `clang`, `cc`, `gcc` on the `PATH` | The C compiler to call |
| `GRIZZLY_CFLAGS` | empty | Extra flags for the C compiler, added after `-std=c11 -g -O0` |

## Troubleshooting

- **`no C compiler found`**: install Clang or GCC, or set `CC` to the compiler's path.
- **`the C compiler failed; this is a defect of the Grizzly compiler`**: the program is valid Grizzly and the generated C should always compile. Please open an issue with the program.

## Documentation

### The book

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
| `python docs/tools/check_grammar.py` | Parses every code block of the book with the grammar in `docs/grammar/grizzly.lark` |

Edit only the Portuguese text. A translation can be corrected by hand in its `.po` file, and the correction is kept as long as the Portuguese sentence does not change. Terms listed in `docs/po/glossary.txt` are never translated.

### Technical documentation

- `TECDOC.md`: index of the architecture pages and decision records.
- `docs/product/`: vision and technical specification.
- `tests/README.md`: the acceptance suite.

## Contributing

Contributions are welcome; read [CONTRIBUTING.md](CONTRIBUTING.md) first.

| Command | What it does |
| --- | --- |
| `cargo test` | Unit tests, the debugger test and the acceptance suite |
| `cargo test --test suite -- <filter>` | Only the suite cases whose path contains the filter |
| `python3 docs/tools/extract_cases.py` | Regenerates `tests/book/` from the book's programs |
| `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` | Format and lint, as CI runs them |

## License

Grizzly is source-available. You can read, use, study and modify it, and contributions are welcome.

- **Compiler, tools, documentation and tests:** [Functional Source License 1.1, ALv2 Future License](LICENSE) (FSL-1.1-ALv2). Any use is allowed except offering it in a commercial product or service that competes with Grizzly. Each version becomes Apache-2.0 two years after its release.
- **Runtime (`src/rt/`):** [MIT No Attribution](LICENSE-RUNTIME) (MIT-0).
- **Your programs:** programs compiled with Grizzly, including the generated C code, are yours, with no obligation toward this project.

Copies and forks must keep the [NOTICE](NOTICE) and may not use the Grizzly name or logo; see [TRADEMARKS.md](TRADEMARKS.md).

Versions published before this change remain available under the MIT license.
