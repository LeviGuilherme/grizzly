# Research: Performance against Rust

Every number is from 2026-12-24, on one x86_64 machine with Clang 18 and Rust with LLVM 22: the C that the compiler writes, changed by hand, against the same program in Rust. The time is that of the processor, in ms, the smallest of 5 to 15 runs. The machine varies by about 10% from one series to another, so each row compares only runs of the same series.

## R1. The line of a library trap (IMP-071)

- **Decision**: a function of the library that may trap receives the place of the call as a parameter with the name `grz_site`, in place of reading the global. The global stays for what is called through an address: an interface, a function value, a drop, a derived `==` or hash.
- **Evidence**: `list_ops` 243 before, 185 without the writes, Rust 153. They are two writes in each turn, and the C compiler has to keep them because any call may read them.
- **Alternatives**: one write of a pointer: half of the cost, and it still stops the C compiler.

## R2. One check for a whole sum (IMP-072, IMP-036)

- **Changed while implementing** (2026-12-24): instead of one check at the end, one test before each block of 4,096 turns, which proves that there is room for all of them. It is as fast, the trap never moves, and it serves signed sums and loops that print or trap (ADR-0043).
- **Decision**: in the loops of rule 2, the sum goes into a local variable of 64 bits with no check, in blocks of at most 2^32 turns, and one checked sum at the end of each block. A `for` over `0..xs.len()` of a collection that does not change in the loop proves `i < xs.len()`, so `xs[i]` needs no check, and the loop becomes one of rule 2.
- **Evidence**: `list_ops` with R1 and this: 164 to 168, Rust 153 to 181 in the same series. `letters`: 241 with the check at each turn, 152 with it at the end, Rust 194.
- **Rationale**: an unsigned sum only grows. If it passes the limit once, the end finds it. Terms of at most 32 bits cannot overflow 64 bits in 2^32 turns.
- **Alternatives**: a flag kept at each turn: the same time in `letters`, but it stops the use of vector instructions in slices.

## R3. One loop for a chain (IMP-073, IMP-066, IMP-068)

- **Found while implementing** (2026-12-24): with the Clang 23 of the installer, `iter_chain` took 2.7 times as long as Rust when the values to skip were asked with `next`: the C compiler unrolled the whole chain once for each of them and had no registers left for the main loop. Each `skip` is now a loop over the source too, and the ratio is 1.00.
- **Decision**: a `for` over the iterators of the library is written as the loop of its source, with the other steps inside it: `filter` goes to the next turn, `map` changes the value, `skip` is a loop before the main one, and `limit` leaves as soon as it has enough. An iterator of the program is asked with `next`, as today, and may be the source.
- **Evidence**: `iter_chain`: 304 with `next`, 223 as one loop, 208 with `skip` before it, Rust 228. `letters` with the walk as one loop and R2: 152, Rust 194.

## R4. The map (BUG-057, IMP-069)

- **Decision**: the place of a key that leaves stays empty, marked in a set of bits that exists only after the first removal, and the walk goes over it. When the pairs fill the block and at least half of them are empty places, the map packs them instead of growing. `Map<K, V, N>` keeps moving the pairs after the one that leaves, with one block copy: `N` limits the work, `==` between two maps stays right, and it needs no more memory. The slot is a mask in the form with an allocator.
- **Evidence**: `map_lookup`: 360 before, 251 with the mask, and in another series 166 with the mask, 64 with the removal that moves nothing, Rust 170. In valgrind, ten removals in a map of 5,000 keys are 64% of the instructions of the program.
- **Measured after** (2026-12-24): `map_lookup` 0.78 of Rust with R7. Taking out every key: 100,000 in 4.5 ms and 200,000 in 11.3 ms, Rust 5.1 and 10.4.
- **Alternatives**: put the last pair in the empty place, as `swap_remove` of other libraries: it breaks the order the book promises.

## R5. Numbers and texts (IMP-070, IMP-037, IMP-053)

- **Decision**: a table of the 100 pairs of digits, two at a time, for integers of every size. `mem.copy` compares the lengths once and is one `memmove`; `set`, `append` and the arena use it.
- **Evidence**: `text_build` 503 to 211, Rust 190; `print_heavy` 291 to 227, Rust 227. With the copy, `text_build` goes from 202 to 186, and R1 takes away three writes in each turn.

## R6. The alignment of loops (IMP-063)

- **Observed**: the same machine code moved by a few bytes changes `letters` by 20% and `iter_chain` by 15%. Aligned at 32 bytes, `letters` goes from 371 to 253, `probe` from 139 to 132 and `ring_buffer` from 137 to 148; at 64, `iter_chain` from 308 to 401.
- **Measured** (2026-12-24, `bench/flags.py`, geometric mean of 14 programs with 32 and with 64 bytes): 1.01 and 1.01 on x86_64 with the Clang 23 of the installer, 1.02 and 1.00 on a GitHub runner with Linux x86_64, 1.00 and 1.00 on Linux arm64, 0.99 and 0.99 on Windows. One program gains 36% where another loses 27%, and they are not the same ones on two machines. The measure on macOS did not finish.
- **Decision**: no alignment by default. Where a loop falls is luck, and a flag moves it without making it better. `GRIZZLY_CFLAGS` is there for who measured the machine the program runs on.

## R7. Keys chosen by an attacker (IMP-074)

- **Decision**: 128 secret bits, drawn once by the runtime (`getrandom`, `getentropy`, `BCryptGenRandom`). An integer goes through one multiplication of 128 bits with them, folded in half; a text or any other bytes, through SipHash-1-3, the function `HashMap` of Rust uses.
- **Evidence**: `map_lookup` with the changes of R4: 55 with the hash of today, 92 with the multiplication, 177 with SipHash, Rust 145.
- **Rationale**: SipHash is the stronger one, and texts are what comes from outside most. For an integer, whoever attacks has to learn the secret, and the map does not show it: the walk is in the order of insertion, not in the order of the slots.
- **Alternatives**: SipHash for integers too: 1.2 times the time of Rust, over SC-001. The multiplication for texts: faster, with a weaker promise. A secret for each map: a call or a counter more for each one, with nothing gained while the order of the slots does not show.
- **Measured after**: 50,000 `u64` keys chosen against the old hash took 1.96 s, and take 5 ms, as any other keys.
- **Not measured yet**: maps with texts as keys, and the 128-bit multiplication on compilers and boards that do not have it, which need a form in 64 bits.

## R8. What is not in the plan

- `ring_buffer` is tied with Rust in processor time (137 and 138) once the machine is quiet, and `probe` is ahead (139 and 187). They are only watched.
- Newer Clang in the installation: it is another decision, and the measures here do not depend on it.
