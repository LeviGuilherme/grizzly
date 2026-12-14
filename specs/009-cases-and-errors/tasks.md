# Tasks: Cases and errors

**Input**: `specs/009-cases-and-errors/spec.md`, `plan.md`, `research.md`, `data-model.md`, `contracts/`, `quickstart.md`

Tests come first in every phase: the cases of `tests/etapa-3/` and the book cases of the chapter are written and fail before the code that makes them pass. `cargo test`, `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings` pass at the end of every phase. A difference between a book example and the rules goes to the author before any code changes it.

## Phase 1: Setup

- [x] T001 `tests/etapa-3/{pass,trap,fail}/` folders and the suite's discovery of them in `tests/suite.rs`
- [ ] T002 [P] `docs/tools/extract_cases.py`: `CHAPTERS` gains `ch09` to `ch12`, with the `on_trap` and `grizzly check --traps` examples of Chapter 12 marked as not extracted until stage 8 (FR-023); regenerate `tests/book*/` and see the new cases fail
- [x] T003 [P] Backlog item for the trap handler (`on_trap`, `std.trap`) in `v0.8.0` with `plan-memory backlog add` and `roadmap assign` (FR-023)

## Phase 2: Foundational

- [ ] T004 `src/lexer.rs`: the keywords of Appendix E that this stage uses (`enum`, `type`, `switch`, `case`, `default`, `is`, `some`, `none`, `ok`, `err`, `try`, `defer`, `where`) and `?` and `!` after a type; unit tests
- [ ] T005 `src/ast.rs`, `src/parser.rs`: `enum_decl`, ranged `type` declarations, `T?` and `T!E` types, `switch_stmt`, `pattern`, `is`, the statement forms of `else`, `try` as a prefix, `defer`, `where`; parser unit tests; `python3 docs/tools/check_grammar.py` still passes
- [ ] T006 `src/types.rs`: `Ty::Enum`, `Ty::Opt`, `Ty::Res`, `Ty::Ranged`, widening of `T` to `T?` and of a ranged type to its base, copy, move and resource rules (R1, R2, R5)
- [ ] T007 `src/sigs.rs`: `EnumInfo`, `VariantInfo`, `RangedInfo`, contracts on `FnInfo`, enum methods and `Type.from`, refused type shapes (R1, R2, data-model)
- [x] T008 `src/lower.rs` skeleton (typed tree in, typed tree out, identity for now) and the driver running it after `bounds` (plan, Compiler phases) (not needed: ADR-0016 emits `try` and `else` with the emitter's temporaries)

## Phase 3: Model a closed set of cases (US1, P1, M1, FEAT-014)

- [x] T009 [P] [US1] `tests/etapa-3/` cases: enums with and without data, representation and `from`, enum methods, `switch` on enums, integers and text, several patterns per `case`, `_`, `is` with bindings after `&&`; `fail/` for `E0601`, `E0603`, arithmetic on an enum, a binding under `||`
- [x] T010 [US1] `src/patterns.rs`: usefulness algorithm, witnesses printed as the book writes them, unit tests (R3)
- [x] T011 [US1] `src/check.rs`: enum values, payload constructors, `switch` with patterns and bindings, `is` and the scope of its bindings, `E0601` and `E0603` through `patterns` (R3, R4)
- [x] T012 [US1] `src/borrow.rs`: enums that hold resources move and drop once; a pattern that binds a resource moves it (FR-004)
- [x] T013 [US1] `src/emit.rs`: enum layouts, `switch` on tag, integers and text, `is`, enum formatting for `{}` (contracts/c-and-runtime.md)
- [x] T014 [US1] Every version of the `command-parser` of Chapter 9 passes in `tests/book*/` (SC-001)

## Phase 4: Say that a value may be missing (US2, P1, M2, FEAT-015)

- [x] T015 [P] [US2] `tests/etapa-3/` cases: `T?` returns, `is some`, `while (x is some v)`, `else` value and block, `switch` on `some`/`none`, `{}` is `none`, `== none`, `str?`; `fail/` for `E0602`, an `else` block that reaches its end, `T??`
- [x] T016 [US2] `src/check.rs`: optionals, `E0602`, the `else` statement forms with the divergence check (R5, R6)
- [x] T017 [US2] `src/lower.rs`: `else` to a temporary and an `if`; `src/emit.rs`: optional layouts, null `str?` (R5, FR-013) (not needed: ADR-0016 emits `try` and `else` with the emitter's temporaries)
- [ ] T018 [US2] Chapter 10 passes in `tests/book*/`

## Phase 5: Return errors and pass them on (US3, P1, M3, FEAT-015)

- [x] T019 [P] [US3] `tests/etapa-3/` cases: `T!E` and `void!E` returns, `try`, `try` over a chain, `try ... else`, the wrap into a carrying variant, `is err`, `switch` on `ok`/`err` with nested patterns, `main` returning an error (exit 1, the error path on standard error); `fail/` for `E0604`, `E0605` (also the ambiguous wrap), `E0210` on an ignored `T!E`, `T!E` with `E` not an enum
- [x] T020 [US3] `src/check.rs`: error unions, `try` with unwrapping inside its operand, wrap, `E0604`, `E0605`, `E0210` (R7, R8, R9)
- [x] T021 [US3] `src/lower.rs`: `try` to temporaries and early returns, left to right; unit tests (R7) (not needed: ADR-0016 emits `try` and `else` with the emitter's temporaries)
- [x] T022 [US3] `src/rt/grz_rt.h` and `src/emit.rs`: error union layout, the error path ring under `GRZ_ERROR_PATH`, the C `main` for `void!E main` (R10, contracts/diagnostics.md)
- [x] T023 [US3] `std.fs` errors: `fs.Error`, `fs.open`, `fs.create`, `fs.read_line` returning errors in `src/sigs.rs`, `src/emit.rs` and `src/rt/grz_rt.h`; `fs.write` unchanged (R16)
- [x] T024 [US3] ADR-0015 in `docs/adr/`; change `tests/etapa-2/pass/p03_files_close_once.grz` and `tests/etapa-2/trap/t03_open_missing_file.grz` to handle the error, as the ADR says; regenerate the constitution with the protocol's generator
- [x] T025 [US3] Every version of the `config-reader` of Chapter 11 passes in `tests/book*/` (SC-001)

## Phase 6: Clean up, catch overflow, stop on a defect (US4, P2, M4, FEAT-016)

- [x] T026 [P] [US4] `tests/etapa-3/` cases: `defer` order, `defer` with `return`, `break`, `continue` and `try`, `defer` in a loop, a returned value computed before the `defer`, no `defer` on a trap, `checked` giving `none` and a value, `checked` without arithmetic, `panic` output and exit code, `try ... else { panic(...) }`
- [x] T027 [US4] `src/check.rs` and `src/lower.rs`: `defer` interleaved with drops at every exit (R11); unit tests for the order (in `src/emit.rs`, with no `lower.rs`: ADR-0016; the order is checked by `tests/etapa-3/pass/p09_defer.grz`)
- [x] T028 [US4] `checked` with the non-trapping runtime functions in `src/rt/grz_rt.h` (R12); `panic` and `grz_panic`, `panic` as a way out (R13)
- [x] T029 [US4] Chapter 12 up to "Erros que chegam à `main`" passes in `tests/book*/` (the extractor stops Chapter 12 before "Contratos" until T031)

## Phase 7: Contracts and ranged types (US5, P2, M5, FEAT-017)

- [x] T030 [P] [US5] `tests/etapa-3/` cases: contracts met and broken at compile time (`E0214` with the note), broken at run time (trap `contract` at the call line), ranged constants, `Name(x)` trap `convert`, `Name.sat(x)`, widening to the base, arithmetic in the base, `{}` of a range without zero; checks on `emit-c` output that `percent * 2` and `table[slot]` have no check (SC-005)
- [x] T031 [US5] `src/check.rs`: contracts evaluated when the arguments are known, ranged types and their conversions (R14, R15)
- [x] T032 [US5] `src/emit.rs` (there is no `lower` phase): contract checks at the call site; `src/rt/grz_rt.h`: trap `contract` (R14)
- [x] T033 [US5] `src/bounds.rs`: intervals from contracts and ranged types; overflow and bounds checks removed when proven; unit tests with near misses (R15)
- [x] T034 [US5] Chapter 12 complete passes in `tests/book*/`

## Phase 8: Polish

- [ ] T035 [P] `editors/`: the new keywords in the TextMate grammar; `python3 docs/tools/check_highlighting.py` and the VS Code extension tests pass
- [ ] T036 [P] `docs/architecture/compiler.md`, `runtime.md`, `acceptance.md` edited in place; ADR-0016; README features list
- [ ] T037 Book translations: `python3 docs/tools/book.py cases` writes `tests/book-en/`, `book-fr/`, `book-es/` for Chapters 9 to 12, all passing (FR-029)
- [ ] T038 Check that Appendix C and Appendix E list what the stage adds (FR-032), then run `quickstart.md`; the protocol's documentation, README, design and manual test checkers; `extract_cases.py --check`

## Dependencies

- Phase 2 blocks every story. US1 blocks US2 and US3 (patterns and `switch`), US3 blocks US4 (`defer` with `try`), and US5 needs only Phase 2 and `lower` from US3.
- Within a phase, the test task comes first; the `[P]` tasks touch files no other task in flight touches.

## Implementation strategy

Milestones M1 to M6 of `docs/plans/grizzly_cases_and_errors.md` follow the phases: M1 = Phase 3, M2 = Phase 4, M3 = Phase 5, M4 = Phase 6, M5 = Phase 7, M6 = Phases 1 and 8 together with the book. Each milestone ends with the suite green on the three platforms in CI.
