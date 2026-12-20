# Tasks: Named constant lengths and const slice returns

**Input**: `specs/018-constant-lengths-slice-returns/spec.md`, `plan.md`, `research.md`

The book changes first in every phase (ADR-0004). Then the cases of `tests/etapa-5/` are written, and seen failing on `dev`, before the code that makes them pass. An existing case is never changed to make it pass. At the end of every phase:

- `cargo test` (with the sanitizers), `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` pass.
- `python docs/tools/check_grammar.py` and `python docs/tools/extract_cases.py --check` pass.
- The milestone's pull request carries the `bench/run.py` table against `dev`.

## Phase 1: Setup

- [x] T001 `tests/etapa-5/pass/` and `tests/etapa-5/fail/`, read by `tests/suite.rs` like the earlier stages; the directive `// expect-errors: N` in `tests/suite.rs` and `tests/README.md`, so a case proves a refusal brings no cascade

## Phase 2: Named lengths (US1, P1, M1, FEAT-082)

- [x] T002 [US1] `docs/src/ch04-conceitos-comuns.md` (arrays) and `docs/src/ch18-generics.md` (value parameters): the length and the value argument are a number, a value parameter or an integer constant known at compile time, also `lim.CAP`; the value fits in `usize`. `docs/src/ap-c-erros.md`: the chapters of `E0205`, `E0703` and `E0201` for lengths. Translations in `docs/po/`
- [x] T003 [P] [US1] `tests/etapa-5/pass/`: `u8[lim.CAP]` as a local, a field, a parameter; `Shelf<u8, lim.CAP>` equal to `Shelf<u8, 3>`; `const u8 SMALL`; `lim.CAP * 2`; a constant computed from another module's constant
- [x] T004 [P] [US1] `tests/etapa-5/fail/`: `E0205` for a `str` constant, `E0703` for a negative one and for `where N > 0`, `E0201` for a length of zero and for a qualified name that is a function, `E0302` for a private constant; each with one diagnostic
- [x] T005 [US1] `src/parser.rs`: `looks_like_decl` skips a balanced `[ ... ]`; unit tests for `a[lim.CAP] = 1;` (R1)
- [x] T006 [US1] `src/sigs.rs`: constants of an integer or `bool` type computed before fields and signatures; `value_arg` resolves a qualified constant, and a type path naming a constant in a value position (R1)
- [x] T007 [US1] `src/check.rs`: no zero-value diagnostic on a type that failed to resolve (R2)

## Phase 3: Const slices as types (US2, P1, M2, FEAT-083)

- [x] T008 [US2] `docs/src/ch06-dono-unico.md` and `docs/src/ch18-generics.md`: `const T[]` wherever a type is written, as a result under the `from(...)` rules of `str`; the grammar of Appendix E already takes it (`docs/tools/check_grammar.py` passes); `docs/tools/extract_cases.py` reads a function whose result starts with `const`. Translations in `docs/po/`
- [x] T009 [P] [US2] `tests/etapa-5/pass/`: a function and a method returning `const u32[]` with `from`; `const u8[]?` and `const u8[]!Error`; a field `const u8[] rest`; a generic argument `const u8[]`; a top-level `const u32 LAST = 10;` beside them
- [x] T010 [P] [US2] `tests/etapa-5/fail/`: `E0501` when the caller changes an origin while the result is used; `E0504` for a slice of a local array returned
- [x] T011 [US2] `src/parser.rs`: after `const` at the top level and in `extend`, `=` makes a constant and `(` a function; fields and generic arguments take a `const` type; unit tests (R3)
- [x] T012 [US2] `docs/architecture/compiler.md`: the parser section, edited in place

## Phase 4: Vision (US3, P2, M3, ADJ-012)

- [x] T013 [US3] `docs/product/VISION.md`: the problem, the target users, the value proposition and a success metric for AI systems (R4)
- [x] T014 [US3] `constitution generate`, then `constitution check`; the generated `.specify/memory/constitution.md` committed

## Phase 5: Close

- [x] T015 `architecture-docs build_index`, `architecture-docs check_docs`, `user-docs check_readme`, `software-design check_design`: zero errors
- [ ] T016 `backlog close FEAT-082 FEAT-083 ADJ-012` with the pull requests, on merge; the plan's milestones checked
