# Research: Pools, `Drop` and `Linear`

## R1. The places and the uses

- **Decision**: two arrays, as in the C of Chapter 24: the values and the number of uses. An odd number is a place with a value and an even one an empty place. It begins at 0, so that a pool of zeros is an empty pool; `add` and `remove` add 1 each, so a handle of zeros is never good and "is there a value here" needs no other array. The empty places make a list, with their numbers in a third array of 16 or 32 bits.
- **Evidence** (Clang 23, 60,000 values of 48 bytes, a chain of 40 million handles; ms):

| Order of the chain | Two arrays | One array of pairs | No check |
| --- | --- | --- | --- |
| In a row | 149 to 155 | 162 to 166 | 127 to 137 |
| Shuffled | 1239 to 1338 | 1122 to 1350 | 1124 to 1284 |

- **Rationale**: in a row the check costs 10 to 20%, less than with pairs; shuffled, the difference is noise. Two arrays also let the walk of `ids()` read only the numbers.
- **Consequence**: 48 bits count adding and taking out, so a place reused a million times a second lasts four and a half years, and not nine as the book says. The book changes.

## R2. Where the check is not made

- **Decision**: three sources, all with what exists. The program never removes: `emit` sees the whole program, as `used` does. `ids()`: the walk is written as a loop over the places, as the chains are (ADR-0043), and `id` carries the proof. `has`: a fact of `src/bounds.rs`, forgotten when a function that changes the pool is called.
- **Bound of the place**: a handle of a pool of capacity N always has a place below N, because it only comes from `add`, so there is no test for that.

## R3. What a function changes

- **Decision**: a set of pools per function, found over the graph of calls until nothing changes, before `borrow` runs. The change of the values and the change of who is there are two sets, because of rule 12. Every implicit `drop` counts as a call. A template has one set per version. The set goes to the summary of the module, in the place stage 5 left (IMP-006).
- **Evidence**: the risk prototype (`specs/008-risk-prototype/report.md`), in time that grows with the program.
- **Alternatives**: one set only, which refuses to change values in a loop over `ids()`, a loop every program of this kind has.

## R4. `Drop` over what exists

- **Decision**: the compiler already ends the resources of the library (`Text`, `List`, `Map`, files): moves, exits by any path, collections, enums and optionals. A type with `Drop` enters by the same door, `is_resource`, with its `drop` before the end of its fields.
- **The mark of an empty place** (rule 21): a byte in every value of a type with `Drop`, which also says, at the end of a variable, whether its value moved away. The first idea, a byte only in the programs that use `take`, needs a second mark for each variable, optional and collection whose value may have moved: two mechanisms for one answer. A variable costs nothing for it, because the C compiler knows the byte; an array of small values does. The check before a use is what a program may be spared, and is: it is made only for the types of which the program leaves an empty place.
- **What the end reads** (rules 17 and 18): a `drop` is a use of the variable at every way out of its block, `return`, `break` and `try` included. The graph of `src/borrow.rs` had only the end of the block, also for `defer` (BUG-060), and did not see that a value taken by `take` keeps what it refers to (BUG-061). Both were in v0.5.1 and are fixed here.
- **Moves out of a field** (task T008): the ones the library refuses (`E0503`) are the ones a type with `Drop` refuses.

## R5. `Linear`

- **Decision**: a state per variable over the graph of `src/borrow.rs`, which already knows, at each point, what was moved. At each exit, a variable that may still have its value is `E0510`. A variable moved on one path only is refused where the paths meet.
- **Alternatives**: a mark at run time and a trap, which finds the defect late.

## R6. Pools in a struct

- **Decision**: a field of a type of its own, `Document.Nodes`, written from the same text as the pool of a module, with the number of the pool drawn from a counter of 64 bits when the first value is added. The handle has the number and the 64 bits of a growing pool. Module pools do not use the number.
- **Rationale**: a type for each pool, and not a template over `T`, keeps the handles of two pools of one struct apart when the program is compiled.
- **The free places of these pools**: the number of the next one is in the high half of the uses of an empty place, so there is no third array.
- **An allocator that is a constant** is not kept in the pool, and the struct refers to nothing outside it. One that is a field is copied into the pool.

## R7. The four programs behind Rust (IMP-075, IMP-076)

What each one was waiting for, and what changed. The times are against Rust's release mode, on a GitHub runner with its own Clang; the column "before" is `dev` before this plan, on the development machine.

| Program | Cause | Change | Before | Now |
| --- | --- | --- | --- | --- |
| `ring_buffer` | The C compiler did not know, after the check, that the position kept in a field was still inside the array | An array read at a position that is a field states what the check proved | 1.11 | 0.92 |
| `iter_chain` | The count of `limit` was tested at every turn, inside a block that already had a limit | A loop that only counts down is limited between blocks (`bounds::left`) | 1.19 | 0.55 |
| `list_ops` | Where the growth of the list fell in the code: moving it 16 bytes changed the time by up to twice | The growth is marked as the rare path, and leaves the loop | unstable | 0.84 |
| `probe` | One lock of the stream and one call for each byte read | No lock in a program of one thread, and the end of the line is searched in the buffer, 8 bytes at a time | 1.2 | 0.95 |
| `graph` (new) | An optional handle took twelve bytes | The handle of zeros, which no slot has, is `none` | 1.20 to 1.32 | 0.95 |

- **Rejected**: `-mbranches-within-32B-boundaries`, which also cures `list_ops`, because it makes `loop_runtime` 1.25 times and `map_lookup` 1.3 times slower.
- **Rejected**: the same assumption after every check of an array. Only the read by a field gained from it.
- **The other programs**: 16 of the 17 tie or beat Rust on that runner. `text_build` is 4% behind (1.04).
- **A second runner**, another processor and the Clang of the installation: `probe` 0.93, `iter_chain` 0.49, `list_ops` 1.00, `graph` 0.86, and two behind: `ring_buffer` 1.23 and `letters` 1.08. On the development machine `ring_buffer` is 0.95 with that same Clang. It goes to the backlog (IMP-077), and to the owner before the release candidate (SC-004); R8 has the answer.
- **Against `dev`** on one machine (SC-005; least time of 7 runs, interleaved): the differences of the others are the noise there, which moves the same machine code of `generic_queue` by 10%; `ring_buffer`, `iter_chain`, `list_ops`, `map_lookup` and `text_build` are faster.

## R8. The two programs behind Rust on the second runner (IMP-077)

- **Corrected** (2026-12-25): IMP-077 said that the time of `letters` changes from 144 to 224 ms with the order of its functions. Repeated on a quiet machine, with the runs of the builds in turns, it does not change: the difference was noise of the machine.
- **`letters`**: a `for` over a range counted its turns in 64 bits and made the variable from the count, so a `u32` used in a loop inside it was narrowed again at every turn, and its sum widened. The variable of a range that goes up by one now counts the turns itself, in its own type. It stops at the end, so it never overflows. 248 to 225 ms with the Clang of the installation, on one machine.
- **`ring_buffer`**: on the development machine its time changes with the address of the loop: 150 to 158 ms at three of four places and 182 to 190 at the other, against 181 to 195 for Rust. One build of each version cannot tell that from what the compiler does, so `bench/places.py` links each version with the code at four places and compares the means.
- **Sums on arm64**, measured against Rust for the first time: the C compiler left a second sum in the loop after the check of `__builtin_add_overflow`. An unsigned sum compared with a part of it uses the carry of the sum itself. `hailstone` and `modules` go from 1.36 to 1.03 of Rust. Only on arm64: on x86-64, with the Clang of the installer, it took `ring_buffer` from 1.15 to 1.31 on one processor.
- **Measured** with `places.py` on GitHub runners, the time against Rust:

  | Program | Intel Xeon 6975P-C, Clang of the runner | Intel Xeon 6975P-C, Clang of the installer | AMD EPYC 9V74, Clang of the installer | arm64, first machine | arm64, second machine |
  | --- | --- | --- | --- | --- | --- |
  | generic_queue | 0.87 | 0.94 | 0.94 | 1.01 | 0.93 |
  | graph | 0.97 | 0.97 | 0.89 | 0.96 | 0.95 |
  | hailstone | 0.94 | 1.01 | 1.00 | 1.02 | 1.14 |
  | iter_chain | 0.54 | 0.54 | 0.38 | 0.37 | 0.37 |
  | letters | 0.88 | 0.91 | 1.04 | 0.87 | 0.87 |
  | list_ops | 0.85 | 0.68 | 0.82 | 0.71 | 0.89 |
  | loop_proven | 1.00 | 1.00 | 0.99 | 1.03 | 1.03 |
  | loop_runtime | 0.81 | 0.79 | 0.92 | 1.00 | 1.00 |
  | map_lookup | 0.80 | 0.77 | 0.63 | 0.48 | 0.75 |
  | modules | 0.94 | 1.01 | 1.00 | 1.02 | 1.14 |
  | print_heavy | 0.92 | 0.99 | 0.96 | 1.08 | 1.07 |
  | probe | 1.01 | 1.01 | 0.99 | 0.75 | 0.79 |
  | registry | 0.78 | 0.77 | 0.76 | 0.88 | 0.85 |
  | ring_buffer | 0.92 | 0.92 | 1.15 | 1.33 | 1.14 |
  | text_build | 1.01 | 1.01 | 1.04 | 0.88 | 0.82 |
  | text_parts | 0.94 | 0.92 | 0.95 | 1.07 | 1.01 |
  | Geometric mean | 0.88 | 0.88 | 0.88 | 0.87 | 0.90 |

- **What is left**: `ring_buffer` is behind Rust at every place on that AMD processor and on arm64, and so is its version in C, which has no checks. `hailstone` and `modules` are at 1.14 on one of the two arm64 machines, and `print_heavy` at 1.07 or 1.08 on arm64. IMP-078 has them.
- **Rejected**: one check for the sums of a loop with short loops inside. `ring_buffer` is no faster on any runner, and `generic_queue` goes from 0.87 to between 1.28 and 1.91 of Rust.
- **Rejected again**: aligned loops by default (R6 of `specs/026-performance`). On GitHub runners the mean of 16 programs is 0.99 at 32 bytes and 0.98 at 64 on x86_64, 1.00 on arm64 and on macOS, and `ring_buffer` stays the same there. On Windows, 64 bytes make `generic_queue` 1.09 and `map_lookup` 1.10 times slower.
