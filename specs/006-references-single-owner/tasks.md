# Tasks: References and single owner

**Input**: `specs/006-references-single-owner/spec.md` and `plan.md`

Each phase writes its cases in `tests/etapa-2/` first, sees them fail, then makes them pass. `cargo test`, `cargo fmt --check` and `cargo clippy -- -D warnings` pass at the end of every phase.

## Phase 1: Setup

- [ ] T001 `tests/etapa-2/{pass,trap,fail}/` and the suite runner reading it next to `etapa-1` (SC-001)
- [ ] T002 `docs/tools/extract_cases.py`: `CHAPTERS` gains `ch05` to `ch08`; generate `tests/book/`; list the cases that fail today, to be turned green by the phases below (FR-060)

## Phase 2: Slices and `str` (M1, US1)

- [ ] T003 [P] [US1] Cases: slicing, `.len()`, indexing, `for (x in a)`, `str` literals and `{}`, `read_line`, `ask_str`, trap `bounds` on slice index and range, `E0401` on a constant range (FR-001 to FR-007)
- [ ] T004 [US1] `ast`, `parser`: `T[]`, `const T[]`, `a[i..j]`, `&a[i..j]`, `for (x in e)`
- [ ] T005 [US1] `types`, `sigs`, `check`, `tast`: `Ty::Slice`, `Ty::Str`, array to slice at calls, parameter `T[]` refused
- [ ] T006 [US1] `emit` and `grz_rt.h`: slice typedefs, checked slice index and range, text literals, `{}` for `str`, `io.read_line`, `io.ask_str`

## Phase 3: `ref` and `const ref` (M2, US2)

- [ ] T007 [P] [US2] Cases: `tally`, `keep`, `E0502` both ways, `E0505` with its help, `ref` on struct fields (FR-010, FR-011)
- [ ] T008 [US2] Param modes in `ast`, `parser`, `sigs`; `&` marks checked in `check`; writes through `const ref` refused
- [ ] T009 [US2] `emit`: `T *restrict` and `const T *` parameters, `&` arguments, reads and writes through them (FR-050)

## Phase 4: The two rules of references (M3, US3)

- [ ] T010 [P] [US3] Cases: the `probe` with `last` (exact message and notes), last-use examples of Chapter 6, `make_greeting` both ways, `first_word` origin through a call, `Alarm` returned, `Parser` self-reference, `keep(&last, last[..])`, `swap(&t.hour, &t.minute)` and `swap(&t.hour, &t.hour)`, slice of slice, several reference parameters, use in a later iteration (FR-012 to FR-018)
- [ ] T011 [US3] `borrow.rs`: places and overlap, origins of expressions, calls and struct values (unit tests)
- [ ] T012 [US3] `borrow.rs`: liveness with loops; loans; `E0501` with notes; aliasing within one call (unit tests)
- [ ] T013 [US3] `borrow.rs`: `E0504` at `return`; `E0509`; driver runs `borrow` after `check`

## Phase 5: Single owner (M4, US4)

- [ ] T014 [P] [US4] Cases: copies of arrays and structs, `report`/`finish` with `E0503` and its note, reassignment after a move, move in one branch, move in a loop, struct holding a file is moved, each file closed exactly once (FR-020 to FR-023)
- [ ] T015 [US4] `std.fs` signatures and runtime (`open`, `create`, `write`, `read_line`, close), trap `io`
- [ ] T016 [US4] `borrow.rs`: move tracking, `E0503`, drop points and drop flags
- [ ] T017 [US4] `emit`: drops at scope end and before `return`, `break` and `continue`; drop flags

## Phase 6: Structs and methods (M5, US5)

- [ ] T018 [P] [US5] Cases: every version of `ring-buffer`, the `Time` examples, `Self`, same method name on two types, free function with a dot and method by bare name refused, `NOON.advance(5)` `E0208`, named arguments and `E0205` with its help, `E0210` reported for every call in one run, `_ =`, struct `==` and `!=`, constant tables and their row count (FR-030 to FR-039)
- [ ] T019 [US5] `parser`, `sigs`: functions inside structs, `Self`, named arguments, `_ =`
- [ ] T020 [US5] `check`: method and type-function calls lowered to calls, implicit `&`; named arguments placed; `E0205`, `E0210`
- [ ] T021 [US5] `emit`: method names, struct equality field by field, constant tables as `static const`

## Phase 7: Bounds and rotations (M6, US6)

- [ ] T022 [P] [US6] Cases: `rotl` and `rotr` on every integer width with counts beyond the width; C of the three proven cases carries no check and the near misses keep it (FR-040, FR-052)
- [ ] T023 [US6] `rotl` and `rotr` in `check` and `grz_rt.h`
- [ ] T024 `bounds.rs` with unit tests; driver runs it before `emit`

## Phase 8: Book, documentation and release

- [ ] T025 Every case of `tests/book/` for Chapters 1 to 8 passes; `extract_cases.py --check` clean; `check_grammar.py` clean (SC-002, SC-003)
- [ ] T026 [P] `docs/architecture/compiler.md`, `runtime.md`, `acceptance.md`; ADR-0011; README features
- [ ] T027 SC-004 to SC-007 checked in CI on the three platforms; plan milestones closed

## Dependencies

Phase 1 first. Phases 2 and 3 in order; Phase 4 needs both; Phase 5 needs Phase 4. Phase 6 needs Phase 3 and can run beside Phases 4 and 5. Phase 7 needs Phase 2. Phase 8 last.
