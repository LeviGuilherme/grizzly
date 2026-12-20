---
title: C Runtime
summary: 'The C header embedded in every generated program: traps, checked operations and output.'
code: [src/rt, src/rt/debug]
---

# C Runtime

The C header embedded in every generated program: traps, checked operations and output.

## Responsibilities

The C header `grz_rt.h`, embedded in the compiler binary and included by every generated file. It holds every operation that can fail at run time, so the emitter never writes raw C arithmetic, division, shift or conversion. It has no allocator and no threads; its only global state is the output flag, the sink of the printing functions, the place of the last call into the library and the error path described below, and a file is the only resource it holds. It is licensed under MIT-0 because it ends up in every compiled program.

## Structure

- `GRZ_ASSUME(cond)`: a fact the compiler proved, given to Clang as `__builtin_assume`, and nothing under any other compiler. `emit` can write it for the proven range of a field and for a position whose check was removed; both kinds are off until they make no program slower ([ADR-0029](../adr/0029-proven-facts-are-given-to-clang-only-where-they-make-no-prog.md)).
- `grz_trap(kind, file, line)`: writes `trap: <kind> at file:line` to standard error and exits with code 101. It is declared `_Noreturn` and, with Clang and GCC, `cold` and `noinline`, so the C compiler keeps the trap path out of hot loops and a check costs a compare and a branch that is not taken.
- `static inline` functions for checked index, division, conversion and shift, and for conversions inside `checked(...)`, which set a flag instead of trapping.
- Addition, subtraction, multiplication and negation in five variants per integer type: checked (trap `overflow`), `wrap`, `sat`, and the variant of `checked(...)`, which sets a flag on overflow so that the expression gives `none`. A choice without a jump uses a fifth variant, `grz_f<op>_<T>`, which sets its own flag and returns the wrapped value, with `grz_f<op>k_<T>` comparing with the limit when the second operand is a constant ([ADR-0020](../adr/0020-a-pure-checked-choice-is-emitted-without-a-jump-for-clang.md)).
- Bits by name: `bit`, `with_bit`, `field` and `with_field` per integer type, done with masks in the unsigned type; a position out of the type is trap `bounds`, and a `with_field` value that does not fit the field is trap `convert`.
- Output functions used by `std.io`: integers in decimal, `bool`, floating point and text.
- `grz_assert_begin` and `grz_assert_end`: a false `assert` writes `assert failed at <file>:<line>: <condition>`, then the program writes its message, and the program exits with 101 like every trap ([ADR-0023](../adr/0023-tests-run-one-per-process-and-fmt-keeps-the-author-s-lines.md)).
- `io.ask_<T>` support: writes the question, reads a line and asks again until it is a number in range; the end of the input is trap `input`.
- Rotations `rotl` and `rotr` per integer type: the count is taken modulo the width and never traps.
- Slices: `grz_sl_u8`, the C type of `str` (a pointer and a length), and `grz_slice_check`, the range check of `a[i..j]` (trap `bounds`). `io.read_line` and `io.ask_str` read one line into a buffer, cut to its size, and return the slice of it that was filled. A line is read with the stream locked once (`flockfile`) and its bytes taken with `getc_unlocked`; Windows keeps `getc`. Standard output keeps the C library's buffer: the print functions set `grz_out_pending`, defined once next to the C `main`, and reading a line or asking a question flushes standard output only when something was written since the last flush, so a question is always shown before the program waits and a program that only reads pays no flush per line. The C `main` calls `grz_start` first, which gives standard input a 64 KiB buffer, so a program that reads a lot makes few read calls; a read from a terminal or a pipe still returns what is there, so an interactive program never waits for the buffer to fill.
- The sink of the printing functions: every `grz_print_*` writes through `grz_out`, to standard output, or, while `grz_sink` points at a buffer, into that buffer. `Text.format` (Chapter 16) takes the values of the format first, so what computing them prints still reaches standard output, then points the sink at a buffer of the text's capacity on the stack; a write that would overflow marks the sink `full` and the text keeps what it had. The sink also counts every byte asked (`need`): a `Text` with an allocator is written into the free part of its block, grows once to that size when it did not fit, and is written again.
- The memory of `mem.heap`: `grz_sys_alloc`, `grz_sys_grow` and `grz_sys_free` over `malloc`, `realloc` and `free`, which give back the empty slice on failure, never a trap; `std.mem` turns it into `mem.Error.OutOfMemory`. `grz_pad` gives the bytes to an aligned address, for the arena.
- `grz_site`: the file and line of the last call from the program into the standard library written in Grizzly (`std.list`, `std.text`, `std.map`, `std.mem`). The checks inside the library trap with this place, so `xs.remove(9)` past the end names the line of the program, where the defect is, and never a line of `std/list.grz`.
- `grz_parse_f64` and `grz_parse_f32`: the value of a decimal number that `std.text` has already checked, by `strtod` and `strtof` on a copy on the stack, ended with a zero; a text longer than 780 bytes is written as `0.<digits>e<exponent>` (at most 780 significant digits, a `1` standing for any dropped digit that is not zero, and an exponent held to six digits), so a text of any length needs no allocation; false when the result is infinite, which is `ParseError.Range`.
- `grz_fnv` and `grz_hash_mix`: FNV-1a over bytes and the combination of the hashes of the fields, for the `Hash` the language gives to floats, `Text`, enums with data (the tag, then the fields of its variant) and the structs made of them. `grz_hash_int` hashes an integer, a `bool` and an enum without data with one multiply by the golden ratio of SplitMix64 and the high half folded into the low one ([ADR-0035](../adr/0035-a-reference-to-one-value-is-a-result-or-a-local-and-a-map-re.md)).
- `std.fs`: `grz_file` (a `FILE *`), `grz_fs_open` and `grz_fs_read_line`, which report an `fs.Error` as a number (0 for success, then `NotFound`, `Denied` and `Other`) and write their value through a pointer ([ADR-0015](../adr/0015-opening-and-reading-a-file-return-an-fs-error-writing-still.md)), `grz_fs_write` (trap `io`), and `grz_drop_grz_file`, which closes a file once and does nothing on a file that was moved out (zero). A file opened for writing has no stdio buffer (`setvbuf` with `_IONBF`): each `fs.write` reaches the system at once, so a failure such as a full disk is trap `io` on the line of the write instead of a loss at close, and another handle on the same file sees what was written. Buffered writing, when the book needs it, is an explicit writer with a `flush` that reports its error.

- `grz_test_input`: the input of a test that receives bytes, read from the file the runner names into a block of exactly its size, so a read past its end is a report of the sanitizers.
- `grz_fuzz.h`, included only in the program `grizzly test --fuzz` builds (`GRZ_FUZZ`): the search ([ADR-0036](../adr/0036-integration-tests-are-dependents-of-the-package-and-the-fuzz.md)). The callbacks of Clang's `trace-pc-guard` count the hits of each edge in one byte, those of `trace-cmp` keep the operands of comparisons as words to try, and `grz_fuzz_main` runs the test over and over with inputs changed from a corpus, keeping an input that reaches a new bucket of any edge, and copying each input, before its run, into the file it shares with `grizzly` (`mmap`, or `MapViewOfFile` on Windows). None of it is instrumented.

- The debugger's formatters ([ADR-0034](../adr/0034-the-language-server-is-the-compiler-and-the-debuggers-show-g.md)): `debug/grizzly_gdb.py` and `debug/grizzly_lldb.py`, installed in `share/grizzly/debug/`, show slices, arrays, `T?`, `T!E` and enums as Grizzly writes them, by the C names `emit` gives (`grz_sl_<T>`, `grz_arr_<T>_<N>`, `grz_opt_<T>`, `grz_res_<T>_<E>`, `grz_u8`, `grz_i8`); a byte slice that is printable UTF-8 is shown as text. Under `GRZ_DEBUG` (the development build) each enum has a string `grz_dbg_<C name>` with its variants, and on ELF the GDB script is embedded in the section `.debug_gdb_scripts`, so GDB loads it once its safe path allows; a frame filter hides the `grz_t*` temporaries. LLDB loads its script with `command script import`. The release build has none of them.

- The error path ([ADR-0016](../adr/0016-an-error-union-is-a-c-struct-with-a-flag-and-a-union-and-its.md)): a ring of the last 32 places (file, line, function) where an error started or a `try` passed it on, defined once next to the C `main` and compiled only when `GRZ_ERROR_PATH` is set, as in the development build. `grz_err_report` writes it under the `error:` line when `main` returns an error, and `grz_eprint_*` write values to standard error.

## Behavior

Checked arithmetic uses the overflow builtins of GCC and Clang; wrapping arithmetic is done in unsigned types and converted back. Divisors and shift counts are checked before the operation, and the shifted value is always unsigned. Trap kinds: `bounds`, `convert`, `div`, `shift`, `overflow`, `input` (stage 1), `io` (stage 2, now only for `fs.write`), `panic` (stage 3, `grz_panic`, which writes `trap: panic at <file>:<line>: <text>`) and `contract` (stage 3, a call that breaks the contract of the function, at the line of the call). A conversion into a type with a range is tested by the generated C, which calls `grz_trap` with `convert`. The header is marked as a system header, so `-Wall -Wextra` on the generated program does not report its unused functions.

## Interfaces

Included by the C that the [compiler](compiler.md) emits. Calls only the C standard library.

## Decisions

- [ADR-0003](../adr/0003-emit-c11-and-rely-on-an-existing-c-compiler.md): emit C11, with all checked operations in the runtime.
- [ADR-0007](../adr/0007-clang-as-the-reference-c-compiler-gcc-still-supported.md): Clang as the reference C compiler; the runtime relies on the builtins GCC and Clang share.
- [ADR-0015](../adr/0015-opening-and-reading-a-file-return-an-fs-error-writing-still.md): opening and reading a file report an `fs.Error`; writing still traps.
- [ADR-0016](../adr/0016-an-error-union-is-a-c-struct-with-a-flag-and-a-union-and-its.md): the error path, kept only in the development build.
- [ADR-0020](../adr/0020-a-pure-checked-choice-is-emitted-without-a-jump-for-clang.md): the flag-setting operations of a choice without a jump.
- [ADR-0034](../adr/0034-the-language-server-is-the-compiler-and-the-debuggers-show-g.md): the debuggers show Grizzly through Python formatters.
- [ADR-0023](../adr/0023-tests-run-one-per-process-and-fmt-keeps-the-author-s-lines.md): `assert` stops like a trap, with its own first words.
- [ADR-0026](../adr/0026-the-standard-library-is-written-in-grizzly-and-embedded-in-t.md): the standard library is written in Grizzly and embedded in the compiler.
- [ADR-0029](../adr/0029-proven-facts-are-given-to-clang-only-where-they-make-no-prog.md): proven facts are given to Clang only where they make no program slower.
- [ADR-0035](../adr/0035-a-reference-to-one-value-is-a-result-or-a-local-and-a-map-re.md): the hash of an integer key.
- [ADR-0036](../adr/0036-integration-tests-are-dependents-of-the-package-and-the-fuzz.md): the input of a test that receives bytes, and the engine of the fuzzing search.
