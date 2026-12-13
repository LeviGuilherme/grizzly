# Contract: diagnostics and traps

The user-facing contract of the compiler is its messages. Tests check the code and the line, never the text (`tests/README.md`); the text follows the book's console blocks.

## Compile-time errors

| Code | When | Reported at | Notes and help |
| --- | --- | --- | --- |
| `E0601` | A `switch` does not handle every value | the `switch` | names the first missing value (`Command.Toggle`, `err _`, `default`) |
| `E0602` | A `T?` used where a `T` is expected | the use | help: `is some`, `else` or `switch` |
| `E0603` | A `case` that an earlier one already covers | the `case` | note at the earlier case |
| `E0604` | A `T!E` used where a `T` is expected, outside `try` | the use | help: `try`, `try ... else`, `is err`, `switch` |
| `E0605` | `try` in a function that cannot return that error | the `try` | help: declare `void!E` (as the book shows for `main`); note with the candidate variants when the wrap is ambiguous |
| `E0210` | A call statement whose `T!E` result is not used | the call | as in Chapter 7 |
| `E0214` | A known value that breaks a contract or a range | the value | note: `the contract is declared at <file>:<line>` for contracts |

Other refusals of the stage (an `else` block that can reach its end, `T??`, `T!E` with `E` not an enum, a binding under `||`) use the existing code of the closest rule in Appendix C; if none fits, a new code is proposed to the author before it is used.

## Traps

| Kind | When | Output |
| --- | --- | --- |
| `panic` | `panic("text")` | `trap: panic at <file>:<line>: text`, exit 101 |
| `contract` | A contract fails at run time | `trap: contract at <file>:<line>` (the call), exit 101 |
| `convert` | `Name(x)` outside the range | as the existing `convert` trap |
| `io` | `fs.write` fails | unchanged from stage 2 |

## An error that reaches `main`

```console
error: ConfigError.File(fs.Error.NotFound)
  at config.grz:52 in load
  at main.grz:9 in main
```

Written to standard error; exit code 1. Values are written as `Type.Variant`, with the payload in parentheses, recursively. The optimized build writes only the first line.
