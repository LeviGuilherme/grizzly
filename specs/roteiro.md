# Roteiro de implementação

A linguagem é definida pelo livro, em `docs/src/`. Este roteiro diz em que ordem o compilador a alcança. São nove etapas. Cada uma cobre um bloco de capítulos e termina com uma linguagem usável.

## Como uma etapa termina

Uma etapa está pronta quando as três condições valem:

1. **Os programas de prática do bloco rodam como o livro mostra.** A saída no terminal é a do livro, linha por linha.
2. **Os exemplos do bloco são aceitos ou recusados como o livro diz.** Um exemplo comum compila. Um exemplo marcado com "Não compila" é recusado com o código de erro que o livro mostra, na linha que ele mostra. Um exemplo marcado com "Gera trap" para com o trap que ele mostra.
3. **A suíte da etapa passa,** em `tests/etapa-N/`, também com os detectores de erro de memória do compilador C ligados.

## O livro é o teste

Os blocos de código e as saídas de terminal do livro são extraídos por um programa e viram casos de aceitação. Se o compilador e o livro discordarem, um dos dois está errado, e a diferença aparece no mesmo dia. O extrator entra na etapa 1, ao lado de `docs/tools/check_grammar.py`, que já confere a forma de todos os blocos contra a gramática do Apêndice E.

Quando a diferença mostra um defeito do livro, corrige-se o livro. Quando mostra uma regra que não dá para cumprir, a decisão volta ao autor antes de qualquer mudança.

## As etapas

| Etapa | Capítulos | O que entra | Programas que precisam rodar |
| --- | --- | --- | --- |
| 1. Núcleo | 1 a 4 | Tipos primitivos, arrays, structs sem métodos, funções, controle de fluxo, módulos de um programa simples, `std.io`, traps `overflow`, `bounds`, `convert`, `div` e `shift`, `wrap` e `sat`, emissão de C com `#line` | `hello-world`, `hailstone` |
| 2. Referências e dono único | 5 a 8 | Slices, `str`, `ref` e `const ref`, as duas regras das referências, dono único e movimento, métodos, argumentos com nome, `rotl` e `rotr` | `probe`, `ring-buffer` |
| 3. Casos e erros | 9 a 12 | `enum` com dados, `switch` completo, `T?`, `T!E`, `try`, `defer`, `checked`, contratos com `where`, tipos com faixa, `panic`. `@test`, `grizzly test` e `grizzly fmt` | `command-parser`, `config-reader` |
| 4. Moldes e coleções | 15 a 18 | Moldes, interfaces, `extend`, `dyn`, `from`, `List`, `Text`, `Map`, arenas e `mem.heap`, conversão de texto em número | `registry`, e a fila do `wire` |
| 5. Pacotes e ferramentas | 13, 14, 19 e 20 | `grizzly.toml`, a pasta `src`, dependências e `grizzly.lock`, `vendor`, testes de integração, `--fuzz`, `grizzly doc`, `grizzly lsp`, `grizzly fix`, `--watch` | O programa do Capítulo 13 como pacote, e os testes do Capítulo 19 |
| 6. Closures e pools | 21 a 24 | Tipos `fn`, closures, `Closure<F, N>`, iteradores, pools de módulo, que crescem e de struct, handles, `Drop`, `Linear` | `hex-dump`, `task-graph` |
| 7. Tarefas | 25 a 28 | Grupos, `spawn` e `start`, canais, `select`, `Atomic`, `Mutex`, ordem das travas, análise de pilha, trap `deadlock`, grupos supervisionados, `--schedules` | `sensor-pipeline`, `counter-server` |
| 8. Hardware e C | 29 a 32 | Alvos ESP32-S3 e Arduino Uno, `unsafe`, `std.hardware`, atributos de formato, `import c` e o arquivo `.bind.toml`, `@export`, vários alvos, funções que rodam na compilação, reflexão de tipos, `[options]`, `forbid`, `check --traps` | `uart-driver`, `heartbeat` |
| 9. Biblioteca e publicação | 33 e 34 | `grizzly publish`, `@deprecated`, `grizzly bench`, `std.net`, `std.tls`, `std.http`, `std.process`, `std.serial`, `std.crypto`, `std.vector`, `std.json` | O `wire` publicado, um servidor de rede, e o `ranger` do Capítulo 27 conduzindo o `counter-server`, e a demonstração do Capítulo 33 na placa |

As práticas do livro constroem um sistema em três peças: o instrumento de bancada (`probe`), o protocolo (`wire`) e o condutor (`ranger`), que opera o instrumento a pedido de um modelo de linguagem. O `ranger` usa `std.process` e `std.json`, e por isso só roda inteiro na etapa 9, embora o livro o apresente no Capítulo 27.

Os capítulos 13 e 14 aparecem em duas etapas. Os módulos de um programa simples, com `import` e `pub`, são da etapa 1. Os pacotes, com arquivo de projeto e dependências, são da etapa 5.

## Por que esta ordem

**O dono único vem cedo.** O livro o ensina no Capítulo 6, e quase tudo o que vem depois depende dele. Adiá-lo obrigaria a refazer a emissão de C.

**Moldes antes de pacotes.** O livro apresenta as coleções antes dos moldes, mas `List<T, N>` é um molde por dentro. Por isso a etapa 4 junta os Capítulos 15 a 18, e os pacotes ficam para a etapa 5.

**Testes na etapa 3.** O `@test` não depende de pacotes, e a partir da etapa 3 a biblioteca padrão é escrita em Grizzly e precisa ser testada em Grizzly.

**Ferramentas junto com o que elas servem.** O servidor de linguagem e o `grizzly fix` entram na etapa 5, quando já existe linguagem bastante para valerem a pena, e crescem com as etapas seguintes.

## O protótipo de risco

Algumas promessas do livro só o compilador pronto prova. Quatro delas sustentam etapas tardias, e descobrir um impedimento na etapa 7 custaria caro. Por isso, logo depois da etapa 2, há um protótipo curto e descartável, que responde a quatro perguntas:

| Pergunta | Como se responde | O que acontece se a resposta for ruim |
| --- | --- | --- |
| Quanto custam as conferências sempre ligadas? | Medir programas das etapas 1 e 2 contra o mesmo código em C | Rever o que a eliminação de conferências por faixa precisa alcançar |
| Dá para deduzir os pools que cada função altera? | Um analisador pequeno sobre um subconjunto com pools e chamadas, inclusive por `fn` e por interface | Rever a regra dos Capítulos 24 e 26, antes da etapa 6 |
| Quanto ocupa um programa num chip pequeno? | Um pisca-LED e um eco de porta serial para o Arduino Uno, comparados com o mesmo programa em C | Rever o que o Capítulo 30 promete sobre chips pequenos |
| A análise de pilha fecha? | O mesmo analisador, com recursão e chamadas indiretas | Rever o que o Capítulo 26 promete sobre o trap `stack` |

Outra promessa, o trap `deadlock`, depende do escalonador e só se mede na etapa 7.

O protótipo não vira parte do compilador. O que ele entrega é um relatório curto com as quatro respostas, e as mudanças no livro que elas pedirem, decididas pelo autor.

## Depois da etapa 9

O compilador é escrito primeiro em Rust. Depois da etapa 9 ele é reescrito em Grizzly, como teste de estresse da linguagem: um programa grande, com árvores, tabelas e muitos módulos, que mostra se os pools e as coleções dão conta do que prometem.

## Onde está cada coisa

- A etapa 1 está detalhada em `specs/001-nucleo/`, com a suíte de aceitação em `tests/etapa-1/`.
- As etapas seguintes ganham a sua pasta em `specs/` quando chegar a vez de cada uma.
- O roteiro anterior, escrito antes do livro, está em `docs/archive/roteiro.md`.
