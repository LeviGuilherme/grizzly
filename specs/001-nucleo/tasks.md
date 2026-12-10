# Tasks: Núcleo do compilador

**Input**: `specs/001-nucleo/spec.md`, `specs/001-nucleo/plan.md`
**Tests**: os casos de aceitação já existem em `tests/etapa-1/`, e seguem o livro desde a sessão de 2026-12-09. Não alterar.

Formato: `[ID] [P?] [Story] Descrição`. `[P]` marca tarefas que podem rodar em paralelo.

## Phase 1: Setup

- [ ] T001 Criar o crate `grizzly` com `Cargo.toml` e os módulos vazios de `plan.md` em `src/`
- [ ] T002 [P] Configurar `cargo fmt` e `cargo clippy -- -D warnings`
- [ ] T003 Implementar o executor da suíte em `tests/suite.rs`, conforme `tests/README.md`

**Checkpoint**: `cargo test` roda os 38 casos e todos falham por "não implementado", sem erro do executor.

## Phase 2: Foundational

- [ ] T004 [P] Posições e diagnósticos em `src/span.rs` e `src/diag.rs` (FR-054)
- [ ] T005 Léxico em `src/lexer.rs`, com testes unitários por forma de literal e comentário (FR-006 a FR-010)
- [ ] T006 Linha de comando em `src/driver.rs`: `build`, `run`, `emit-c`, `check`, e o alias `grz` como segundo binário do crate (FR-001 a FR-005, FR-060, FR-063)
- [ ] T007 Runtime `src/rt/grz_rt.h`: trap, e a escrita de inteiros, `bool` e texto usada por `std.io` (FR-040, FR-057)

**Checkpoint**: `grizzly check` lê um arquivo e reporta erros léxicos.

## Phase 3: User Story 1 - Compilar e executar um programa (P1)

**Independent Test**: `pass/p01` a `p04`, `p09`, `p11`, `p12`, `trap/t04` a `t06`

- [ ] T008 [US1] Menor programa de ponta a ponta: `void main()` com `io.println` e texto de formato (FR-039, FR-040). Passa: `pass/p01_hello.grz`
- [ ] T009 [US1] Expressões com Pratt em `src/parser.rs`, com a precedência de FR-021 e a exigência de parênteses de FR-064 (FR-020 a FR-022). Passa: `fail/f18`
- [ ] T010 [US1] Variáveis, `auto`, `const` e literais com tipo pelo contexto em `src/check.rs` (FR-015, FR-017, FR-019). Passa: `pass/p02_arith.grz`
- [ ] T011 [US1] Controle de fluxo, incluindo as três formas de `for` (FR-030, FR-033). Passa: `pass/p03_control.grz`
- [ ] T012 [US1] Fase de assinaturas em `src/sigs.rs` e chamadas de função (FR-034, FR-035, FR-038, FR-058, FR-059). Passa: `pass/p04_functions.grz`
- [ ] T012a [US1] Ordem de avaliação da esquerda para a direita, com temporários na emissão (FR-061). Passa: `pass/p09_eval_order.grz`
- [ ] T012b [US1] Trap `overflow` em soma, subtração, multiplicação e negação de inteiros, no runtime e na emissão (FR-067). Passa: `trap/t04_overflow.grz`, `trap/t05_unsigned_underflow.grz`
- [ ] T012c [US1] `wrap(expr)` e `sat(expr)`: a checagem marca os operadores escritos dentro, e a emissão escolhe a variante do runtime (FR-068, FR-069). Passa: `pass/p11_wrap_sat.grz`, `trap/t06_wrap_stops_at_calls.grz`

**Checkpoint**: US1 funciona sozinha.

## Phase 4: User Story 2 - Erros claros (P1)

**Independent Test**: `fail/f01`, `f02`, `f05` a `f08`, `f10`, `f11`, `f14`, `f15`

- [ ] T013 [US2] Erros de nomes: `E0101`, `E0102` (FR-018). Passa: `fail/f01`, `fail/f15`
- [ ] T014 [P] [US2] Erros de tipos e variáveis: `E0201`, `E0208`, `E0209` (FR-016, FR-017, FR-023). Passa: `fail/f02`, `fail/f10`, `fail/f11`
- [ ] T015 [P] [US2] Erros de sintaxe e controle: `E0002`, `E0003`, `E0004`, `E0204` (FR-031, FR-032). Passa: `fail/f05`, `fail/f06`, `fail/f14`
- [ ] T015a [US2] Comparações que não se encadeiam (FR-066). Passa: `fail/f20_chained_comparison.grz`, `pass/p12_comparisons.grz`
- [ ] T015b [US2] Literal ou conta constante que não cabe no tipo: `E0214`, com a conta aceita dentro de `wrap` e de `sat` (FR-070). Passa: `fail/f21_constant_overflow.grz`
- [ ] T016 [US2] Erros de função: `E0205`, `E0206` (FR-036, FR-037). Passa: `fail/f07`, `fail/f08`
- [ ] T017 [US2] Recuperação de erros no parser e na checagem, para reportar vários erros por execução (FR-055)

**Checkpoint**: US1 e US2 funcionam.

## Phase 5: User Story 3 - Dados compostos (P2)

**Independent Test**: `pass/p05` a `p07`, `trap/t01`, `trap/t02`, `fail/f03`, `f04`, `f09`, `f12`

- [ ] T018 [US3] Conversões: alargamento, `T(expr)`, `T.wrap(expr)`, `T.sat(expr)`, `T.min`, `T.max`, traps `convert` e `div` (FR-024 a FR-029, FR-062, FR-065). Passa: `pass/p07`, `trap/t02`, `trap/t03`, `fail/f03`, `fail/f04`
- [ ] T019 [US3] Structs: declaração, literais, campos, cópia (FR-013, FR-019, FR-041, FR-042). Passa: `pass/p05`, `fail/f09`, `fail/f17`
- [ ] T020 [US3] Arrays fixos: declaração, `.len()`, índice checado, cópia (FR-012, FR-043, FR-044). Passa: `pass/p06`, `trap/t01`, `fail/f12`

## Phase 6: User Story 4 - Vários módulos (P2)

**Independent Test**: `pass/p08_modules/`, `pass/p10_hyphen_name/`, `fail/f13_private/`, `fail/f16`, `fail/f19_private_field/`

- [ ] T021 [US4] Carga de módulos e `import` em `src/modules.rs`, com importação circular e nomes de arquivo com hífen (FR-045, FR-047, FR-048). Passa: `fail/f16`, `pass/p10_hyphen_name/`
- [ ] T022 [US4] Visibilidade `pub` de itens e de campos, e nomes qualificados (FR-046). Passa: `fail/f13_private/`, `fail/f19_private_field/`
- [ ] T023 [US4] Emissão de um `.c` por módulo e cabeçalho interno (FR-050, FR-052). Passa: `pass/p08_modules/`

## Phase 7: User Story 5 - Depurar no fonte (P3)

- [ ] T024 [US5] Diretivas `#line` em toda instrução emitida (FR-051)
- [ ] T025 [US5] Acrescentar à suíte: todo caso de `pass/` compila com `-Wall -Wextra -Werror` (FR-049)
- [ ] T026 [US5] Conferir o emissor item por item contra o perfil de emissão (FR-053)
- [ ] T026a [US5] Acrescentar à suíte: todo caso de `pass/` e `trap/` roda com `-fsanitize=address,undefined` sem relatos (SC-006)

## Phase 8: Polish

- [ ] T027 Confirmar que nenhum caso de `fail/` chama o compilador C (FR-056, SC-003)
- [ ] T028 Verificar à mão um ponto de parada do `gdb` em linha do fonte Grizzly (SC-004)
- [ ] T029 Registrar em Clarifications do `spec.md` cada ponto em que a especificação foi omissa e a decisão tomada

## Dependencies

- Phase 1 e Phase 2 bloqueiam todas as demais.
- US2 depende de US1. US3 e US4 dependem de US1 e são independentes entre si.
- US5 depende de US1 a US4.
