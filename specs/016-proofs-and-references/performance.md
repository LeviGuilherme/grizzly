# Performance notes: Proofs and references

One note per milestone of this plan that changes the generated C (FR-011): the checks it removes, the programs of the performance suite it changes, and their ratio to C before and after, measured with `python3 bench/run.py --runs 10` on Linux, against `dev`.

| Milestone | Note |
| --- | --- |
| M1 Blocks end their variables | checker only: the C of the 13 programs is unchanged |
| M2 Elements taken out of a collection | checker only: the C of the 13 programs is unchanged |
| M3 Remainders and early exits | [below](#remainders-and-early-exits) |
| M4 Ranges of private fields | [below](#ranges-of-private-fields) |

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
- `generic_queue`: the same five checks in both instances.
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
