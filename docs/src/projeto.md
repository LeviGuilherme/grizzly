# O projeto do livro

Do [Capítulo 5](ch05-palavras.md) em diante, as práticas deste livro constroem um sistema só. Esta página mostra o sistema pronto, as três peças dele, o que cada prática acrescenta e os comandos que valem em cada fase. Volte a ela sempre que quiser saber onde está.

## O sistema pronto {#sistema}

Quem monta um circuito eletrônico precisa testá-lo: pôr tensão num ponto e ver se ela chega a outro. Para isso existem os aparelhos de medida, e o mais conhecido é o multímetro. O livro constrói um **aparelho de medida** pequeno, que obedece a comandos de texto no lugar de botões. O comando `write 4 1` põe o pino 4 em nível alto, e `read 6` responde como está o pino 6.

Um **pino** é um contato de metal onde se liga um fio do circuito. Um pino em nível alto está com tensão, e vale `1`. Em nível baixo ele está sem tensão, e vale `0`.

O aparelho roda numa **placa**: uma placa de desenvolvimento com um microcontrolador, que é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. O livro usa um ESP32-S3. Quem não tem a placa roda os mesmos programas num emulador.

Quem dá os comandos não é uma pessoa. É um **modelo de linguagem**, o tipo de programa que recebe um texto e escreve a continuação dele, e que aqui decide o que medir. Entre o modelo e o aparelho fica um programa que roda no computador. Ele recebe cada pedido do modelo, confere se o pedido é permitido e só então manda o comando para a placa. Um modelo que decide os passos e um programa que os executa formam um agente de IA.[^agente]

```plaintext
+--------------+   pedido  +--------------+ write 4 1 +--------------+
|    modelo    | --------> |    ranger    | --------> |    probe     | <-> pinos
| de linguagem | <-------- |   condutor   | <-------- |   aparelho   |
+--------------+  resposta +--------------+     ok    +--------------+
                            no computador                 na placa
                                   |                          |
                                   +--- wire, o protocolo ----+
```

O computador e a placa se falam pela **porta serial**, uma ligação por onde passa um byte de cada vez. Hoje ela chega ao computador pelo cabo USB da placa.

No [Capítulo 33](ch33-biblioteca.md) o sistema resolve um problema de bancada, que é a mesa em que se monta e se testa um circuito. Quatro pinos da placa estão livres, do 4 ao 7, e um fio liga dois deles. Qual par? Uma pessoa descobriria com um multímetro. O modelo descobre com dois comandos, `write` e `read`: pede `write 4 1`, depois `read 5` e `read 6`, e vê qual pino acompanha o pino 4.

## As três peças {#pecas}

| Peça | Nome | O que é | Onde roda |
| --- | --- | --- | --- |
| Aparelho | `probe` | O aparelho de medida: o programa que recebe um comando de texto, lê ou escreve um pino e responde | Primeiro no computador, onde é escrito e testado. Do [Capítulo 29](ch29-uart-driver.md) em diante, na placa |
| Protocolo | `wire` | A biblioteca com o código que os dois lados têm em comum. Neste livro ela tem um módulo só: a fila em que bytes e comandos esperam a vez | Dentro dos programas que a usam |
| Condutor | `ranger` | O programa que fica entre o modelo e o aparelho: recebe o pedido do modelo, confere se é permitido e manda o comando | No computador |

O livro usa sempre estas três palavras: **aparelho**, **protocolo** e **condutor**. Quando uma delas aparece, o texto está falando de uma destas peças.

O aparelho não é a placa. A placa é o hardware: o chip, os pinos e o cabo. O aparelho é o programa que roda nela e a faz obedecer a comandos. Por isso ele é escrito e testado no computador muito antes de a placa aparecer.

Alguns capítulos ainda chamam o aparelho de **instrumento**, o nome que a eletrônica dá a um aparelho de medida. As duas palavras falam da mesma peça, o `probe`.

O projeto passa pelos três tipos de programa para os quais Grizzly foi feito. O aparelho é um programa num chip pequeno, sem sistema operacional. O condutor é um programa de computador que fala com a rede, roda outros programas e não pode confiar no que recebe. O protocolo é uma biblioteca, escrita para ser usada por programas que você nunca vai ver. É a mesma linguagem nos três.

## O caminho, prática a prática {#caminho}

O livro tem cinco partes, e o projeto tem uma fase em cada uma.

| Parte | Capítulos | Fase do projeto |
| --- | --- | --- |
| [Parte I: O começo](parte-1.md) | 1 a 4 | Antes do projeto: dois programas soltos |
| [Parte II: Memória e tipos](parte-2.md) | 5 a 12 | As primeiras peças, cada uma no seu arquivo |
| [Parte III: Programas maiores](parte-3.md) | 13 a 24 | Das peças soltas aos pacotes, e o começo do protocolo |
| [Parte IV: Concorrência](parte-4.md) | 25 a 28 | O aparelho atende a comandos, e o condutor o opera |
| [Parte V: Até o metal](parte-5.md) | 29 a 35 | O aparelho vai para a placa, e as três peças trabalham juntas |

Os capítulos de número ímpar são as práticas, e cada prática escreve um programa. Alguns desses programas entram nas peças e seguem adiante. Os outros são **estudos**: resolvem em pequeno um problema que uma peça vai ter, e o código deles fica para trás quando o capítulo termina. A última coluna diz o que acontece com o código de cada prática.

| Capítulo | Peça | O que a prática escreve | O código segue? |
| --- | --- | --- | --- |
| [5](ch05-palavras.md) | Aparelho | `probe.grz`: ler uma linha digitada e separar as palavras do comando | Estudo |
| [7](ch07-ring-buffer.md) | Aparelho | `ring-buffer.grz`: a fila circular, em que os bytes de um comando esperam | Sim: o [Capítulo 13](ch13-modulos-pratica.md) a leva para a pasta do aparelho, e ela é o ponto de partida da fila do [Capítulo 17](ch17-generic-queue.md) |
| [9](ch09-command-parser.md) | Aparelho | `command-parser.grz`: os comandos da saída de sinal, um pino que pulsa numa proporção de 0 a 100% | Sim, até o [Capítulo 13](ch13-modulos-pratica.md), que o divide em módulos |
| [11](ch11-config-reader.md) | Condutor | `config-reader.grz`: a leitura da configuração da porta serial, com o motivo de cada erro | Estudo |
| [13](ch13-modulos-pratica.md) | Aparelho | A pasta `probe`: o `command-parser.grz` dividido em módulos, com a fila do `ring-buffer.grz` ao lado deles | Estudo |
| [15](ch15-registry.md) | Condutor | `registry.grz`: o registro das ferramentas que o modelo pode pedir, com o limite de chamadas de cada uma | Estudo |
| [17](ch17-generic-queue.md) | Protocolo | A pasta `wire`: a fila escrita uma vez, para qualquer tipo e qualquer capacidade | Sim, até o [Capítulo 33](ch33-biblioteca.md) |
| [19](ch19-testes-pratica.md) | Protocolo | Os testes da fila do `wire`: a ordem dos elementos, a fila cheia e a volta ao começo do array | Sim: vão com a fila para a biblioteca do [Capítulo 33](ch33-biblioteca.md) |
| [21](ch21-hex-dump.md) | Condutor | `hex-dump.grz`: uma ferramenta que mostra os bytes exatos de um arquivo | Sim: o condutor a oferece ao modelo no [Capítulo 27](ch27-counter-server.md) |
| [23](ch23-task-graph.md) | Condutor | `task-graph.grz`: o plano de um teste de bancada, com passos que esperam por outros | Estudo |
| [25](ch25-sensor-pipeline.md) | Aparelho | `sensor-pipeline.grz`: medir em vários pontos ao mesmo tempo, com uma tarefa para cada sensor | Estudo |
| [27](ch27-counter-server.md) | Aparelho e condutor | `counter-server`, o servidor de comandos do aparelho, e `ranger`, o condutor que o opera a pedido de um modelo | O `ranger` segue até o [Capítulo 33](ch33-biblioteca.md). O `counter-server` é um estudo |
| [29](ch29-uart-driver.md) | Aparelho | `uart-driver`: o código que põe para funcionar a porta serial da placa | Sim: o aparelho do [Capítulo 33](ch33-biblioteca.md) parte dele |
| [31](ch31-heartbeat.md) | Aparelho | `heartbeat`: o sinal de vida, um programa só que roda no computador e na placa | Estudo |
| [33](ch33-biblioteca.md) | As três | `wire` publicado como biblioteca, `probe` na placa e `ranger` no computador | É o sistema pronto |

## Os comandos do aparelho {#comandos}

O aparelho não é um programa só, que cresce do começo ao fim do livro. Ele é escrito três vezes, cada vez com o que a linguagem já ensinou, e os comandos mudam de uma para a outra. Esta tabela diz quais valem em cada capítulo.

| Capítulos | O que o aparelho faz | Comandos |
| --- | --- | --- |
| [5](ch05-palavras.md) | Ainda nada: o `probe.grz` lê uma linha e reconhece as palavras | Qualquer texto, como `read 4` e `write 5 1` |
| [9](ch09-command-parser.md) e [13](ch13-modulos-pratica.md) | O `command-parser.grz`, e depois a pasta `probe`, controlam a saída de sinal: um pino que pulsa numa proporção de 0 a 100%. A saída ainda é imaginária, e mora numa struct | `on`, `off`, `toggle`, `level 40` e `status` |
| [27](ch27-counter-server.md) | O `counter-server` guarda contadores com nome, como o de pulsos num pino, e atende aos comandos enquanto um relógio conta sozinho | `set pulsos 10`, `add pulsos 5`, `get pulsos`, `del pulsos` e `quit` |
| [33](ch33-biblioteca.md) | O `probe` da placa lê e escreve os quatro pinos livres | `read 6`, que responde `0` ou `1`, e `write 4 1`, que responde `ok`. Qualquer outro texto recebe `?` |

[^agente]: O [Capítulo 27](ch27-counter-server.md) escreve o programa que executa os passos, o condutor, e mostra como ele trabalha sem confiar no que o modelo escreve.
