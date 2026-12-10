# Acceptance suite

Each case is a `.grz` file, or a directory with `main.grz` when the case uses several modules. The directives are comments at the top of the entry file.

## Folders

- `pass/`: the program compiles and runs. Checks the exit code and the standard output.
- `trap/`: the program compiles and ends with a run-time trap.
- `fail/`: the compiler refuses the program with the given error.

## Directives

| Directive | Meaning |
| --- | --- |
| `// expect-exit: N` | The process exits with code `N` |
| `// expect-stdout:` | The following `// text` lines are the expected standard output, one per line. The block ends at the first blank line or line that is not a comment |
| `// expect-trap: kind` | Exit code 101 and standard error contains `trap: kind` |
| `// expect-error: E0000 @ L` | The compiler exits with code 1 and reports `E0000` on line `L` of the file |

In a `fail/` case, the compiler may report additional errors, but the expected error must appear, and the C compiler must not be called.

## Rules

- Tests check the code and line of the error, never the text of the message.
- An existing test is not changed to make it pass. If it is wrong, it is fixed together with the matching requirement.
- Every new rule of the language comes with a case in `pass/` and one in `fail/`.
