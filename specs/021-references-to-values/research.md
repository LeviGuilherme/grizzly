# Research: References to one value, and a faster Map

## R1. The type of a reference to one value

- **Decision**:
  - `types::Ty` gains `Ref(Box<Ty>, bool)`: the type named and whether it writes. `ref? T` is `Ty::Opt(Ty::Ref)` inside the compiler, so every operation on optionals serves it; only the parser's `ref?` can write it (ADR-0035).
  - The parser reads `const ref T`, `ref T`, `const ref? T` and `ref? T` where a result or a local's type is written. Appendix E gets the `?` after `ref`.
  - `sigs` and `check` refuse the type anywhere else (`E0201`).
  - In `check`, a value of type `Ref(T, ..)` is read as a `T` wherever a `T` is expected (auto-dereference, as a `ref` parameter is read today). The binding forms of rule 3 are the only ways to make one:
    - `place` for `const ref`.
    - `&place` for `ref`.
    - A call that returns one.
  - `is some`, `else` and `switch` on a `Ref(T, _, true)` give a `Ref(T, _, false)`.
- **Rationale**: the parameters already behave this way: `ParamMode::Ref` is a pointer read and written through. A local or a result with the same mode reuses that meaning, and only the places where the type may appear are new.
- **Alternatives**:
  - **A pointer type with `*`**: a new operator, which the item rules out.
  - **Making `Ty::Opt(Ref)` the optional**: it would allow `T?` of every reference, `str??` included, and the check of rule 1 would be spread out.

## R2. Origins and the borrow phase

- **Decision**:
  - In `borrow`, a local of a reference type holds loans as a slice variable does today. Its `Loan.write` is the type's `ref`.
  - Binding it is a borrow of the place, `&place` for writing and `place` for reading. A call that returns one gives the loans of its arguments that the signature names, the rule of Chapter 6 narrowed by `from(...)`, exactly as for a returned slice.
  - A write through `r` is a write to every place `r` holds. Reading `r` reads them, so a `ref` local that is still in use makes any other read of its origin `E0501`.
  - A returned reference goes through the check that returned slices have (`E0504` for a local, `E0506` against `from`).
  - The checks on `ref` parameters apply unchanged:
    - `E0505`: a change through a `const ref`.
    - `E0503`: a move out of the reference.
    - `E0502`: a `ref` given without `&`.
- **Rationale**: the analysis of plan 2 of stage 4 already follows a set of loans per variable, joined at branches, live until the last use. A reference to one value is a slice of length one to that analysis, so no new analysis is needed. The cases of the Edge Cases list hold it to that.
- **Alternatives**: a separate analysis for references to one value, which would be two sets of rules to keep in step.

## R3. The C of a reference

- **Decision**:
  - `const ref T r = place;` is `const T *r = &place;`, and `ref T` is `T *r`. The optional forms are the same pointer, with `NULL` for `none`.
  - A result is a pointer returned. Reads and writes through `r` are `(*r)`, as for `ref` parameters today.
  - The development build checks nothing more, because the place was checked when it was named (`xs[i]` checks `i`).
  - The GDB and LLDB scripts of plan 3 show a reference as the value it points to, through C's own pointer display. A test of `tests/debugger.rs` covers it.
- **Rationale**: it is what a careful C programmer writes, and Chapter 10 already promises one pointer for an optional reference.

## R4. `Map.find` and `Map.edit`

- **Decision**:
  - `pub const ref? V find(const ref Self map, const ref K key)` and `pub ref? V edit(ref Self map, const ref K key)`, on both forms. They return `none`, `map.entries[i].value` or `&map.entries[i].value`.
  - The origin is the map, the only reference parameter that the result can come from: the key's origin is left out with `from(map)`.
  - Chapter 16's table and example show `edit` on a value that is not copied, and the `E0501` of a `put` while a `find` result is in use.
  - Chapter 24 shows `Tasks.find(id)` and `Tasks.edit(id)` next to `Tasks[id]` and `has`, and stage 6 builds them.
- **Rationale**: the names say what each one lets you do; `get` keeps its meaning and its `V: Copy`.
- **Alternatives**:
  - **`get_ref` and `get_mut`**: borrowed from Rust, and longer.
  - **`at`**: reads as an index.

## R5. `Map.remove` and the hash (IMP-052)

- **Decision**:
  - **`remove(k)`**:
    1. Finds the slot `s` of `k` and its pair `i`.
    2. Slides the pairs after `i` down, keeping their order, as today.
    3. Takes the slot out by backward-shift deletion: it walks the cluster after `s`, and moves a slot back into the hole when the home of the slot's key, hashed again, does not lie between the hole and the slot.
    4. Lowers by one every slot number above `i + 1`, in one pass over the slots with no hash.
  - **`put`**: computes the slot once. The allocator form computes it again only after the table grew.
  - **Integer keys**: their `Hash` becomes one multiply, xor and shift (the 64-bit finalizer of SplitMix64) instead of FNV-1a over eight bytes. `bool` and enums without data go through the same mix. Text keeps FNV-1a.
  - The `%` of the slot stays, and IMP-035 may change it. No check is dropped.
- **Rationale**: the measurement of the item puts 0.255 s of map_lookup's 0.40 s in `remove`, which today hashes every key of the map. The cluster of a slot with a load of one half holds about two keys on average.
- **Alternatives**:
  - **Tombstones**: the table fills with them, and `for` must skip them or build the table again from time to time.
  - **Storing each key's hash**: 8 bytes per pair to save hashes of the cluster only.

## R6. Codes

No new code. The forms in places rule 1 refuses are `E0201`. The rest are the codes of Chapter 6 (`E0501` to `E0506`), with the notes that name the reference. Appendix C does not change, apart from the chapters column.
