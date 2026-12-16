# Feature Specification: Proofs and references

**Feature Branch**: `feat/016-proofs-and-references`

**Created**: 2026-12-16

**Status**: Draft

**Input**: The second plan of stage 4 of the roadmap (`specs/roteiro.md`), release v0.4.0, decided by the owner on 2026-12-15 ("two plans"): the proofs that remove checks that cannot fail, IMP-005 (an index of `e % len` and an index just compared with the length), IMP-013 (overflow checks removed by range proof) and IMP-014 (what the compiler proved passed to the C compiler), and the two bugs of references found during the first plan, BUG-008 (a reference stored in an outer variable outlives the inner block) and BUG-009 (the value a template's method returns is held as a reference to the collection), which the owner added to this plan on 2026-12-16. The language does not change: the book in `docs/src/` stays the source of truth, and no example of the book is changed to make a proof possible. The evaluation of stage 4 (`bench/evaluate.py`, ADR-0022) follows this plan.

## Clarifications

### Session 2026-12-16

- Q: Do the two bugs belong to this plan? → A: Yes; BUG-008 and BUG-009 are planned and fixed here, before the proofs, since bugs come first (owner, 2026-12-16).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A reference never outlives its origin, even across blocks (Priority: P1)

A programmer declares a variable, opens an inner block, makes the variable point into a value of that block, and uses the variable after the block ends. The compiler refuses the program, as Chapter 6 promises ("uma referência não vive mais que a origem"), instead of letting it read memory that no longer exists.

**Why this priority**: it is a hole in the guarantee the language is built on (BUG-008, high). Every proof that removes a check relies on references being sound.

**Independent Test**: the reproductions of BUG-008 are refused with `E0504`, and every program of the book and of the acceptance suite still compiles and runs.

**Acceptance Scenarios**:

1. **Given** `str t; { u8[4] b = {}; t = b[0..4]; } io.println("{t}");`, **When** it is compiled, **Then** `E0504` on the slice of `b`, with a note naming the line where `t` is used after the block.
2. **Given** the same program without the use of `t` after the block, **When** it is compiled, **Then** it compiles: a reference that is not used after its origin ends is not an error.
3. **Given** a `List<str>` declared outside a block and an arena declared inside it, with `list.new(arena)` assigned to the outer list and the list used after the block, **When** it is compiled, **Then** `E0504` at `list.new(arena)`, where the list starts to keep the arena.
4. **Given** a reference into an inner block's variable stored in an outer variable that is assigned again before the block ends, **When** the outer variable is used after the block, **Then** it compiles: what it points to now is still alive.
5. **Given** a loop body that keeps a reference to a variable of the body in a variable declared before the loop, **When** that variable is used in the next round or after the loop, **Then** `E0504`.

---

### User Story 2 - Taking an element out of a collection gives it to the caller (Priority: P1)

A programmer removes an element from a collection, or pops it, and then changes or clears the collection while still using the element. The element was moved out: it no longer points into the collection, so the compiler accepts the program (BUG-009).

**Why this priority**: the book's own patterns (Chapter 16, `remove` and `pop` of a list, then more changes) must not be refused; a wrong refusal is a bug of medium severity and blocks new work.

**Independent Test**: the reproductions of BUG-009 compile and run under the sanitizers; the cases of `tests/etapa-4/fail/` that refuse a real escape through a template still fail with the same code and line.

**Acceptance Scenarios**:

1. **Given** `List<List<u32>> table` and `List<u32> out = table.remove(1); table.clear(); io.println("{}", out.len());`, **When** it is compiled, **Then** it compiles and runs.
2. **Given** `List<u32> middle = table.remove(1); try table.insert(1, middle);`, **When** it is compiled, **Then** it compiles.
3. **Given** a `List<str>` filled from a buffer, `str w = words.pop() else { return; }`, then `words.clear()` and a use of `w`, **When** it is compiled, **Then** it compiles, and a change to the buffer while `w` is used is still `E0501`.
4. **Given** a method of a generic struct that returns a slice of its own elements, **When** the collection changes while the result is used, **Then** `E0501`, as today.

---

### User Story 3 - A check the compiler can prove never fails is not emitted (Priority: P2)

A programmer writes the ring buffer of Chapter 7 or the queue of Chapter 17 the way the book writes it, with every check on, and the program runs as fast as the same code written by hand in C, because the checks that cannot fail are proven and left out of the generated C. Every check that can fail stays.

**Why this priority**: it is the performance promise of stage 4 (SC-004 of the first plan) and of the performance path (`specs/performance-path.md`), reached by proving more, never by checking less.

**Independent Test**: the generated C of the `wire` queue and of the ring buffer has no index check on `data[(head + count) % N]`, no overflow check on the count after the function returned on a full queue, and keeps every check whose failure the acceptance suite's `trap/` cases show.

**Acceptance Scenarios**:

1. **Given** `data[e % N]` on an array of `N` elements, or `data[e % data.len()]` on a slice that is not empty there, **When** it is compiled, **Then** the index needs no check.
2. **Given** `if (i >= xs.len()) { return; }` followed by `xs[i]`, while neither `i` nor `xs` changes, **When** it is compiled, **Then** the index needs no check.
3. **Given** a private field of a struct whose every assignment in its module keeps it inside a range, as `count` and `head` of the queue of Chapter 17, **When** a method of the module reads it, **Then** the compiler knows its range: `data[queue.head]` needs no index check, and `queue.count += 1` after `queue.count == N` returned needs no overflow check.
4. **Given** a field that another module can write, or one assignment of the field that leaves the range unproven, **When** it is compiled, **Then** nothing is assumed about it, and every check stays.
5. **Given** `x + 1` where `x < 100` was just tested, or `a + b` where both ranges are known, **When** the result always fits its type, **Then** the overflow check is not emitted.
6. **Given** a `trap/` case of the acceptance suite, **When** it runs after these proofs, **Then** it still stops with the same trap at the same line.

---

### User Story 4 - The C compiler is told what was proven (Priority: P3)

The compiler passes the facts it proved (the range of a value, a field that stays inside its range, a function with no effect) to the C compiler, so it can optimize the code around the checks that remain beyond what it could do for plain C.

**Why this priority**: it helps only after the proofs exist, and the gain must be measured before it is kept.

**Independent Test**: the generated C carries the facts as assumptions only where the compiler proved them, `cargo test` passes with the sanitizers, and the performance suite shows no program slower than before.

**Acceptance Scenarios**:

1. **Given** a proven range of a field at the start of a method, **When** it is emitted for Clang, **Then** the C states it as an assumption the optimizer may use; for another C compiler, nothing is emitted that it does not understand.
2. **Given** a fact that is not proven, **When** it is emitted, **Then** no assumption is written for it: a false assumption would be undefined behaviour.

---

### Edge Cases

- A block that ends by `return`, `break` or `continue` ends its variables too; a reference to them kept outside is checked the same way.
- A `defer` that runs at the end of an inner block and reads an outer reference into that block runs before the variables end.
- A field whose range is proven only with the help of another proven field (as `head` and `count` together) is proven or rejected as a whole, never on a circular argument.
- A struct literal written inside the module (`{ .count = 9 }`) must respect the proven range, or the field is not proven.
- A field of a struct that has no zero value, or is built by another module through a public function, keeps its proof only when every function of the module that builds it respects the range.
- `% N` with `N` a value parameter of a template is proven for every instance, including `N = 1`.
- A check removed in the development build is also removed in the release build, and the reverse: the proofs do not depend on the build.
- A proof never removes a check of `checked(...)`, `wrap(...)` or `sat(...)`, which are not checks but chosen arithmetic.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The compiler MUST refuse with `E0504` a reference to a variable of a block that is used after the block ends, wherever it was stored (a variable, a field, an element, a collection from an arena of that block), reported at the reference made, with a note at the later use (BUG-008).
- **FR-002**: The compiler MUST accept a reference to a variable of a block that is not used after the block ends, and one whose holder is assigned again before that use.
- **FR-003**: The result of a call to a template, a `dyn` function or a builtin MUST borrow an argument only when the result's type can hold a reference to a place inside the argument's value; otherwise the result keeps only what the argument keeps (BUG-009). A `ref dyn I` can point only to a value of a type that implements `I`.
- **FR-004**: An index `e % n` where `n` is the length of the array or slice indexed (a constant, a value parameter or `xs.len()`), and the length is not zero there, MUST need no bounds check.
- **FR-005**: An index just compared with the length (`if (i >= xs.len()) return;`, `if (i < xs.len()) { ... }`, a `while` with that condition) MUST need no bounds check while neither the index nor the sequence changes.
- **FR-006**: The compiler MUST infer the range of a private field of a struct from every write to it in its module (the zero value, struct literals, assignments and compound assignments), and use the range when the field is read in the module, only when the range is inductive: it holds after every write, assuming it held before.
- **FR-007**: An addition, subtraction or multiplication whose operands have known ranges and whose result always fits its type MUST be emitted without an overflow check, with the ranges coming from types with a range, contracts, conditions just tested, `%`, masks and the inferred ranges of fields.
- **FR-008**: Every check that can fail MUST stay: no proof may use a fact that is not proven, and every `trap/` case of the acceptance suite MUST stop with the same trap at the same line.
- **FR-009**: The generated C MUST state the proven ranges of fields and values as assumptions the C compiler can use, only for Clang, and only where the fact is proven; another C compiler gets nothing it does not understand.
- **FR-010**: Each proof MUST come with cases in `tests/etapa-4/`: a `pass/` case whose generated C is checked to have lost the check, and a `trap/` or `pass/` case where a near-miss (the same code with one fact missing) keeps it.
- **FR-011**: `specs/015-generics-and-collections/performance.md` (or this plan's performance notes) MUST record, for each proof, the programs of the performance suite it changes and their ratio to C before and after.

### Key Entities

- **Fact**: a range of values an integer expression is proven to stay in at a point of the program, from its type, a contract, a test, an operation or a field's inferred range.
- **Field range**: the range of a private field of a struct, inferred over its module and proven inductive, used by every method of the module that reads it.
- **Origin of a reference**: the variable, and the block it belongs to, that a reference points into, kept by the borrow checker until the reference is no longer used.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The reproductions of BUG-008 and BUG-009 in the acceptance suite give the expected result (refused with `E0504`, and compiled and run, respectively), and no other case changes its result.
- **SC-002**: `ring_buffer` and `generic_queue` in the performance suite run within 5% of their C version (today 1.03 and 1.85 times C), with every check that can fail still in the generated C.
- **SC-003**: The number of checks left in the generated C of the performance suite's programs (`bench/evaluate.py`, "Cost of the checks") goes down for `ring_buffer`, `generic_queue` and `list_ops`, and goes up for none.
- **SC-004**: No program of the performance suite is more than 5% slower than before the plan.
- **SC-005**: Every `trap/` case of the acceptance suite still traps at its line, on Linux, macOS and Windows.

## Assumptions

- The error of BUG-008 is reported at the reference made, as the `E0504` of Chapter 6 is reported at `local[0..n]`, with a note at the use after the block; the book does not show this case, and no new code is needed.
- The inference of field ranges looks only at private fields (a public field can be written by any module) and only at the writes of the module of the struct; candidate ranges come from the comparisons and operations of that module (`count == N`, `count == 0`, `% N`), and a candidate that is not inductive is dropped, never weakened by guessing.
- Facts are kept only along straight paths and the branches that test them, as the bounds analysis of today does; a general range analysis over loops is stage 12 of the performance path, not this plan.
- Assumptions for the C compiler use Clang's `__builtin_assume`, guarded so that GCC builds stay correct; Clang is the only supported C compiler since ADR-0021, but the guard keeps the C portable.
- The evaluation of stage 4 (ADR-0022) runs after this plan, before the release candidate, and its weak points go to the owner.
