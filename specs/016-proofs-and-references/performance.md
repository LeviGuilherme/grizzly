# Performance notes: Proofs and references

One note per milestone of this plan that changes the generated C (FR-011): the checks it removes, the programs of the performance suite it changes, and their ratio to C before and after, measured with `python3 bench/run.py --runs 10` on Linux, against `dev`.

| Milestone | Note |
| --- | --- |
| M1 Blocks end their variables | checker only: the C of the 13 programs is unchanged |
| M2 Elements taken out of a collection | checker only: the C of the 13 programs is unchanged |
| M3 Remainders and early exits | [below](#remainders-and-early-exits) |
| M4 Ranges of private fields | [below](#ranges-of-private-fields) |
| M5 Facts for Clang | [below](#facts-for-clang) |

## Remainders and early exits

**Checks removed.** In the suite's C, against `dev`:

- `ring_buffer`: the index check of `ring.data[tail]`, with `tail = (ring.head + ring.count) % ring.data.len()`.
- `generic_queue`: the same check in `push`, in both instances (`N` = 8 and 4).
- `loop_runtime`: the overflow check of `i * 389`, with `i` below 1024 by its `for`.
- `registry` and `text_build`: the overflow checks of `c - '0'`, `c - 'a'` and `c - 'A'` in the library's number parsing, after `c >= '0'` and the like.

**Machine code.** The release builds of `ring_buffer` and `generic_queue` are the same, instruction for instruction, before and after: Clang already proved `tail < N` from the `%` and dropped the check itself. The milestone moves the proof into Grizzly, where it no longer depends on the C compiler's optimizer (and the debug build loses the check too), but it does not change their speed. The ratios measured, `ring_buffer` 1.24 on `dev` and 1.30 here, `generic_queue` 1.87 and 1.96, are noise between two runs of identical code.

**What still costs.** The checks left in the two programs are the ones on fields: `ring.count += 1`, `ring.data[ring.head]` and `(ring.head + 1)`, whose ranges are invariants of the module and not of one function. They are the work of M4 (IMP-013).

## Ranges of private fields

**Checks removed.** Against M3:

- `ring_buffer`: the overflow checks of `head + count`, `count += 1`, `head + 1` and `count -= 1`, and the index check of `ring.data[ring.head]`, with `head` in `0..8` and `count` in `0..=8`.
- `generic_queue`: the same checks in both instances, except `count -= 1` in `pop`, which keeps its overflow check (see "A proof that made the queue slower" below).
- `list_ops` and `registry`: the index check into a list's block after `list[i]` checked `i` against the count. `check` built that index as already checked, and `bounds` used to clear the mark; it now keeps it. The overflow check of `count -= 1` after `count == 0` returned goes too.
- The library's `Map<K, V, N>.count` gets the range `0..=N`.

**Speed.** `python3 bench/run.py --runs 10`, Grizzly against C, `dev` and then this milestone:

| Program | `dev` | M4 |
| --- | --- | --- |
| `generic_queue` | 1.87 | 0.95 |
| `ring_buffer` | 1.24 | 0.91 |
| `list_ops` | 1.98 | 1.83 |

The other programs are within the noise of `dev`. `ring_buffer` and `generic_queue` are now within 5% of C (SC-002): the checks left on their paths were the ones on fields, which no C compiler can remove, because the range of a field is an invariant of its module and not of one function.

**What it costs.** Compile time: the fixed point checks every function again for each round, and a round drops at least one candidate; the programs of the suite need two or three rounds.

## Facts for Clang

**The two kinds.** `GRZ_ASSUME(cond)` in `grz_rt.h` is `__builtin_assume(cond)` under Clang and nothing under any other compiler. `emit` can write it in two places:

- **Field ranges**: at the start of each function of a struct's module, for each struct parameter, `GRZ_ASSUME((uint64_t)x.f <= UINT64_C(hi))` for each field with a proven range.
- **Positions**: before an index whose check was removed, when the position reads variables only, `GRZ_ASSUME((uint64_t)i < n)`.

**Measured.** Only `ring_buffer` and `generic_queue` change their machine code with either kind; the other eleven programs are the same instruction for instruction. Median of 15 runs of each build, run alternately, in seconds:

| Program | none | fields | positions | both |
| --- | --- | --- | --- | --- |
| `ring_buffer` | 0.190 | 0.156 | 0.156 | 0.157 |
| `generic_queue` | 0.289 | 0.419 | 0.364 | 0.416 |

The measurement was repeated with the same result. Each kind makes `ring_buffer` about 18% faster and `generic_queue` 25% to 45% slower, so by R5 neither is kept: `emit` writes no assumption, and the generated C is the same as after M4 apart from the macro in the runtime. The two kinds stay in `emit` behind `ASSUME_FIELDS` and `ASSUME_INDEXES`, off, so that a later stage can measure them again, for example once it knows why the queue slows down.

## The checks left

`python3 bench/evaluate.py --quick` counts the checks left in the C of each program's own code, on `dev` and at the end of this plan:

| Program | before this plan (v0.3.0) | now |
| --- | --- | --- |
| `generic_queue` | overflow 8, bounds 2, convert 1 | overflow 5, convert 1 |
| `ring_buffer` | overflow 6, bounds 2 | overflow 2 |
| `loop_runtime` | overflow 1, bounds 1 | bounds 1 |

The other programs keep the same count, and none has more (SC-003). `list_ops` and `registry` lost checks in the library's code (`std/list.grz`), which the count leaves out, so their gain does not show in it.

## A proof that made the queue slower

Taking `queue.data[queue.head]` with `take` counted as a change of all of `queue`, so the fact `count != 0` from the early exit of `pop` was dropped before `count -= 1`, which keeps its overflow check. Counting it as a change of the element alone proves `count -= 1` too, and the only change in the C is `grz_sub_usize` becoming `grz_wsub_usize` in the two `pop` functions. Yet `generic_queue` went from 0.29 s to 0.47 s, measured alternately 15 times, and aligning the loops (`-falign-loops=64`) did not change it. The change was reverted: the check stays, and finding why Clang makes the queue slower without it is IMP-039 of the backlog, one of the proposals from the weak points of the stage evaluation that the owner approved.
