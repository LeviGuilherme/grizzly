# Feature Specification: Named constant lengths and const slice returns

**Feature Branch**: `feat/018-constant-lengths-slice-returns`

**Created**: 2026-12-20

**Status**: Draft

**Input**: The first of the four plans of stage 5 of the roadmap (`specs/roteiro.md`), release v0.5.0, in the order the owner chose on 2026-12-20 ("four plans in sequence"): the two gaps the integration round of v0.4.0 found between the grammar of Appendix E and the compiler, FEAT-082 (a named constant as the length of an array and as a value argument of a generic) and FEAT-083 (`const T[]` as the type a function returns), and ADJ-012 (name AI systems in the vision). The owner agreed to the rules of FEAT-082 and FEAT-083 on 2026-12-19 and approved the direction of ADJ-012 on 2026-12-19. The book in `docs/src/` stays the source of truth: each rule is written in the book first, and the compiler and the acceptance suite follow it (ADR-0004). The other three plans of the stage (packages; diagnostics as data and the tools; integration tests and fuzzing) follow this one.

## What the compiler does today

Reproduced on `dev` at the merge of v0.4.0 (`1920e95`):

| Program | Today | The grammar and the rule |
| --- | --- | --- |
| `const usize MAX = 4;` then `u8[MAX] buf = {};` and `Shelf<u8, MAX> s = {};` | Compiles | Accepted |
| `import lim: CAP;` then `u8[CAP]` and `Shelf<u8, CAP>` in a function | Compiles | Accepted |
| `const usize MAX = 4;` then `u8[MAX] b;` as a field, or `Shelf<u8, MAX>` in a signature | `E0205` "`MAX` is not a number": constants were computed after the fields and signatures (the case the round found) | Accepted |
| `import lim;` then `u8[lim.CAP] other = {};` in a function | `E0002`, the statement is not read as a declaration | Accepted |
| `u8[lim.CAP] b;` as a field or a parameter | `E0201` "not a value known at compile time" | Accepted |
| `Shelf<u8, lim.CAP>` | `E0205` "`N` is a value, and this is a type", then a cascade `E0212` on `{error}` | Accepted |
| `const str NAME = "x";` then `u8[NAME]` | `E0205`, then a cascade `E0212` on `{error}` | Refused with one error, `E0205` |
| `const i32 NEG = -1;` then `u8[NEG]` | `E0703`, then a cascade `E0212` | Refused with one error, `E0703` |
| `const u32[] first(const u32[] xs) from(xs) { ... }` | `E0002`: `const` at the start of an item is read as a constant | Accepted |
| `const u32[] head(const ref Self it) from(it.rest)` as a method | `E0002` | Accepted |
| `const u32[] rest;` as a field of a struct | `E0002` "expected a type, found `const`" | Accepted (Chapter 21 needs it) |

## Clarifications

### Session 2026-12-20

- Q: How is stage 5 split? → A: Four plans in sequence, this one first (owner, 2026-12-20).
- Q: Does FEAT-083 cover only the return type, or `const T[]` wherever a type is written (a field, a generic argument such as `Iterator<const u8[]>`, the element of an optional or a result)? → A (proposed, confirmed at plan approval): wherever a type is written, because the grammar of Appendix E has one rule for it (`type: CONST? (REF DYN?)? plain_type`) and Chapter 21 uses a field `const u8[] rest` and `Iterator<const u8[]>`. A function's result, a field and a generic argument follow the same origin rules as `str`.
- Q: Does a constant from another module count as a length? → A (proposed, confirmed at plan approval): yes, written `lim.CAP` or imported by name; only a `pub` constant is visible, as every other name of a module.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The length of an array names a constant (Priority: P1)

A programmer keeps the size of a buffer in one constant, in the module that uses it or in another, and writes that name wherever the size appears: in a variable, a field, a parameter, and as the value argument of a generic. Changing the constant changes every use.

**Why this priority**: it is a gap between the grammar the book publishes and the compiler, found by the integration round; every program with a shared size meets it.

**Independent Test**: the cases of `tests/etapa-5/pass/` with a named length compile and run; the cases of `tests/etapa-5/fail/` stop with the code and line written in them.

**Acceptance Scenarios**:

1. **Given** `import lim;` and `pub const usize CAP = 3;` in `lim.grz`, **When** `u8[lim.CAP] other = {};` is compiled in a function, **Then** it compiles and `other.len()` is 3.
2. **Given** the same module, **When** `u8[lim.CAP] b;` is a field of a struct and `void f(u8[lim.CAP] b)` a function, **Then** both compile.
3. **Given** `struct Shelf<T, usize N>`, **When** `Shelf<u8, lim.CAP> s = {};` is compiled, **Then** it compiles, and `Shelf<u8, lim.CAP>` and `Shelf<u8, 3>` are the same type.
4. **Given** a constant of an integer type other than `usize` whose value fits in `usize` (`const u8 SMALL = 3;`), **When** it is the length of an array, **Then** it compiles.
5. **Given** `const str NAME = "x";`, **When** `u8[NAME]` is compiled, **Then** one error, `E0205` on `NAME`, and no other.
6. **Given** `const i32 NEG = -1;`, **When** `u8[NEG]` is compiled, **Then** one error, `E0703` on `NEG`, and no other.
7. **Given** a constant of `lim` that is not `pub`, **When** `u8[lim.HIDDEN]` is compiled, **Then** `E0302` on `lim.HIDDEN`, as for any private name of another module.
8. **Given** `u8[lim.CAP * 2]`, **When** it is compiled, **Then** it compiles: a qualified constant enters the same arithmetic as a local one.

---

### User Story 2 - A function returns a read-only slice (Priority: P1)

A programmer writes a function that returns part of a slice it received, of any element type, as they already do with `str`. They declare where the result comes from with `from(...)` and the compiler holds the caller to it.

**Why this priority**: it is the second gap the round found, and Chapters 21 and 22 depend on it (`const u8[]? next(ref Self it)`, a field `const u8[] rest`).

**Independent Test**: the cases of `tests/etapa-5/pass/` that return, store and pass a `const T[]` compile and run; the cases of `tests/etapa-5/fail/` that break the origin rules stop with the code and line of the same rule for `str`.

**Acceptance Scenarios**:

1. **Given** `const u32[] first(const u32[] xs) from(xs) { return xs[0..1]; }`, **When** it is compiled and called, **Then** it compiles and returns the first element.
2. **Given** a method `const u32[] head(const ref Self it) from(it.rest)` of a struct, **When** it is compiled, **Then** it compiles.
3. **Given** `const u8[]?` and `const u8[]!Error` as result types, **When** they are compiled, **Then** both compile.
4. **Given** a struct with a field `const u8[] rest`, **When** it is built from a slice of an array and read, **Then** it compiles and runs.
5. **Given** a function that returns a `const T[]` with two slice parameters and no `from`, **When** the caller changes one of them while the result is in use, **Then** the same error that `str` gives in that case (Chapter 18, `E0501`).
6. **Given** a function that returns a slice of its own local array, **When** it is compiled, **Then** the error `str` gives for a reference that outlives its origin (`E0504`).
7. **Given** a top-level `const u32 LAST = 10;`, **When** it is compiled, **Then** it is still a constant: `const` followed by a type and a name and `=` is a constant, and followed by a type, a name and `(` is a function.

---

### User Story 3 - The vision says who Grizzly serves in AI systems (Priority: P2)

Someone reading the vision learns that Grizzly aims to be a reference for people who build AI systems on two fronts: code written by coding agents is safe to run without anyone writing proofs, and Grizzly is a language for writing AI infrastructure (inference, model servers, tools for agents, on servers and on small chips). The problem statement compares this with languages that ask for written proofs.

**Why this priority**: it is a change to the product baseline, not to the compiler, and later items of the stage (diagnostics as JSON, `grizzly explain`, the skill generated from the book, the public study) rest on it.

**Independent Test**: `docs/product/VISION.md` has the direction in its problem, target users, value proposition and success metrics; the constitution is generated again and its checker passes; nothing in the change credits an AI as author or source.

**Acceptance Scenarios**:

1. **Given** the vision, **When** it is read, **Then** the problem names code written by coding agents and the gap between full formal proofs (Rattle's approach) and no guarantee at all.
2. **Given** the target users, **When** they are read, **Then** people who build AI infrastructure and people who run agent-written code are named, without removing the primary user (embedded and firmware developers).
3. **Given** the success metrics, **When** they are read, **Then** one metric comes from the public study of agent-written programs (IMP-048), measured and published later in the stage.
4. **Given** the constitution, **When** it is generated from the changed vision, **Then** `constitution check` passes.

### Edge Cases

- A constant whose value is computed from another constant of another module (`pub const usize TWICE = lim.CAP * 2;`): accepted as a length.
- A qualified name that is a function, a type or a module, not a constant: refused with `E0201` "not a value known at compile time", once.
- A length of zero (`const usize NONE = 0;` and `u8[NONE]`): `E0201` "an array needs at least one element", as for `u8[0]`, once, without the cascade `E0212` it gives today.
- A value argument checked by a `where` on the generic (`where N > 0`) with a qualified constant: the same `E0703` as with a number.
- A name of a module that collides with a local variable: the existing rule of Chapter 14 for names decides; nothing new.
- `const ref T` at the start of a function's result, already refused: the result of a function is never a `ref`; nothing changes.
- The statement `u8[lim.CAP] other = {};` must not change how `a[lim.CAP] = 1;` (an assignment to an element) is read.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The book MUST state, in Chapter 4 (arrays) and in Chapter 18 (value parameters), that the length of an array and a value argument of a generic is a number, a value parameter or an integer constant known at compile time, also a `pub` constant of another module written with its module (`lim.CAP`), and that the value must fit in `usize`; Appendix C MUST list the codes of the refusals.
- **FR-002**: The compiler MUST accept a qualified constant as the length of an array in a local variable, a field, a parameter, a result type and a generic argument, and as a value argument of a generic.
- **FR-003**: The compiler MUST refuse a constant of a type that is not an integer with `E0205`, and an integer constant that is negative or does not fit in `usize` with `E0703`, with one diagnostic and no cascade on the declaration that uses it.
- **FR-004**: The book MUST state, in Chapter 6 (slices) and in Chapter 18 (the origin of references), that `const T[]` of any element type is a type wherever a type is written, also as the result of a function, under the same `from(...)` rules as `str`.
- **FR-005**: The compiler MUST accept `const T[]`, `const T[]?` and `const T[]!E` as the result of a function and of a method, as the type of a field, and as a generic argument, with the origin checks that `str` has.
- **FR-006**: The parser MUST tell a top-level constant (`const T NAME = ...;`) from a function whose result starts with `const` (`const T[] name(...)`) by what follows the type and the name, as the grammar of Appendix E already allows.
- **FR-007**: Every new rule MUST come with a case in `tests/etapa-5/pass/` and one in `tests/etapa-5/fail/`; the tests check the code and line, never the text (`tests/README.md`).
- **FR-008**: `docs/product/VISION.md` MUST carry the direction of ADJ-012, and the constitution MUST be generated again from it.
- **FR-009**: No book example, no existing test and no program of `bench/` changes its result.

### Key Entities

- **Constant known at compile time**: a `const` declaration of an integer type whose value the compiler computes; it has a module, a visibility and a value.
- **Length and value argument**: the expression between `[` and `]` of an array type and a value argument between `<` and `>`; its value is a `usize`.
- **Read-only slice result**: a `const T[]` returned by a function, with the origin declared by `from(...)` or inferred by the rule of Chapter 18.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every row of "What the compiler does today" gives the result in its last column, as a case of the stage 5 suite.
- **SC-002**: The full acceptance suite (`cargo test`), with the sanitizers on Linux and macOS, passes on Linux, macOS and Windows in CI.
- **SC-003**: `python docs/tools/check_grammar.py` and `python docs/tools/extract_cases.py --check` pass with the new book text in the four languages.
- **SC-004**: `bench/run.py` on the branch shows no program slower than on `dev` beyond the noise the runner reports.
- **SC-005**: The constitution checker and the documentation checkers of the protocol pass with zero errors.

## Assumptions

- The suite of stage 5 starts in `tests/etapa-5/`, as each stage has its own folder.
- The translations of the new book paragraphs (English, French, Spanish) are made with the book's tools in `docs/po/`, as in earlier stages.
- `E0205`, `E0703`, `E0201` and `E0504` keep their meaning; no new error code is needed.
- Comparing Grizzly with Rattle in the vision is the owner's decision of 2026-12-19, and the rule of `AGENTS.md` on attribution covers authorship only.
