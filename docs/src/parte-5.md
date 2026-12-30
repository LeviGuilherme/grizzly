# Parte V: Até o metal

*Capítulos 29 a 35 · fase do projeto: o aparelho vai para a placa, e as três peças trabalham juntas*

Nesta parte o programa sai do computador e vai para um microcontrolador, um computador inteiro num chip só, sem sistema operacional. Você escreve o código que fala direto com o chip, compila um programa para dois alvos e publica uma biblioteca. No fim, as três peças do projeto trabalham juntas: o aparelho de medida roda na placa, o condutor roda no computador e um modelo de linguagem decide o que medir.

## O que você já sabe

A [Parte IV: Concorrência](parte-4.md) ensinou as tarefas, os canais e os dados divididos, e deixou o condutor operando o aparelho no computador. Tudo o que você escreveu até aqui foi conferido pelo compilador. Nesta parte aparece o que ele não tem como conferir, como o que existe num endereço do chip, e a palavra que marca esses lugares: `unsafe`.

Se você chegou direto a esta parte, leia antes [O projeto do livro](projeto.md). A página apresenta o sistema que as práticas constroem e as três peças dele.

Você não precisa ter a placa. Sem ela, o comando `grizzly` roda os programas num emulador.

## O que vem nesta parte

| Capítulos | Na prática você escreve | O conceito explica |
| --- | --- | --- |
| [29](ch29-uart-driver.md) e [30](ch30-baixo-nivel.md) | O `uart-driver`: o driver da porta serial de um ESP32-S3, por onde os comandos vão chegar | O `unsafe`, os ponteiros crus, os bits com nome, o formato de uma struct, as interrupções e a convivência com código C |
| [31](ch31-heartbeat.md) e [32](ch32-compilacao.md) | O `heartbeat`, o sinal de vida do aparelho: um programa só, que roda no computador e na placa | O que o compilador resolve antes de o programa rodar: constantes, funções que rodam na compilação e o `if` com condição constante |
| [33](ch33-biblioteca.md) e [34](ch34-comando.md) | O `wire` publicado como biblioteca, e as três peças juntas pela primeira vez | O comando `grizzly` inteiro e o arquivo de projeto, para consulta |
| [35](ch35-encerramento.md) | Nada: o capítulo encerra o livro | O caminho percorrido, quando escolher Grizzly e por onde seguir |

## O projeto no fim desta parte

As três peças estão prontas, e o sistema resolve o problema do [Capítulo 33](ch33-biblioteca.md): descobrir quais dois pinos da placa estão ligados por um fio.

| Peça | O que existe no fim do livro |
| --- | --- |
| Aparelho, `probe` | O programa da placa. Ele junta os bytes que chegam pela porta serial, com o driver do [Capítulo 29](ch29-uart-driver.md), e atende a `read` e `write` nos quatro pinos livres |
| Protocolo, `wire` | A biblioteca publicada, com documentação, versão e testes |
| Condutor, `ranger` | O programa do computador. Ele recebe os pedidos do modelo, confere cada um e os envia à placa pela porta serial |

## Termos desta parte

Os termos estão na ordem em que aparecem.

| Termo | O que quer dizer | Onde é explicado |
| --- | --- | --- |
| **placa** | A placa de desenvolvimento em que o aparelho roda: um microcontrolador, os pinos dele e a entrada do cabo. O livro usa um ESP32-S3. | [Capítulo 29](ch29-uart-driver.md) |
| **microcontrolador** | Um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. | [Capítulo 29](ch29-uart-driver.md) |
| **porta serial** | A ligação por onde a placa e o computador trocam um byte de cada vez. O periférico do chip que cuida dela é a UART. | [Capítulo 29](ch29-uart-driver.md) |
| **driver** | O código que controla um periférico. | [Capítulo 29](ch29-uart-driver.md) |
| **periférico** | Uma parte do chip que faz um trabalho, como enviar bytes pela porta serial. O programa a controla por registradores. | [Capítulo 29](ch29-uart-driver.md) |
| **UART** | O periférico da porta serial. Ele envia e recebe bytes por dois fios. | [Capítulo 29](ch29-uart-driver.md) |
| **pacote de alvo** | O pacote que conhece um chip: o código de partida, a tabela de interrupções e a forma de carregar o programa. Os do ESP32-S3 e do Arduino Uno vêm com Grizzly. | [Capítulo 29](ch29-uart-driver.md) e [Capítulo 30](ch30-baixo-nivel.md) |
| **registrador** | Uma posição de memória num endereço fixo, que não guarda dados do programa. Escrever nela é dar uma ordem ao chip, e ler é perguntar algo a ele. | [Capítulo 29](ch29-uart-driver.md) |
| **atributo** | Uma anotação que começa com `@` e diz ao compilador algo sobre o que vem a seguir. | [Capítulo 29](ch29-uart-driver.md) e [Apêndice D](ap-d-atributos.md) |
| **`unsafe`** | A palavra que você escreve antes de uma expressão para assinar um fato que o compilador não pode conferir. Ela não desliga nenhuma conferência. | [Capítulo 30](ch30-baixo-nivel.md) |
| **ponteiro cru** | Um endereço com um tipo, sem as garantias de uma referência. É o tipo `Ptr<T>`, da biblioteca padrão. | [Capítulo 30](ch30-baixo-nivel.md) |
| **interrupção** | O aviso com que o chip para o que o programa está fazendo, chama uma função dele e depois devolve o controle. | [Capítulo 30](ch30-baixo-nivel.md) |
| **cão de guarda** | Um temporizador do chip que o programa precisa alimentar de tempos em tempos. Se o programa travar, o temporizador chega ao fim e o chip reinicia. | [Capítulo 30](ch30-baixo-nivel.md) |
| **alvo** | A máquina para a qual o programa é compilado. `host` é o computador em que você está, e os outros alvos são escolhidos com `--target`. | [Capítulo 31](ch31-heartbeat.md) |
| **sinal de vida** | A linha que o aparelho escreve a cada segundo, com o tempo que está ligado. É por ela que o condutor sabe que o aparelho continua do outro lado do fio. | [Capítulo 31](ch31-heartbeat.md) |
| **pino** | Um contato de metal da placa, onde se liga um fio do circuito. Em nível alto ele vale `1`, e em nível baixo, `0`. | [Capítulo 33](ch33-biblioteca.md) |

O [Glossário](glossario.md), no fim do livro, reúne os termos de todas as partes em ordem alfabética.
