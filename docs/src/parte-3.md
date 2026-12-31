# Parte III: Programas maiores

*Capítulos 13 a 24 · fase do projeto: das peças soltas aos pacotes, e o começo do protocolo*

Um programa de verdade não cabe num arquivo. Esta parte mostra como Grizzly organiza um programa que cresce: módulos e pacotes, coleções de tamanho variável, código escrito uma vez para muitos tipos, testes, closures, iteradores e pools. No projeto, os arquivos do aparelho de medida, o `probe`, viram uma pasta de módulos. O condutor, o programa que vai operar o aparelho, ganha três estudos. E nasce a terceira peça: o protocolo, a biblioteca que os dois têm em comum.

## O que você já sabe

A [Parte II: Memória e tipos](parte-2.md) ensinou a regra do dono único, as referências, as structs com os seus métodos, os enums, os opcionais e os erros devolvidos como valores. Os programas dela eram arquivos soltos.

Se você chegou direto a esta parte, leia antes [O projeto do livro](projeto.md). A página apresenta o sistema que as práticas constroem e as três peças dele.

## O que vem nesta parte

| Capítulos | Na prática você escreve | O conceito explica |
| --- | --- | --- |
| [13](ch13-modulos-pratica.md) e [14](ch14-modulos.md) | A pasta `probe`: os arquivos do aparelho divididos em módulos, cada um com o seu assunto | Módulos, `import`, o que é público e o que é privado, pacotes e dependências |
| [15](ch15-registry.md) e [16](ch16-colecoes.md) | O `registry.grz`, o registro das ferramentas que o condutor oferece ao modelo de linguagem, com o limite de chamadas de cada uma | As coleções `List`, `Text` e `Map`, os alocadores e a arena |
| [17](ch17-generic-queue.md) e [18](ch18-generics.md) | A pasta `wire`, com a fila circular escrita uma vez para qualquer tipo e qualquer capacidade | Generics, interfaces e a anotação `from`, que diz de onde vem uma referência devolvida |
| [19](ch19-testes-pratica.md) e [20](ch20-testes.md) | Os testes da fila do `wire` | O que testar, onde ficam os testes e o comando `grizzly test` |
| [21](ch21-hex-dump.md) e [22](ch22-closures-iteradores.md) | O `hex-dump.grz`, que mostra os bytes exatos de um arquivo | Funções como valores, closures e iteradores |
| [23](ch23-task-graph.md) e [24](ch24-pools.md) | O `task-graph.grz`, que guarda o plano de um teste de bancada e diz em que ordem fazer cada passo | Pools, handles, estruturas ligadas e o que acontece quando um valor deixa de existir, com `Drop` e `Linear` |

No [Capítulo 23](ch23-task-graph.md), **tarefa** quer dizer um passo de um plano de teste. A partir da [Parte IV: Concorrência](parte-4.md), a palavra tem o sentido que a linguagem dá a ela: um trecho do programa que roda ao mesmo tempo que os outros.

## O projeto no fim desta parte

| Peça | O que já existe | O que falta |
| --- | --- | --- |
| Aparelho, `probe` | A pasta `probe`, com os arquivos `main.grz`, `command.grz`, `wave.grz`, `ring.grz` e `util/text.grz`. Ela lê comandos do teclado e controla a saída de sinal | Atender a comandos enquanto faz outras coisas, na [Parte IV: Concorrência](parte-4.md), e ir para a placa, na [Parte V: Até o metal](parte-5.md) |
| Protocolo, `wire` | A pasta `wire`, com a fila genérica `Queue` e os testes dela | Virar uma biblioteca publicada, no [Capítulo 33](ch33-biblioteca.md) |
| Condutor, `ranger` | Três estudos: o registro de ferramentas, o plano de um teste e o `hex-dump`, que o condutor vai oferecer como ferramenta | O condutor é escrito no [Capítulo 27](ch27-counter-server.md) |

## Termos desta parte

Os termos estão na ordem em que aparecem.

| Termo | O que quer dizer | Onde é explicado |
| --- | --- | --- |
| **privado** | O que só o próprio módulo enxerga. Tudo o que um módulo declara é privado, a menos que seja marcado com `pub`. | [Capítulo 14](ch14-modulos.md) |
| **público** | O que um módulo oferece aos outros, marcado com `pub`. O conjunto do que é público forma a interface do módulo. | [Capítulo 14](ch14-modulos.md) |
| **pacote** | Uma pasta de módulos que forma um programa, com um `main.grz`, ou uma biblioteca, com um `lib.grz`. | [Capítulo 14](ch14-modulos.md) |
| **biblioteca** | Um pacote que existe para ser usado por outros pacotes. Ele tem um `lib.grz` no lugar do `main.grz`. | [Capítulo 14](ch14-modulos.md) e [Capítulo 33](ch33-biblioteca.md) |
| **dependência** | Um pacote que outro pacote usa. | [Capítulo 14](ch14-modulos.md) |
| **ferramenta** | Uma ação que o modelo pode pedir ao condutor, como ler um pino. O condutor só executa as que estão na lista dele. | [Capítulo 15](ch15-registry.md) e [Capítulo 27](ch27-counter-server.md) |
| **coleção** | Um tipo que guarda uma quantidade variável de valores. As mais usadas são `List`, `Text` e `Map`. | [Capítulo 16](ch16-colecoes.md) |
| **capacidade** | O número máximo de valores que uma coleção guarda. Ela é escrita no tipo, como em `List<u32, 32>`, ou depende da memória de um alocador. | [Capítulo 16](ch16-colecoes.md) |
| **alocador** | Um valor que administra um bloco de memória e entrega pedaços dele a quem pede. Ele é sempre entregue como argumento. | [Capítulo 16](ch16-colecoes.md) |
| **arena** | O alocador mais simples. Ela entrega os pedaços um depois do outro e devolve tudo de uma vez. | [Capítulo 16](ch16-colecoes.md) |
| **generic** | Uma struct ou uma função escrita uma vez para muitos tipos, com parâmetros entre `<` e `>`. Ela funciona como um molde: o compilador gera uma versão para cada uso. | [Capítulo 18](ch18-generics.md) |
| **molde** | A imagem que o livro usa para um generic. `Queue<T>` é o molde, e `Queue<u8>` é um tipo feito com ele. | [Capítulo 17](ch17-generic-queue.md) e [Capítulo 18](ch18-generics.md) |
| **parâmetro de tipo** | Um nome entre `<` e `>`, como `T`, que fica no lugar de um tipo que só é escolhido no uso. | [Capítulo 18](ch18-generics.md) |
| **interface** | Uma lista de funções que um tipo precisa ter. Num generic, `T: Interface` só aceita os tipos que a têm. A palavra também nomeia o conjunto do que um módulo torna público. | [Capítulo 18](ch18-generics.md) |
| **teste** | Uma função marcada com `@test`, que usa o código e afirma com `assert` o que deve ser verdade. | [Capítulo 20](ch20-testes.md) |
| **hex dump** | Uma listagem que mostra cada byte de um arquivo como um número, dezesseis por linha. | [Capítulo 21](ch21-hex-dump.md) |
| **iterador** | Um valor que entrega outros valores, um de cada vez. O `for` sabe percorrê-lo. | [Capítulo 22](ch22-closures-iteradores.md) |
| **closure** | Uma função sem nome, escrita no lugar em que é usada. | [Capítulo 22](ch22-closures-iteradores.md) |
| **capturar** | Usar, dentro de uma closure, uma variável da função em que ela foi escrita. | [Capítulo 22](ch22-closures-iteradores.md) |
| **pool** | Um conjunto de valores do mesmo tipo, em que cada valor tem um lugar que não muda. | [Capítulo 24](ch24-pools.md) |
| **handle** | O que um pool entrega quando guarda um valor. É a única forma de chegar ao valor. | [Capítulo 24](ch24-pools.md) |

O [Glossário](glossario.md), no fim do livro, reúne os termos de todas as partes em ordem alfabética.
