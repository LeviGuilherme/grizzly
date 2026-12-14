# Contract: generated C, runtime and standard library

## C layout

| Grizzly | C |
| --- | --- |
| enum without data | the representation type (`uint8_t` by default, or the declared one), with one C `enum` constant per variant |
| enum with data | `struct { uint8_t tag; union { struct { ... } Variant; ... } as; }` |
| `T?` for `str` and slices | the slice struct, `none` when `ptr == NULL` |
| other `T?` | `struct { bool some; T value; }` |
| `T!E` | `struct { bool is_err; union { T ok; E err; } as; }`; `void!E` has no `ok` member |
| ranged type | its base type |
| `switch` on an enum | a C `switch` on the tag, one block per case, no fall-through |
| `switch` on text | a chain of `if` with length and byte comparison |
| `try` | a temporary, `if (t.is_err) { cleanup; return ...; }` |

## Runtime (`src/rt/grz_rt.h`)

- `grz_panic(file, line, text)`: trap `panic`.
- `grz_trap` gains the kinds `panic` and `contract`.
- `grz_add_chk_*`, `grz_sub_chk_*`, `grz_mul_chk_*`, `grz_neg_chk_*` and checked conversions: return `false` on overflow and write the result through a pointer.
- `grz_err_begin`, `grz_err_step`, `grz_err_report`: the error path of `research.md` R10, compiled only when `GRZ_ERROR_PATH` is set.
- `fs` functions return a status that `emit` turns into `fs.Error`.

## Standard library

| Function | Stage 2 | Stage 3 |
| --- | --- | --- |
| `fs.open(str path)` | `fs.File`, trap `io` | `fs.File!fs.Error` |
| `fs.create(str path)` | `fs.File`, trap `io` | `fs.File!fs.Error` |
| `fs.read_line(ref fs.File file, ref u8[] buffer)` | `str`, trap `io` | `str!fs.Error` |
| `fs.write(ref fs.File file, str text)` | trap `io` | unchanged |
| `fs.Error` | — | `enum { NotFound, Denied, Other }` |
| `Type.from(n)` for an enum with representation | — | `Type?` |
| `Name.sat(x)` for a ranged type | — | `Name` |
