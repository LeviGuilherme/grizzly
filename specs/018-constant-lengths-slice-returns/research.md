# Research: Named constant lengths and const slice returns

## R1. Why `u8[MAX]` works and `u8[lim.CAP]` does not

- **Decision**: compute the constants of an integer or `bool` type before the fields and the signatures (the round's case, `u8[MAX]` as a field, failed because constants were computed last), and extend the three places that only take a bare name: `Parser::looks_like_decl` (it accepts `[` followed by one token and `]`), `Parser::generic_args` (a name with a module is read as a type path) and `sigs::value_arg` (it resolves `ExprKind::Name` only).
- **Rationale**: the rule is already right for unqualified and imported constants; only the qualified form is missing. `looks_like_decl` will skip a balanced `[ ... ]` of tokens that can form an expression; `generic_args` keeps reading a type, and `sigs` turns a type path that names a constant into a value where a value parameter is expected, as it does for a bare name.
- **Alternatives considered**: a new syntax for constants in types (refused: the grammar already takes an expression); resolving constants in the parser (refused: the parser does not know modules).

## R2. The cascade `E0212` on `{error}`

- **Decision**: the zero-value check in `check` does not report on a type that already failed to resolve.
- **Rationale**: tests check every diagnostic of a case; the second one points at a line that has no defect of its own. The same rule already holds for other checks on `{error}`.
- **Alternatives considered**: keep it and expect two diagnostics in the cases (refused: it teaches nothing and breaks once fixed).

## R3. `const` at the start of an item and of a field

- **Decision**: at the top level and in `extend`, after `const` the parser reads a type and a name, then decides: `=` is a constant, `(` is a function whose result is a `const` type. A field and a generic argument accept a type that starts with `const`, through the same `type_expr` that parameters use.
- **Rationale**: one rule for `const T[]` everywhere, as Appendix E writes it, and as Chapters 21 and 22 use it (`const u8[] rest`, `const u8[]? next(...)`, `Iterator<const u8[]>`). The origin checks are those of `str`, which is a `const u8[]` already returned with `from(...)`.
- **Alternatives considered**: only the result of a function (refused: Chapter 21 needs the field and the generic argument, and the gap would come back in stage 6).

## R4. The vision

- **Decision**: edit `docs/product/VISION.md` in place: the problem (agent-written code, and the gap between full proofs and no guarantee, with Rattle as the example of full proofs), the target users (people who build AI infrastructure and who run agent-written code), the value proposition (diagnostics a tool can act on, a located trap as the net) and one success metric from IMP-048. Then `constitution generate` and `constitution check`.
- **Rationale**: the owner's decision of 2026-12-19 and the report comparing Grizzly with Rattle; the rule of `AGENTS.md` covers authorship only since that date.
