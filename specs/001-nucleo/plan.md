# Implementation Plan: Núcleo do compilador

**Branch**: `001-nucleo` | **Date**: 2026-12-08 | **Spec**: `specs/001-nucleo/spec.md`

## Summary

Compilador `grizzly`, em Rust, que traduz o subconjunto da etapa 1 de Grizzly para C11 e chama o compilador C. Quatro fases separadas (leitura, assinaturas, corpos, emissão), preparadas para rodar em paralelo em etapas futuras.

## Technical Context

**Language/Version**: Rust estável (edição 2021), sem `unsafe`
**Primary Dependencies**: nenhuma. Léxico e analisador escritos à mão
**Storage**: N/A
**Testing**: `cargo test`. Testes unitários por módulo e suíte de aceitação em `tests/suite.rs`
**Target Platform**: Linux e macOS, com um compilador C no PATH (`cc`)
**Project Type**: ferramenta de linha de comando, um único crate
**Performance Goals**: não é meta nesta feature
**Constraints**: C gerado sem avisos com `-Wall -Wextra`; nenhum comportamento indefinido alcançável
**Scale/Scope**: programas de teste com dezenas de linhas e poucos módulos

## Constitution Check

| Princípio | Como o plano atende |
| --- | --- |
| I. A especificação vence | Decisões novas registradas em Clarifications do `spec.md` |
| II. Testes primeiro | `tests/etapa-1/` já existe; a tarefa T003 monta o executor antes de qualquer recurso |
| III. Segurança sem exceções | Runtime com índice, divisão, conversão e deslocamento checados; aritmética com sinal sem comportamento indefinido |
| IV. Verificação local | Fases `sigs` e `check` separadas; `check` recebe a tabela de assinaturas imutável |
| V. Erros no fonte | Módulo `diag` único; `#line` em toda instrução emitida |
| VI. Simplicidade | Zero dependências; nada de etapas futuras |

## Project Structure

```text
Cargo.toml
src/
├── main.rs        # entrada
├── driver.rs      # linha de comando, orquestra as fases, chama cc
├── span.rs        # posições no fonte
├── diag.rs        # diagnósticos: código, posição, mensagem
├── lexer.rs       # texto para tokens
├── ast.rs         # árvore sintática sem tipos
├── parser.rs      # descida recursiva; Pratt para expressões
├── modules.rs     # localiza e carrega módulos
├── types.rs       # tipos internados; alargamento e conversão
├── sigs.rs        # fase 2: tabela de assinaturas
├── check.rs       # fase 3: nomes, tipos, retorno em todos os caminhos
├── tast.rs        # árvore tipada
├── emit.rs        # fase 4: geração de C
└── rt/grz_rt.h  # runtime em C, embutido no binário
tests/
├── suite.rs       # executor da suíte de aceitação
├── README.md      # formato dos casos
└── etapa-1/
    ├── pass/
    ├── trap/
    └── fail/
docs/
├── book.toml      # configuração do mdBook
├── src/           # o livro, que define a linguagem
└── archive/       # as primeiras notas de desenho, guardadas como histórico
```

## Fases do compilador

```text
arquivos .grz
   │  (1) leitura: lexer + parser, um arquivo por vez
   ▼
AST por módulo
   │  (2) assinaturas: structs, constantes, protótipos
   ▼
Tabela de assinaturas (imutável)
   │  (3) corpos: nomes e tipos, uma função por vez
   ▼
AST tipada
   │  (4) emissão: um .c por módulo + cabeçalho interno + runtime
   ▼
compilador C  →  executável
```

As fases 1, 3 e 4 trabalham em unidades independentes (arquivo, função, módulo). Rodam em sequência nesta feature.

## Decisões de desenho

- **Erros não interrompem.** O parser se recupera no próximo `;` ou `}`. A checagem marca a expressão com um tipo de erro e segue, sem erros em cascata.
- **Tipos internados.** Cada tipo distinto tem um identificador numérico.
- **Literais.** Checagem bidirecional: o tipo esperado desce para o literal. Sem tipo esperado, o literal inteiro é `i32`.
- **Árvore tipada separada.** `emit` só lê `tast`. Nenhuma decisão de tipo acontece na emissão.
- **Ordem de emissão.** O cabeçalho interno declara todas as structs em ordem topológica e todos os protótipos, para a ordem livre de declarações do Grizzly nunca virar problema no C.
- **Arrays.** Viram structs em C (`struct { int32_t data[5]; }`), para que atribuição e passagem por valor copiem o conteúdo.
- **Laços `for`.** `for (i in rev a..b)` é emitido como contagem decrescente sem depender de valor negativo, para funcionar com tipos sem sinal.

## Perfil de emissão

`emit` só produz as construções C listadas em FR-053. Cada item do perfil corresponde a uma função auxiliar em `emit.rs` ou em `grz_rt.h`, e nenhum outro caminho emite aritmética, divisão, deslocamento ou conversão. A suíte roda duas vezes: uma com `-Wall -Wextra -Werror` e outra com `-fsanitize=address,undefined`.

## Runtime em C

`grz_rt.h`, incluído em todo arquivo gerado:

- `grz_trap(tipo, arquivo, linha)`: imprime a mensagem e chama `exit(101)`.
- Funções `static inline` para índice, divisão, conversão e deslocamento checados.
- Funções `static inline` de soma, subtração, multiplicação e negação em três variantes por tipo: a que confere e chama o trap `overflow`, a de `wrap` e a de `sat`.
- As funções de escrita usadas por `std.io`: inteiro em decimal, `bool` e texto.

## Nomes no C gerado

- Função `f` do módulo `a.b`: `a_b_f`. A `main` do ponto de entrada vira `grz_main`, chamada por um `main` gerado.
- Struct `S` do módulo `a.b`: `a_b_S`.
- Variáveis locais mantêm o nome. Se coincidir com palavra reservada do C, recebe o sufixo `_`.

## Riscos

- **Overflow.** O estouro com sinal é indefinido em C, e o sem sinal dá a volta em silêncio. Toda soma, subtração, multiplicação e negação de inteiros é emitida por uma função do runtime que confere o resultado e chama o trap `overflow`. Dentro de `wrap(...)` e de `sat(...)` a emissão troca essa função pela variante que dá a volta ou que para no limite. A aritmética com sinal continua feita em tipos sem sinal, com conversão de volta.
- **Avisos do compilador C.** Variáveis não usadas no Grizzly precisam de `(void)x;` no C.
