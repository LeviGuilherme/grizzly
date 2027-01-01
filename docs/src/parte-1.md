# Parte I: O começo

*Capítulos 1 a 4 · fase do projeto: antes do projeto, dois programas soltos*

Esta parte põe Grizzly para funcionar no seu computador e apresenta a base da linguagem: variáveis, tipos, contas, funções, decisões e repetições. Quase tudo aqui existe em outras linguagens. O que muda é o que Grizzly não deixa passar em silêncio: uma conta que não cabe no tipo, uma posição fora de um array, uma variável sem valor.

## O que você já sabe

O livro supõe que você já programou em alguma linguagem, qualquer uma. Nada de Grizzly é necessário para começar.

Se você vem do C, a sintaxe vai parecer conhecida desde a primeira página. O [Apêndice F: vindo do C](ap-f-vindo-do-c.md) lista o que muda, construção por construção.

Se você vem do C++, do C#, do Java, do Go ou do JavaScript, comece pela parte da sua linguagem no [Apêndice G: vindo de outras linguagens](ap-g-outras-linguagens.md).

## O que vem nesta parte

Os capítulos andam em pares. O capítulo de número ímpar é uma prática: você escreve um programa. O capítulo de número par é o conceito: ele explica o que apareceu no programa.

| Capítulos | Na prática você escreve | O conceito explica |
| --- | --- | --- |
| [1](ch01-hello-world.md) e [2](ch02-primeiros-passos.md) | O `hello-world`, que escreve uma linha na tela. Para isso você instala Grizzly, compila e roda | O que a instalação pôs no computador, cada linha do programa, o caminho do texto ao executável e o comando `grizzly` |
| [3](ch03-hailstone.md) e [4](ch04-conceitos-comuns.md) | O `hailstone`, que recebe um número e calcula uma sequência. Nele aparece o primeiro trap | Variáveis, tipos, contas e overflow, conversões, arrays, funções, `if`, `while` e `for` |

O [Capítulo 4](ch04-conceitos-comuns.md) é longo, e vale a leitura mesmo para quem já programa: é nos detalhes dele que Grizzly se separa do C.

## O projeto no fim desta parte

O projeto do livro ainda não começou. O `hello-world` e o `hailstone` são programas soltos, e ficam para trás quando os capítulos deles terminam. O que segue adiante é o que você aprendeu com eles.

O projeto começa no [Capítulo 5](ch05-palavras.md). A página [O projeto do livro](projeto.md) mostra aonde ele chega.

## Termos desta parte

Os termos estão na ordem em que aparecem.

| Termo | O que quer dizer | Onde é explicado |
| --- | --- | --- |
| **compilar** | Traduzir o texto de um programa para um arquivo que o computador sabe executar. | [Capítulo 1](ch01-hello-world.md) |
| **executável** | O arquivo que a compilação produz. Ele roda sozinho, mesmo num computador em que Grizzly não está instalado. | [Capítulo 1](ch01-hello-world.md) |
| **módulo** | Um conjunto de funções e tipos com um nome. Cada arquivo `.grz` é um módulo. | [Capítulo 2](ch02-primeiros-passos.md) e [Capítulo 14](ch14-modulos.md) |
| **biblioteca padrão** | O conjunto de módulos que vem com a linguagem. O nome de cada um começa com `std`. | [Capítulo 2](ch02-primeiros-passos.md) |
| **função** | Um trecho de programa com nome, que recebe valores e pode devolver um. | [Capítulo 4](ch04-conceitos-comuns.md) |
| **instrução** | Cada passo que o programa executa. Uma instrução termina com ponto e vírgula. | [Capítulo 2](ch02-primeiros-passos.md) |
| **variável** | Um lugar com nome onde o programa guarda um valor. | [Capítulo 4](ch04-conceitos-comuns.md) |
| **tipo** | O que diz quanto espaço um valor ocupa e o que se pode fazer com ele. O compilador conhece o tipo de tudo antes de o programa rodar. | [Capítulo 4](ch04-conceitos-comuns.md) |
| **trap** | A parada do programa no ponto em que ele detectou um defeito. A mensagem diz o tipo do defeito, o arquivo e a linha. | [Capítulo 3](ch03-hailstone.md) e [Capítulo 12](ch12-erros.md) |
| **faixa** | Uma sequência de números escrita como `a..b`. Ela começa em `a` e termina antes de `b`. | [Capítulo 4](ch04-conceitos-comuns.md) |
| **constante** | Um valor com nome que não muda depois de criado, declarado com `const`. | [Capítulo 4](ch04-conceitos-comuns.md) e [Capítulo 32](ch32-compilacao.md) |
| **escopo** | O trecho em que uma variável existe: da linha em que é declarada até o fim do bloco. | [Capítulo 4](ch04-conceitos-comuns.md) |
| **literal** | Um número escrito no próprio programa, como `6`. Ele assume o tipo que o lugar pede. | [Capítulo 4](ch04-conceitos-comuns.md) |
| **array** | Uma sequência de valores do mesmo tipo, de tamanho fixo. O tamanho faz parte do tipo. | [Capítulo 4](ch04-conceitos-comuns.md) |
| **overflow** | Uma conta cujo resultado não cabe no tipo. Em Grizzly, um overflow é um trap. | [Capítulo 4](ch04-conceitos-comuns.md) |
| **assinatura** | A primeira linha de uma função: o tipo do valor devolvido, o nome e os parâmetros. | [Capítulo 4](ch04-conceitos-comuns.md) |
| **parâmetro** | Cada valor que uma função recebe, declarado na assinatura com o seu tipo e o seu nome. A função recebe uma cópia do valor entregue na chamada. O [Capítulo 6](ch06-dono-unico.md) explica os dois casos em que não há cópia: o valor que é um recurso, que passa a ser da função, e o parâmetro `ref` ou `const ref`. | [Capítulo 4](ch04-conceitos-comuns.md) |

O [Glossário](glossario.md), no fim do livro, reúne os termos de todas as partes em ordem alfabética.
