# Research: Closures, iterators and runes

## R1. The `fn` type in C (FEAT-031)

- **Decision**: a `fn` value is a struct of two addresses, the code and what was captured, as Chapter 22 says: `{ R (*call)(void *env, A...); void *env; }`, one C type per signature. A named function used as a value gets one small static function that ignores `env`.
- **Rationale**: one form for functions and closures, valid in a constant table, and no memory. Calling a function through a pointer of another type is undefined in C, so the small function is needed.
- **Alternatives**: a bare pointer for functions without capture, which makes two kinds of `fn`; code written on the stack, which many systems forbid.

## R2. A closure is a function and a struct

- **Decision**: `check` turns each closure into a function of its own and the list of its captures, each by `const` address, by address or by value. `emit` writes a struct with them and builds it on the stack of the block. With a parameter bound by a `fn` type, the argument of the template is the closure itself (`Ty::Closure(id)`), so the call is direct and Clang puts the body in the loop.
- **Rationale**: it is what the book says a closure is, and the phases after `check` see what they already know: a function, a struct and references.
- **Alternatives**: expanding the body at each use, which breaks `return` and the lines of the debugger.

## R3. The loans of a closure

- **Decision**: a closure is a reference whose origins are the variables it captured, with writing for those it changes. `borrow` treats its creation as taking those references, and its call as rule 6 says. A template instance is checked with the captures of each closure given.
- **Rationale**: Chapter 22 promises the same rules and the same errors as for any reference. A parameter of a `fn` type does not say whether it writes. Counting every call as a change would refuse two results in use at once, as in `longer(pick(a), pick(b))`, and a constant table of functions that return slices. So the one closure that needs it is refused where it is written: it changes a variable and gives a reference to the same variable.
- **Alternatives**: two types, one that reads and one that writes, as `Fn` and `FnMut` in Rust: more to learn, and the book has one.

## R4. `Closure<F, N>`

- **Decision**: a type of the compiler with the shape of the library: the address of the code, the address of the function that cleans up, or none, and `N` bytes with the alignment of the largest basic type. Moved and never copied. `[ ]` values are read only.
- **Rationale**: the type does not say what is inside, and it may be a file, which is not copied (Chapter 6). What is carried does not change because a call through `F` does not say that it changes the value; a behaviour with a state that changes is a struct with a method, as the book teaches.
- **Alternatives**: refusing what is not copied, against the book; `N` counted with the addresses, against its example of 4 bytes.

## R5. Interfaces with parameters and methods with a body (FEAT-032)

- **Decision**: `Sigs::ifaces` keeps the parameters, and a bound or a declaration keeps the arguments. A method with a body is a template with `Self` as a parameter bound by the interface; it is checked once, as a template, and instanced for each type that uses it.
- **Rationale**: the check of templates and their instances already exist (ADR-0026). One declaration per type makes the deduction of `T` have one answer.
- **Alternatives**: associated types, declined by the owner on 2026-12-20.

## R6. Iterators and `for`

- **Decision**: `for` over an iterator is rewritten in `check` as the `while` of Chapter 22 over a hidden variable. `Iterator` and the structs `Filter`, `Map`, `Limit`, `Skip` and `Items` are Grizzly, in `src/std/iter.grz`, loaded when a program uses them. Loops over ranges, arrays and slices keep the C they have.
- **Rationale**: no program that exists changes, and the methods serve as a test of what a program can write.
- **Risk**: chains make many small structs, which Clang must take apart. SC-002 measures it early, in the milestone of iterators and not at the end.

## R7. `rune` (FEAT-096)

- **Decision**: `Ty::Rune`, `uint32_t` in C. `runes()` is an iterator of the library over `mem.rune_at`, an operation that reads one letter and trusts the text (ADR-0037), with a short path for ASCII. `r.len()` compares three limits.
- **Alternatives**: an iterator that checks each letter again, which pays for what the type already promises; `u32` without a type of its own, which would let any number be a letter.

## R8. Blocks and formats

- **Decision**: `grz_fs_read` is `fread` with the errors of `fs.read_line`; at the first zero it looks at `ferror`. The formats are read by `check` when it reads the braces, and `emit` calls one function per kind of format, through the sink, so `Text.format` accepts them too.
- **Evidence to get**: on Linux, opening a directory works and reading it fails; the case of story 4 covers it.

## R9. Codes

No new code. `E0215` and `E0216` are in Appendix C and gain their explanations. `E0217` for a function with a body in an interface goes away.
