# Parte II: Memória e tipos

*Capítulos 5 a 12 · fase do projeto: as primeiras peças, cada uma no seu arquivo*

Nesta parte começa o projeto do livro, e com ele a ideia central de Grizzly: todo valor tem um dono, e só um. As quatro práticas escrevem os primeiros programas de duas peças do projeto. Uma é o aparelho de medida que o livro constrói, o `probe`. A outra é o condutor, o programa que mais adiante vai operar o aparelho. Os quatro conceitos explicam a memória e os tipos que esses programas usam.

## O que você já sabe

A [Parte I: O começo](parte-1.md) ensinou a escrever, compilar e rodar um programa de um arquivo só, com variáveis, tipos inteiros, arrays, funções, `if`, `while` e `for`. Você também viu um trap: a conta que não cabe no tipo para o programa e diz a linha.

Se você chegou direto a esta parte, leia antes [O projeto do livro](projeto.md). A página apresenta o sistema que as práticas constroem e as três peças dele.

## O que vem nesta parte

| Capítulos | Na prática você escreve | O conceito explica |
| --- | --- | --- |
| [5](ch05-palavras.md) e [6](ch06-dono-unico.md) | O começo do aparelho: o `probe.grz` lê uma linha e separa as palavras do comando | O dono único, a cópia e o move, os empréstimos com `ref` e `const ref`, os slices e as referências |
| [7](ch07-ring-buffer.md) e [8](ch08-structs.md) | O `ring-buffer.grz`, a fila circular em que os bytes de um comando vão esperar | Structs, métodos e argumentos com nome |
| [9](ch09-command-parser.md) e [10](ch10-enums.md) | O `command-parser.grz`, com os comandos da saída de sinal do aparelho: ligar, desligar e ajustar o nível | Enums, `switch`, padrões e opcionais |
| [11](ch11-config-reader.md) e [12](ch12-erros.md) | O `config-reader.grz`, o leitor de configuração do condutor, que diz o que há de errado em cada linha | Os erros devolvidos como valores, `try`, `defer`, os traps e os contratos |

O [Capítulo 6](ch06-dono-unico.md) é o mais importante do livro. Tudo o que vem depois, das coleções às tarefas, se apoia nas três regras dele. Leia-o sem pressa, e rode cada exemplo.

## O projeto no fim desta parte

| Peça | O que já existe | O que falta |
| --- | --- | --- |
| Aparelho, `probe` | Três arquivos soltos: `probe.grz`, `ring-buffer.grz` e `command-parser.grz`. O último controla a saída de sinal, que ainda é imaginária e mora numa struct | Um programa só: o [Capítulo 13](ch13-modulos-pratica.md) divide o `command-parser.grz` em módulos, na pasta `probe`, e leva a fila para lá. A placa só entra no [Capítulo 29](ch29-uart-driver.md) |
| Protocolo, `wire` | Nada | Ele começa no [Capítulo 17](ch17-generic-queue.md) |
| Condutor, `ranger` | Um estudo: o `config-reader.grz`, que lê a configuração da porta serial | O condutor é escrito no [Capítulo 27](ch27-counter-server.md) |

## Termos desta parte

Os termos estão na ordem em que aparecem.

| Termo | O que quer dizer | Onde é explicado |
| --- | --- | --- |
| **dono** | A variável que guarda um valor. Todo valor tem um único dono, e deixa de existir quando o dono chega ao fim do escopo. | [Capítulo 6](ch06-dono-unico.md) |
| **dado simples** | Um valor que é só o conjunto dos seus bytes, como um número. Atribuir um dado simples faz uma cópia. | [Capítulo 6](ch06-dono-unico.md) |
| **recurso** | Um valor que representa algo de fora do programa, como um arquivo aberto, e que precisa ser encerrado exatamente uma vez. Um recurso não é copiado. | [Capítulo 6](ch06-dono-unico.md) e [Capítulo 24](ch24-pools.md) |
| **mover** | Passar um recurso para outro dono. A variável antiga deixa de valer. | [Capítulo 6](ch06-dono-unico.md) |
| **empréstimo** | O acesso que uma função recebe a um valor sem virar dona dele. Vários podem ler ao mesmo tempo, ou um só pode escrever. | [Capítulo 6](ch06-dono-unico.md) |
| **slice** | Um pedaço de um array que tem outro dono. Ele guarda só onde o pedaço começa e quantos elementos tem. O tipo `str` é um slice de texto. | [Capítulo 6](ch06-dono-unico.md) |
| **referência** | O nome comum de tudo o que dá acesso a um dado sem ser dono dele, como um slice ou um parâmetro `ref`. | [Capítulo 6](ch06-dono-unico.md) |
| **origem** | O lugar de onde uma referência veio. Uma referência nunca vive mais que a origem. | [Capítulo 6](ch06-dono-unico.md) |
| **congelada** | Diz-se da origem de uma referência de leitura que ainda vai ser usada: ela pode ser lida, mas não alterada. | [Capítulo 6](ch06-dono-unico.md) |
| **travada** | Diz-se da origem de uma referência de escrita que ainda vai ser usada: ninguém mais toca nela. | [Capítulo 6](ch06-dono-unico.md) |
| **fila circular** | Uma fila que guarda um número fixo de valores e os devolve na ordem em que chegaram. Quando chega ao fim do seu array, ela volta a usar o começo. | [Capítulo 7](ch07-ring-buffer.md) |
| **campo** | Cada parte de uma struct, com o seu tipo e o seu nome. | [Capítulo 8](ch08-structs.md) |
| **método** | Uma função escrita dentro de um tipo, como uma struct, que recebe um valor desse tipo como primeiro parâmetro. Ela é chamada com um ponto depois do valor. | [Capítulo 8](ch08-structs.md) |
| **saída de sinal** | Um pino que pulsa numa proporção que você escolhe, de 0 a 100%. É a primeira coisa que o aparelho aprende a controlar. | [Capítulo 9](ch09-command-parser.md) |
| **variante** | Cada uma das possibilidades de um `enum`. Uma variante pode carregar dados, que só existem quando o valor é aquela variante. | [Capítulo 10](ch10-enums.md) |
| **opcional** | O tipo `T?`, que contém um valor de `T` ou é `none`. | [Capítulo 10](ch10-enums.md) |
| **padrão** | O que vem depois de `case`: a descrição de um formato de valor, que pode ter nomes, valores fixos e `_`. | [Capítulo 10](ch10-enums.md) |
| **falha esperada** | Uma falha causada pelo mundo de fora, como um texto digitado errado. O programa a recebe como um erro, e a trata. | [Capítulo 12](ch12-erros.md) |
| **defeito** | Uma falha causada por quem escreveu o programa, como uma posição fora do array. Um defeito termina num trap. | [Capítulo 12](ch12-erros.md) |
| **erro** | O valor que uma função devolve no lugar do resultado quando acontece uma falha esperada. O tipo `T!E` é um `T`, quando deu certo, ou um erro `E`. | [Capítulo 12](ch12-erros.md) |
| **contrato** | Uma regra escrita na assinatura de uma função, com `where`, que diz o que a função exige de quem a chama. | [Capítulo 12](ch12-erros.md) |

O [Glossário](glossario.md), no fim do livro, reúne os termos de todas as partes em ordem alfabética.
