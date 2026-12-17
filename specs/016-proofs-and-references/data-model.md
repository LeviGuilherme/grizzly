# Data model: Proofs and references

The entities are the compiler's own data between phases (the pipeline's stage contracts).

## Scope end (`borrow`)

- **What**: a step of the borrow graph at the end of a block, holding the variables declared in that block.
- **Made**: by the flow builder for each `TStmt::Block`, `if` branch, loop body, `switch` case and `else` block, and before each `return`, `break` and `continue` for the blocks they leave.
- **Effect**: each loan that points into an ended variable is marked dead. A later use of its holder is `E0504` at the loan's span, with a note at the use (R1).

## Reach of a type (`sigs`)

- **What**: `can_point_into(holder: &Ty, place: &Ty) -> bool`, whether some reference inside `holder` could point to a place inside a value of type `place`. This covers the value itself, its fields and its elements at any depth of its own storage, not what its references point to.
- **Rules**:
  - a slice of `T` reaches any `T` inside the place;
  - `ref dyn I` reaches any value inside the place whose type implements `I`;
  - `Ty::Error` reaches anything.
- **Used**: by `borrow` at a call under the cautious rule (R2).

## Fact (`bounds`)

- **What**: a range an integer expression stays in at a point of the program.
- **Subject**: a local variable, or a field path from a local or parameter (`queue.count`).
- **Kinds**: the subject below a number, below a value parameter, or below the length of a slice variable, and an interval `lo..=hi`.
- **Sources**:
  - the range types and contracts of today;
  - the `for` loops and `then` branches of today;
  - the negation of a condition after an early exit;
  - a remainder by the length;
  - an equality guard combined with an upper bound;
  - the proven range of a field.
- **Killed by**: an assignment to the subject or to any prefix of its path, `&` or `take` of it or of a prefix, a later part of the condition that made it, for a field any call that receives its variable, and leaving the branch that made it.
- **Never about**: a `@cell` field, which changes through any `const ref` to its struct.

## Field range (`fields`)

- **What**: a field of a struct, by struct and field index, with the interval `lo..=hi` its values stay in, proven over its module.
- **Holds only for**: private integer fields of structs with at least one private field.
- **Proof**: inductive. The interval holds zero, and every write in the module (literals, also in module constants, assignments, compound assignments, `&` of the field) yields a value in the interval, assuming every proven field range on entry to the function.
- **Output**: `FieldRanges`, a map from (struct, field) to interval, read by `bounds` (facts) and `emit` (assumptions).
