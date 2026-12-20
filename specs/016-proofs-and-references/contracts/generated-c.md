# Contract: generated C

- A proven index is emitted as a plain C index, with no `grz_index_*` call. A proven `+`, `-` or `*` is emitted as wrapping arithmetic (`grz_wadd_*` and the like), as `bounds` does today.
- `grz_rt.h` defines `GRZ_ASSUME(cond)`: `__builtin_assume(cond)` when `__clang__` is defined, otherwise `((void)0)`. It is never given a condition with a side effect.
- `GRZ_ASSUME` is written only for a proven fact. It goes at the start of a function of a struct's module, for each proven field range of a struct reached through a parameter, and after a fact that removed a check. It is kept only if `bench/run.py` shows no program slower (R5).
- Every check that is not proven stays as today, with its file and line.
