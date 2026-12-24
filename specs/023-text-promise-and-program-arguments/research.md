# Research: The promise of text, and the arguments of a program

## R1. What a `str` promises (BUG-040)

- **Decision**: a `str` is a `const u8[]` meant as UTF-8 and not checked (rules 1 to 4). ADR-0037.
- **Rationale**:
  - In the compiler `str` and `const u8[]` are one type (`Ty::str()` is `Slice(u8)`), and the book uses it so: Chapter 6 makes a `str` from a `u8[]` buffer, and a test receives bytes as `const u8[]`.
  - Nothing unsafe follows from bytes that are not text. The runtime never decodes them without checking.
  - The input of a real program is not always UTF-8: a log in Latin-1, a file name on Linux. A program that copies or searches it should not stop.
  - No check is paid at a slice or a read, which keeps `probe` and `text_build` where they are.
- **Alternatives**:
  - **Always valid, checked, as in Rust**: `str` becomes a type of its own; a slice that cuts a letter is a new trap, one comparison at each end; bytes become a `str` through a function that returns an error; `io.read_line` and `fs.read_line` check what they read and need an error for it; an argument or a path that is not UTF-8 needs an answer of its own. The guarantee is real, and the price is paid by every program that reads input. Chapters 5, 6, 8, 9, 11 and 20 would change. If the owner chooses it, this plan is written again.
  - **Checked only at the slice**: bytes that never were text would still pass, so the promise would still be false.

## R2. `is_utf8`

- **Decision**: a function of `src/std/text.grz`, written in Grizzly (ADR-0026) and reached as `s.is_utf8()` on a `str` by the way `parse` is reached, and on both forms of `Text`. It walks the bytes with the table of well-formed sequences of the Unicode standard (table 3-7): the first byte gives the length and the range of the second byte, and the others go from `80` to `bf`.
- **Alternatives**: a function of the runtime in C, faster to write and against ADR-0026; a function `text.valid(s)`, which hides from the completion of a `str`.

## R3. Empty values (BUG-028)

- **Decision**: a function next to `zero_less` in `check` finds the first type inside a value that has no zero value (today only `fs.File`; plan 4 adds handles and other resources, plan 2 adds `fn`), stops at a struct that declares `Zero`, an optional and a slice, and gives `E0212` naming the field that holds it. `starting_value` uses it.
- **Rationale**: Chapters 22 and 24 already refuse a struct with a `fn` and a handle. A file is the same case.
- **Alternatives**: accept it and say so in Chapter 8: a `Log` that was never opened would exist and fail at its first use, which is what `E0212` avoids for the bare file.

## R4. The arguments in C (FEAT-101)

- **Decision**: only a program whose `main` has the parameter emits `int main(int argc, char **argv)` and calls `grz_args(argc, argv)` of the runtime, which returns the slice of slices. The other programs keep `int main(void)`.
  - Linux and macOS: one block of `argc - 1` slices from `malloc`, each pointing into `argv`. The block is kept in a static pointer, so the leak check of the sanitizers sees it.
  - Windows: `GetCommandLineW` and `CommandLineToArgvW`, declared in the runtime as the console functions are, then `WideCharToMultiByte` into one block. `argv` of `main` is in the ANSI code page and loses letters. The first task confirms that the pinned toolchain links `shell32` without a flag; if not, the driver adds it.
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

No new error code and no new trap. `E0205` covers the forms of `main`, and `E0212` the empty values.
