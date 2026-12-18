# Performance notes: Proofs and references

One note per milestone of this plan that changes the generated C (FR-011): the checks it removes, the programs of the performance suite it changes, and their ratio to C before and after, measured with `python3 bench/run.py --runs 10` on Linux, against `dev`.

| Milestone | Note |
| --- | --- |
| M1 Blocks end their variables | checker only: the C of the 13 programs is unchanged |
| M2 Elements taken out of a collection | checker only: the C of the 13 programs is unchanged |
| M3 Remainders and early exits | [below](#remainders-and-early-exits) |

## Remainders and early exits

**Checks removed.** In the suite's C, against `dev`:

- `ring_buffer`: the index check of `ring.data[tail]`, with `tail = (ring.head + ring.count) % ring.data.len()`.
- `generic_queue`: the same check in `push`, in both instances (`N` = 8 and 4).
- `loop_runtime`: the overflow check of `i * 389`, with `i` below 1024 by its `for`.
- `registry` and `text_build`: the overflow checks of `c - '0'`, `c - 'a'` and `c - 'A'` in the library's number parsing, after `c >= '0'` and the like.

**Machine code.** The release builds of `ring_buffer` and `generic_queue` are the same, instruction for instruction, before and after: Clang already proved `tail < N` from the `%` and dropped the check itself. The milestone moves the proof into Grizzly, where it no longer depends on the C compiler's optimizer (and the debug build loses the check too), but it does not change their speed. The ratios measured, `ring_buffer` 1.24 on `dev` and 1.30 here, `generic_queue` 1.87 and 1.96, are noise between two runs of identical code.

**What still costs.** The checks left in the two programs are the ones on fields: `ring.count += 1`, `ring.data[ring.head]` and `(ring.head + 1)`, whose ranges are invariants of the module and not of one function. They are the work of M4 (IMP-013).
