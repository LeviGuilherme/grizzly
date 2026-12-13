# Data model: Cases and errors

The entities are the compiler's own structures. Names are the ones the code will use; fields list only what the rules of `spec.md` need.

## Signatures (`sigs.rs`)

| Entity | Fields | Rules |
| --- | --- | --- |
| `EnumInfo` | `name`, `module`, `repr: Option<IntTy>`, `variants: Vec<VariantInfo>`, `methods`, `span` | Variant names are unique; a `repr` is required for `= value` and for `Type.from`; values are unique and fit `repr` |
| `VariantInfo` | `name`, `fields: Vec<(name, Ty)>`, `value: Option<i128>` | A variant with fields has no `= value` |
| `RangedInfo` | `name`, `base: IntTy`, `lo: i128`, `hi: i128` (exclusive) | `lo < hi`; both fit `base` |
| `FnInfo` (extended) | `contract: Option<Contract>` | Declared after the parameters with `where` |
| `Contract` | `conds: Vec<Expr>` (the `&&` terms), `span` | Uses only parameters, constants and compile-time functions |

## Types (`types.rs`)

| Variant | Meaning | Copy or move |
| --- | --- | --- |
| `Ty::Enum(EnumId)` | an enum | moved when any payload is a resource |
| `Ty::Opt(Box<Ty>)` | `T?` | as `T` |
| `Ty::Res(Box<Ty>, EnumId)` | `T!E`, `T` may be `void` | as `T` and `E` together |
| `Ty::Ranged(RangedId)` | a ranged integer type | copied |

Refused shapes: `Opt(Opt(_))`, `Opt(Res(..))`, `Res(_, e)` with `e` not an enum.

## Patterns

```text
Pattern = Wild                       // _
        | Bind(LocalId)              // a name
        | Lit(i128 | bytes)          // a fixed integer or text
        | Variant(EnumId, idx, Vec<Pattern>)
        | Some(Box<Pattern>) | None
        | Ok(Box<Pattern>)   | Err(Box<Pattern>)
```

`patterns.rs` takes `Vec<(Vec<Pattern>, Span)>` (rows of one column) and the scrutinee type, and returns the unreachable rows and, if not exhaustive, a witness value printed as the book writes it.

## Typed tree additions (`tast.rs`)

| Node | Introduced by | Removed by |
| --- | --- | --- |
| `TExprKind::EnumValue(EnumId, idx, Vec<TExpr>)`, `NoneValue`, `WrapSome`, `WrapOk`, `WrapErr` | `check` | `emit` |
| `TExprKind::Is(Box<TExpr>, Pattern)` | `check` | `emit` |
| `TExprKind::Try(Box<TExpr>, Option<WrapVariant>)` | `check` | `lower` |
| `TExprKind::Checked(Box<TExpr>)` | `check` | `lower` (arithmetic in non-trapping form) |
| `TExprKind::Panic(Vec<u8>)` | `check` | `emit` |
| `TExprKind::RangedConvert { sat: bool, .. }` | `check` | `emit` |
| `TStmt::Switch { scrutinee, cases: Vec<(Vec<Pattern>, Vec<TStmt>)>, default }` | `check` | `emit` |
| `TStmt::OrElse { target, value, fallback: ElseKind }` | `check` | `lower` |
| `TStmt::Defer(Box<TStmt>)` | `check` | `lower` |
| `TStmt::ContractCheck { fn_id, args }` | `lower` | `emit` |
| `TStmt::ErrorPath(Span, fn_id)` | `lower` | `emit` |

After `lower`, no `Try`, `Checked`, `OrElse` or `Defer` remains; `emit` panics in tests if it meets one.

## The error path (runtime)

A ring of 32 entries `{ const char *file; uint32_t line; const char *function; }`, a start index and a count. `grz_err_begin(file, line, fn)` starts a new path, `grz_err_step(file, line, fn)` adds a `try`, and `grz_err_report()` writes it. State: empty, then each new error begins it again; nothing to free.
