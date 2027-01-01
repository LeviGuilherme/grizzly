# Tasks: Restrictions and vectors

**Input**: `specs/041-restrictions-and-vectors/spec.md`, `plan.md` and `research.md`

## Phase 1: The book (M1)
- [x] T001 `docs/src/ch30-baixo-nivel.md`: `forbid`, `@no_traps`, vectors and quantized data (rules 1 to 18, 21 to 24)
- [x] T002 `docs/src/ch18-generics.md`: `Type<arguments>.function()` and `+=` (rules 19, 20)
- [x] T003 `docs/src/ch34-comando.md` and Appendices A, C, D and F: `--cpu`, `E0905`, `@no_traps` (rules 9, 25, 26)

## Phase 2: Small forms (M2)
- [x] T004 Keep the C and the time of every case of the suite, to compare (SC-007)
- [x] T005 Cases of rules 19, 20 and 27, seen failing, and their code in `src/check/`
- [x] T006 `src/std/text.grz`: cuts over the bytes and `trim_end`; `text_parts` on two hosted runners (SC-005)

## Phase 3: Restrictions (M3)
- [x] T007 Cases of rules 1 to 12, seen failing
- [x] T008 `src/project.rs`, `src/restrict.rs`: `recursion`, `allocator`, `float`, `panic` (rules 1 to 6)
- [x] T009 `src/traps.rs`, `src/restrict.rs`: `trap` and `@no_traps` through the calls (rules 7, 9 to 12)
- [x] T010 `src/bounds.rs`: the walk by blocks of a slice (SC-006)
- [x] T011 `src/doc.rs`: what a package forbids (rule 8)

## Phase 4: Vectors (M4)
- [x] T012 Cases of rules 13 to 18, 25 and 26, seen failing
- [x] T013 `src/std/vector.grz`, `src/check/`: the type, its operations, `wrap`, `sat` and `checked` (rules 13 to 17)
- [x] T014 `src/driver.rs`, `src/rt/grz_rt.h`: one rounding for each operation, and `mul_add` (rule 18)
- [x] T015 `src/driver.rs`, `src/cache.rs`, `src/rt/grz_rt.h`: `--cpu` and its check (rules 25, 26)

## Phase 5: Quantized data (M5)
- [x] T016 Cases of rules 21 to 24, seen failing
- [x] T017 `src/std/quant.grz`: `F16`, `Bf16`, `Packed` and `scale`

## Phase 6: The network (M6)
- [x] T018 `src/rt/boards/esp32s3.c`: the unit of vectors and the product of `i8`, also inside a handler
- [x] T019 The training, the network in Grizzly and in C, and the report (SC-003, SC-004)

## Phase 7: Docs and close (M7)
- [x] T020 The three programs in `bench/`, and the table against `dev`
- [x] T021 `src/complete.rs`, `src/explain/`, `src/lsp.rs`: the editor
- [x] T022 Translations, `docs/spec/`, two ADRs, `docs/architecture/`, README, constitution
- [x] T023 Every test on the computer and on the chips, the integration round, the review of the protocol, and the pull request
