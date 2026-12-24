# Research: The promise of text, and the arguments of a program

## R1. What a `str` promises (BUG-040)

- **Decision**: a `str` is a type of its own whose bytes are always valid UTF-8 (rules 1 to 3). ADR-0037.
- **Rationale**:
  - The owner wants Grizzly to serve programs that handle a lot of text in many languages. Those programs cut text by size and join it from blocks, and a cut letter does not show in English, where each letter has one byte.
  - The defect shows where it is made, and not later in a file or a message already sent.
  - The later chapters of the book already keep bytes (`const u8[]` from a port, a process or a network) and text apart.
  - It is the choice that is easier to undo: accepting more later breaks fewer programs than refusing more.
- **Cost**: two comparisons of one byte at a cut, a walk over each line read, and none for literals, copies and `Text`. Measured by SC-005.
- **Alternatives**:
  - **Meant as UTF-8 and not checked, as in Go**: no cost and no trap, and the first version of this plan. Text may be spoiled in silence, and each program has to remember to check.
  - **Checked only at the cut**: bytes that never were text would still pass.
  - **A cut that moves to the letter by itself**: `s[a..b]` would give another length than `b - a`, without saying it. `fit` does it with a name.

## R2. The type and its functions

- **Decision**:
  - `Ty` gains the case `Str`. `Ty::str()` returns it, and what reads a slice (length, position, cut, `for`, comparison, hash, the loans of `borrow`, the C type `grz_sl_u8`) goes through one function that gives the element and the permission of either. About 90 places name `Ty::Slice` today; each is visited.
  - `coerce` turns `Str` into a slice of `u8` with no code, and gives `E0202` the other way, with the function to call in its help.
  - A cut of a `Str` emits the check of `bounds` and then the one of `utf8`, which is left out at a position known to be 0 or the length.
  - `from_utf8`, `utf8_prefix` and `fit` are functions of `src/std/text.grz` (ADR-0026), reached through the type as `u32.parse` is, over one function that measures the valid beginning with the table of well-formed sequences of the Unicode standard (table 3-7). Making the `str` at the end is an operation only the library's own module can write.
  - `from_utf8` reuses `text.ParseError`, so no new error type is born.
- **Alternatives**: a struct `str` in the library, which would lose the literals and the views; `unsafe` in the library, which does not exist before stage 8.

## R2a. Reading a line

- **Decision**: the runtime validates the line in the buffer. `fs.read_line` returns `NotText`; `io.read_line` and `io.ask_str` write `?` over each invalid byte, which has the same size and stays in the buffer.
- **Rationale**: Chapters 5 to 11 read lines before the reader learns errors. What a person types is already UTF-8 on the three systems (BUG-024), so `?` shows only for a file sent through a pipe, and a program that needs the exact bytes reads bytes.
- **Alternatives**: `io.read_line` with an error, which every program of those chapters would treat before Chapter 11; U+FFFD, which has 3 bytes and may not fit.

## R3. Empty values (BUG-028)

- **Decision**: a function next to `zero_less` in `check` finds the first type inside a value that has no zero value (today only `fs.File`; plan 4 adds handles and other resources, plan 2 adds `fn`), stops at a struct that declares `Zero`, an optional and a slice, and gives `E0212` naming the field that holds it. `starting_value` uses it.
- **Rationale**: Chapters 22 and 24 already refuse a struct with a `fn` and a handle. A file is the same case.
- **Alternatives**: accept it and say so in Chapter 8: a `Log` that was never opened would exist and fail at its first use, which is what `E0212` avoids for the bare file.

## R4. The arguments in C (FEAT-101)

- **Decision**: only a program whose `main` has the parameter emits `int main(int argc, char **argv)` and calls `grz_args(argc, argv)` of the runtime, which returns the slice of slices. The other programs keep `int main(void)`.
  - Linux and macOS: one block of `argc - 1` slices from `malloc`, each pointing into `argv`. The block is kept in a static pointer, so the leak check of the sanitizers sees it.
  - Windows: `GetCommandLineW` and `CommandLineToArgvW`, declared in the runtime as the console functions are, then `WideCharToMultiByte`, with the flag that refuses half of a pair, into one block. `argv` of `main` is in the ANSI code page and loses letters. The first task confirms that the pinned toolchain links `shell32` without a flag; if not, the driver adds it.
  - Each argument is validated by the function of the lines (R2a) before `main`; the message names its position and not its bytes.
  - No memory at the start: a message on standard error and exit code 1, since no program line is to blame.
- **Checks**: `sigs` accepts the parameter when its type is the slice of `str`, `const` and by value; anything else is `E0205`. `borrow` treats it as any parameter.
- **Alternatives**: `wmain`, which asks LLVM-MinGW for `-municode`; a function `process.args()`, declined by the owner.

## R5. `grizzly run` and `--`

- **Decision**: `driver::run` splits the arguments at the first `--` before it reads any option, so `--format`, `--watch` and the rest are never taken from the part of the program. With `run`, the plain arguments after the input go before that part. The result travels as `OsString` to `run_program`, and `--watch` keeps it.
- `main.rs` and `bin/grz.rs` read `args_os` (BUG-042). The part of `grizzly` becomes `String`, or a usage error; plain arguments for the program after the input stay as they came.

## R6. A closed pipe (BUG-030)

- **Decision**: a small module `out` with the macros `out!` and `outln!`, which write to standard output and end the process with 141 on `BrokenPipe`, and `err!` and `errln!`, which ignore a failure. `print!`, `println!`, `eprint!` and `eprintln!` leave `src/`, held by clippy's `print_stdout` and `print_stderr` lints. Another failure to write to standard output, such as a full disk, is an error message and exit code 1.
- `test` and `run` leave a temporary folder: it is removed before the exit, by the place that made it registering it in `out`.
- **Alternatives**: restoring `SIGPIPE` to its default, which needs `unsafe` (ADR-0002) and does nothing on Windows; ignoring the failure and going on, which keeps a search of `--fuzz` running for nobody.

## R7. Paths on Windows (BUG-041)

- **Decision**: `grz_fs_open` on Windows turns the path into UTF-16 with `MultiByteToWideChar` and its flag that refuses invalid bytes, and opens with `_wfopen`. The other systems do not change.
- **Evidence**: read in the code, not yet seen failing. The first task writes a case with an accented name and runs it on Windows in CI before the fix. If it passes there, the bug is closed as not reproduced and rule 14 stays with its case.

## R8. Codes

One new error, `E0402` (a constant cut in the middle of a letter), in the family of positions known when compiling, and one new trap, `utf8`. `E0202` covers bytes where a `str` is expected, `E0205` the forms of `main`, and `E0212` the empty values. `fs.Error` gains `NotText`, so a `switch` over it without `else` needs the new case.
