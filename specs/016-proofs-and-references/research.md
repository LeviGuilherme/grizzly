# Research: Proofs and references

Each section gives the decision, the reasons and the alternatives. The code that exists today:

- `src/bounds.rs` proves an index in range from facts about local variables. The facts come from three places: a `for` over `0..n` or `0..xs.len()`, the `then` branch of an `if (i < n)`, and the contract and range type of a parameter. It also proves that `+`, `-` and `*` fit when both operands have a known interval.
- `src/borrow.rs` follows loans through a graph of steps, one per statement.

## R1. A reference into a block is checked when the block ends (BUG-008)

**Decision**: when a block ends, `borrow` ends the variables declared in it.

- This covers every way a block can end: its last statement, `return`, `break` and `continue`.
- Ending a variable means: any loan held by a variable that outlives the block, where the loan points into an ended variable, becomes a dead origin.
- A later use of the holder is `E0504`. It is reported at the expression that made the reference, as the `E0504` of Chapter 6 is reported at `local[0..n]`, with a note at the use.
- A holder assigned again before that use loses the dead loan, as any reassignment does today.
- A collection from an arena keeps the arena as its loan. So a list declared outside and an arena declared inside give the same error, at `list.new(arena)`.
- A loop body is a block that ends at every round, so a reference kept from one round to the next is refused the same way.

**Rationale**: the borrow checker already knows which variable a loan points into, and whether the holder is used later. What it lacks is the end of a block. The step graph built in `Flow::list` has no step for it today: `TStmt::Block` is just the list of its statements. One "end of scope" step per block, carrying the variables declared in it, is the smallest change. It reuses the liveness of holders that `E0501` already uses.

**Alternatives**:
- **Refuse a store into an outer variable of any reference to an inner one, used or not**: simpler, but it rejects correct programs that Rust and the book's rule accept, the "not used after" case of US1.
- **Lexical lifetimes, as Rust before 2018**: the same false refusals.

## R2. The result of a cautious call borrows an argument only if it can point into it (BUG-009)

**Decision**: templates, `dyn` calls and builtins keep the cautious rule of Chapter 18 (the result may come from any reference argument). That rule is narrowed by type. The result borrows a reference argument only when some reference inside the result's type could point to a place inside the argument's value: the argument itself, a field or an element, at any depth of its own storage.

- When no reference inside the result can, the result takes the argument's loans instead: what the argument keeps, such as the arena of its elements or the buffer its texts point into.
- The test is made with the types of the concrete instance, in `borrow`, through a new `Sigs::can_point_into(holder, place)`. It is the type-level relation behind `can_keep`, with one change: `ref dyn I` can point only to a value whose type implements `I`, instead of to anything.
- For `table.remove(1)`, where `table` is a `List<List<u32>>`, the result is a `List<u32>`. Its references are a `u32[]` block and a `ref dyn mem.Allocator`. No `u32` lives inside a `List<List<u32>>` (its elements are lists, its block is a `List<u32>[]`), and no type inside it implements `Allocator`. So `out` does not borrow `table`. It does keep `mem.heap`, as `table` does.
- For a `List<str>`, a `str` cannot point into a `List<str>`, since the list holds slices and not bytes. A `str` taken from it keeps the buffer the list kept. Writing to that buffer is still `E0501`.
- A method that returns `xs.data[0..2]` returns a slice of `T`, and `T` lives inside the list. So it still borrows the list.
- A slice field of a `@release` struct is the block it owns, so its elements count as the struct's own storage, and the result's own blocks point into the result. A place reached through a `dyn` stands for a value of an unknown type, so a result may always point into it.

**Rationale**: the cautious rule exists because the body of a template is checked once, abstractly. So the call does not know which argument the result comes from. The type relation is sound for any body. A value can only point to a place whose type matches a reference inside it, so a result with no reference that could reach the argument's storage cannot depend on that storage. This narrows the rule without trusting the body.

**Alternatives**:
- **Running the precise `from` rules on each concrete instance's body**: the body of an instance is type-checked again but not borrow-checked (R1 of the first plan, ADR-0025). Doing so would double the cost of every instance, and the errors would be reported inside the library.
- **`from(...)` on the library's methods**: it cannot say "what the elements kept, not the list". `from(list.data)` would name the block, which the list owns and frees.

## R3. `e % n` and an index compared with the length (IMP-005)

**Decision**: `bounds` learns two more sources of facts.

- **Remainder**: `e % n`, where `n` is the constant length of the array, a value parameter equal to it (a constant in the instance), or `xs.len()` of the slice being indexed, is in `0..n` for an `e` known not to be negative. When `n` is a length that could be zero, the remainder itself traps first (division by zero). So the index check after it can never fail.
- **Early exit**: after `if (c) { return ...; }`, `break` or `continue`, the negation of `c` holds for the rest of the block. So `if (i >= xs.len()) { return; }` gives `i < xs.len()`.
- **Equality guards**: `if (x == n) return;` with an earlier fact `x <= n` gives `x < n`. This gives the queue's `count < N`.
- Facts about fields (`queue.count`) are kept like facts about locals, keyed by the place. A write to the place, or a call that receives the struct for writing, removes them.

**Rationale**: these are the shapes of Chapter 7's ring buffer and Chapter 17's queue, as the book writes them, and of the risk prototype's report (change 3).

**Alternatives**: a general abstract interpretation over loops (intervals with widening). That is stage 12 of the performance path. It needs the intermediate representation of stage 11.

## R4. The ranges of private fields (IMP-013)

**Decision**: a new analysis, run after `check` and before `bounds`, infers a range for each private integer field of each struct, from its module alone.

1. **Candidates**: the constants and value parameters the module compares the field with (`count == N`, `count == 0`, `head < N`), and the moduli of `%` assigned to it (`head = (head + 1) % N`). They give a candidate interval: from the smallest constant compared (or 0 for an unsigned field) to the largest.
2. **Writes**: every place where a value of the field is made in the module, which are:
   - the zero value, for `: Zero` and `{}`;
   - each struct literal;
   - each assignment;
   - each compound assignment to the field through any place of the struct's type.

   A field of a struct whose value another module could make without these writes (a public field, or a struct with no private fields) is not analysed.
3. **Induction**: assume every candidate range holds on entry to each function of the module. Then prove, with the facts of R3, that every write gives a value inside the range. If one write cannot be proven, that field's candidate is dropped and the others are checked again, until nothing changes. The surviving ranges are proven.
4. **Use**: a read of the field in the module gives the proven range as a fact, for `bounds` and for overflow.

For the queue:
- `count`: zero, `count += 1` after `count == N` returned with `count <= N` assumed (so `count < N`), and `count -= 1` after `count == 0` returned. So `count` is in `0..=N`.
- `head`: zero, and `(head + 1) % N`. So `head` is in `0..N`.

With these, `(head + count) % N` needs no check, and neither do `data[head]`, `count + 1` or `head + 1`.

**Rationale**: the book's queue and ring buffer keep their invariant in private fields, which only their module can write. Chapter 14 makes the module the boundary of a type's invariant, so an invariant proven over its module holds everywhere. The book is not changed, and no annotation is asked of the programmer.

**Alternatives**:
- **Asking the programmer for a range type on the field**: the book does not write one, and the owner's rule is that the book is not changed to make a proof possible.
- **Struct invariants written as contracts**: a new construct of the language, which is the book's to decide.
- **Whole-program analysis**: modules are compiled together today, but stage 10 needs modules on their own.

## R5. Facts given to Clang (IMP-014)

**Decision**:
- At the start of each function of the module, `emit` writes `GRZ_ASSUME(lo <= s->f && s->f <= hi)` for each proven field range of a struct parameter.
- After a proven fact that removed a check, it writes `GRZ_ASSUME(...)` for the same fact.
- `GRZ_ASSUME` is `__builtin_assume` under Clang, and nothing under any other compiler (`grz_rt.h`).
- Functions with no effect and no trap are not marked `pure` in this plan. Measurements first: the attribute changes nothing when the function is inlined, which the small functions of the suite are.
- An assumption is kept only if `bench/run.py` shows it does not slow a program down. Otherwise it is removed, and the measurement is recorded in the performance notes.

**Rationale**: Clang drops a check it can prove from its own facts, but it does not know the invariant of a field kept across calls. Telling it the range helps the code around the remaining checks, such as divisions and masks. Only proven facts are given: a false assumption is undefined behaviour, the very thing Grizzly removes.

**Alternatives**:
- **`__builtin_unreachable()` in an `if`**: the same meaning, but harder to read in the C.
- **Nothing**: IMP-014 asks for it, and the measurement decides whether it stays.

## R6. How the proofs are tested

**Decision**:
- **`pass/` cases**: each proof has a `pass/` case with a new directive, `// expect-no-check: <kind> @ <line>`, which the runner checks against the generated C. The runner already reads the generated C for `#line`. The kinds are those `bench/evaluate.py` counts: bounds and overflow.
- **Near-miss cases**: each proof also has a near-miss case, the same code with one fact missing. It keeps its check, shown by a `trap/` case that fails at the line.
- **The suite**: the whole suite still runs with the sanitizers, so a wrong proof that removes a check that could fail shows as a sanitizer error or a wrong exit.

**Rationale**: the rule of the repository is that tests check codes and lines, never messages. A removed check is an observable property of the C, and the evaluation already counts it.

**Alternatives**: unit tests on the typed tree only. They do not show what the C gets.
