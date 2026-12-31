# Parte IV: Concorrência

*Capítulos 25 a 28 · fase do projeto: o aparelho atende a comandos, e o condutor o opera*

Até aqui cada programa fez uma coisa de cada vez. Esta parte mostra como um programa Grizzly faz várias ao mesmo tempo, com tarefas e canais, e por que o defeito clássico desse tipo de programa, a corrida de dados, não compila. No projeto, o aparelho de medida ganha um servidor de comandos. E o condutor, o programa que opera o aparelho a pedido de um modelo de linguagem, é escrito e funciona pela primeira vez.

## O que você já sabe

A [Parte III: Programas maiores](parte-3.md) ensinou a dividir um programa em módulos e pacotes, a guardar quantidades variáveis de valores em coleções, a escrever generics e interfaces, a testar, e a usar closures, iteradores e pools. A regra das referências, do [Capítulo 6](ch06-dono-unico.md), continua sendo a base: é ela que o compilador aplica entre as tarefas.

Se você chegou direto a esta parte, leia antes [O projeto do livro](projeto.md). A página apresenta o sistema que as práticas constroem e as três peças dele.

## O que vem nesta parte

| Capítulos | Na prática você escreve | O conceito explica |
| --- | --- | --- |
| [25](ch25-sensor-pipeline.md) e [26](ch26-concorrencia.md) | O `sensor-pipeline.grz`: sensores produzem leituras, cada um na sua tarefa, e outra parte do programa as consome | Tarefas e grupos, o que atravessa de uma tarefa para outra, canais, a rede e os outros programas, a pilha de cada tarefa, os atômicos e as travas |
| [27](ch27-counter-server.md) e [28](ch28-desenho.md) | O `counter-server`, o servidor de comandos do aparelho no computador, e o `ranger`, o condutor que o opera | Como desenhar um programa: quem é dono de cada dado, onde tratar cada erro e o que deixar público |

O [Capítulo 28](ch28-desenho.md) não traz recurso novo da linguagem. Ele reúne as escolhas feitas até ali e as transforma em orientações.

## O projeto no fim desta parte

| Peça | O que já existe | O que falta |
| --- | --- | --- |
| Aparelho, `probe` | O `counter-server`: um programa de computador que guarda contadores com nome e atende aos comandos `set`, `add`, `get`, `del` e `quit` | Rodar na placa e mexer em pinos de verdade, na [Parte V: Até o metal](parte-5.md) |
| Protocolo, `wire` | A pasta `wire`, com a fila genérica `Queue` e os testes dela | Virar uma biblioteca publicada, no [Capítulo 33](ch33-biblioteca.md) |
| Condutor, `ranger` | O pacote `ranger`: ele inicia o aparelho como um processo, recebe os pedidos de um modelo, confere cada um e entrega o comando. O modelo é um arquivo de respostas gravadas ou um serviço HTTP | Falar com a placa pela porta serial, no [Capítulo 33](ch33-biblioteca.md) |

## Termos desta parte

Os termos estão na ordem em que aparecem.

| Termo | O que quer dizer | Onde é explicado |
| --- | --- | --- |
| **tarefa** | Um trecho do programa que roda ao mesmo tempo que os outros: uma função com a sua própria pilha. | [Capítulo 26](ch26-concorrencia.md) |
| **grupo** | O valor que cria as tarefas. Toda tarefa pertence a um grupo, e o grupo precisa chegar ao `join`, que espera todas elas. | [Capítulo 26](ch26-concorrencia.md) |
| **corrida de dados** | O defeito em que duas tarefas mexem no mesmo dado ao mesmo tempo, e o resultado muda de uma execução para outra. Em Grizzly, o programa que teria uma não compila. | [Capítulo 25](ch25-sensor-pipeline.md) e [Capítulo 26](ch26-concorrencia.md) |
| **canal** | Uma fila em que uma tarefa põe valores e outra os retira. Quem retira espera quando ela está vazia, e quem põe espera quando ela está cheia. | [Capítulo 26](ch26-concorrencia.md) |
| **pilha** | A memória em que as funções de uma tarefa guardam as suas variáveis. O compilador calcula quanta pilha cada tarefa pode chegar a usar. | [Capítulo 26](ch26-concorrencia.md) |
| **atômico** | Um número feito para ser alterado por várias tarefas, do tipo `Atomic<T>`. | [Capítulo 26](ch26-concorrencia.md) |
| **trava** | O tipo `Mutex<T>`, que protege um valor de qualquer tipo. O valor só é alcançado dentro de `lock`. | [Capítulo 26](ch26-concorrencia.md) |
| **deadlock** | O defeito em que tarefas esperam umas pelas outras para sempre. Em Grizzly, ele é um trap. | [Capítulo 26](ch26-concorrencia.md) |
| **processo** | Um programa em execução. Com o módulo `std.process`, um programa inicia outros, conversa com eles e os encerra. | [Capítulo 26](ch26-concorrencia.md) |
| **modelo de linguagem** | Um programa que recebe um texto e escreve a continuação dele. No projeto, é ele que decide o próximo comando. | [Capítulo 27](ch27-counter-server.md) |
| **agente de IA** | Um modelo de linguagem que decide os passos, junto com o programa que os executa. No projeto, esse programa é o condutor. | [Capítulo 27](ch27-counter-server.md) |
| **harness** | O nome em inglês de um programa como o condutor: a estrutura que conduz um agente de IA. | [Capítulo 27](ch27-counter-server.md) |

O [Glossário](glossario.md), no fim do livro, reúne os termos de todas as partes em ordem alfabética.
