# Olá, mundo

> **Onde estamos** · [Parte I: O começo](parte-1.md) · Capítulo 1 de 35 · prática
>
> **O projeto até aqui.** O projeto do livro ainda não começou. Esta parte prepara as ferramentas, com dois programas soltos. O projeto começa no [Capítulo 5](ch05-palavras.md).
>
> **Neste capítulo.** Você instala Grizzly, escreve o `hello-world`, um programa de quatro linhas, e o vê rodar. Ele é um programa solto, e fica para trás quando o capítulo termina.
>
> **Depois.** O [Capítulo 2](ch02-primeiros-passos.md) explica cada linha do programa e o que a instalação pôs no computador.
>
> **Termos.** *Compilar* é traduzir o texto do programa para um arquivo que o computador sabe executar, e esse arquivo é o *executável*. O *terminal* é a tela de texto em que você digita comandos. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte I](parte-1.md).

Este é o primeiro capítulo de prática. Nele você instala Grizzly, escreve um programa de quatro linhas e o vê rodar. Não se preocupe em entender cada palavra do programa agora: o Capítulo 2 volta a tudo o que aparece aqui e explica com calma.

O programa se chama `hello-world`, e ele faz o que manda a tradição: escreve uma saudação na tela.

## Preparando o ambiente

Você precisa de um terminal e de um editor de texto. Qualquer editor serve.

Se quiser só experimentar a linguagem antes de instalar, a página **Experimentar**, no site de Grizzly, compila e roda programas no próprio navegador. Ela serve para os exemplos deste livro que não usam arquivos, rede nem hardware.

No Linux e no macOS, abra o terminal e rode:

```console
$ curl -fsSL https://grizzly-lang.org/install.sh | sh
```

No Windows, baixe o instalador na página [grizzly-lang.org](https://grizzly-lang.org/) e abra-o. Ele instala Grizzly só para o seu usuário, sem pedir a senha de administrador.

Nos exemplos deste livro, o `$` e o `>` no começo da linha marcam o que você digita no terminal. Eles não fazem parte do comando. As linhas sem essa marca são o que o computador responde.

Quando a instalação terminar, feche o terminal, abra de novo e confira se deu certo:

```console
$ grizzly --version
grizzly x.y.z
```

Se aparecer um número de versão no lugar de `x.y.z`, está tudo pronto. Se o terminal disser que não conhece o comando `grizzly`, o Capítulo 2 tem uma seção sobre a instalação que resolve os problemas mais comuns.

## Escrevendo o programa

Crie uma pasta para guardar os programas deste livro e entre nela:

```console
$ mkdir praticas
$ cd praticas
```

Dentro dela, crie um arquivo chamado `hello-world.grz`. Os arquivos de código Grizzly terminam em `.grz`, e quando o nome tem mais de uma palavra elas são separadas por hífen.

Abra o arquivo no editor e digite o programa:

```c,grizzly
import std.io;

void main() {
    io.println("Olá, mundo!");
}
```

Digite exatamente como está, com as chaves, os parênteses e os pontos e vírgulas. Depois salve o arquivo.

## Compilando e rodando

De volta ao terminal, peça ao Grizzly para rodar o programa:

```console
$ grizzly run hello-world.grz
Olá, mundo!
```

Pronto. Você escreveu e rodou o seu primeiro programa em Grizzly.

Aconteceram duas coisas nesse comando. Primeiro o Grizzly **compilou** o programa, isto é, traduziu o texto que você escreveu para um arquivo que o computador sabe executar. Depois ele executou esse arquivo. Se você já programou em C, reconhece os dois passos. Se vem de uma linguagem como Python ou JavaScript, em que o programa roda direto do texto, a diferença vai ficar clara na próxima seção.

## O executável

O comando `run` é um atalho para o dia a dia. Para ver os dois passos separados, use `build`, que só compila:

```console
$ grizzly build hello-world.grz
```

Nada aparece na tela, e isso é bom sinal: o compilador só fala quando tem algo a dizer. Olhe a pasta e você vai encontrar um arquivo novo ao lado do seu programa. Ele se chama `hello-world` no Linux e no macOS, e `hello-world.exe` no Windows. Esse é o **executável**. Rode-o diretamente:

```console
$ ./hello-world
Olá, mundo!
```

No Windows, o comando é `.\hello-world.exe`.

O executável é independente. Você pode copiá-lo para outro computador com o mesmo sistema e ele roda, mesmo que Grizzly não esteja instalado lá. Não há nada a levar junto: nenhuma biblioteca, nenhum interpretador, nenhum programa auxiliar.

## Espiando por baixo do capô

O compilador do Grizzly não gera o executável sozinho. Ele traduz o seu programa para a linguagem C e entrega o resultado a um compilador C, que faz o resto. Você pode ver essa etapa intermediária:

```console
$ grizzly emit-c hello-world.grz
```

A resposta é um programa em C parecido com este:

```c
#include "grizzly.h"

#line 3 "hello-world.grz"
void hello_world_main(void) {
#line 4 "hello-world.grz"
    std_io_println(GRZ_STR("Olá, mundo!"));
}
```

Você não precisa ler C para usar Grizzly, e não vai precisar deste comando no dia a dia. Ele está aqui para mostrar uma coisa: não há mágica entre o que você escreve e o que o computador executa. A sua função `main` virou uma função em C, e a chamada a `io.println` virou uma chamada de função comum. Ao longo do livro vamos voltar a este comando sempre que quisermos conferir quanto custa uma construção da linguagem.

## Errando de propósito

Programar é, em boa parte, ler mensagens de erro. Vale a pena conhecer uma agora, enquanto o programa é pequeno e o erro é seu por escolha.

Abra o `hello-world.grz` e apague o ponto e vírgula do fim da linha do `io.println`:

**Não compila**

```c,grizzly
import std.io;

void main() {
    io.println("Olá, mundo!")
}
```

Salve e rode de novo:

```console
$ grizzly run hello-world.grz
error[E0002]: expected `;` after this statement
 --> hello-world.grz:4:30
  |
4 |     io.println("Olá, mundo!")
  |                              ^ add `;` here
```

O compilador se recusou a gerar o executável e explicou por quê. Leia a mensagem de cima para baixo:

- A primeira linha diz qual é o problema: faltou um ponto e vírgula.
- A segunda diz onde: no arquivo `hello-world.grz`, linha 4, coluna 30.
- As últimas mostram a sua linha e apontam, com `^`, o lugar exato.

Toda mensagem do compilador tem essa forma. Algumas trazem mais uma ou duas linhas no fim: `note:` acrescenta um fato que ajuda a entender o problema, como o outro lugar do programa envolvido, e `help:` sugere a correção.

Repare que o programa não rodou. Em Grizzly, um programa com erro não roda pela metade nem roda errado: ele simplesmente não é gerado. Você vai ver essa ideia crescer ao longo do livro, porque o compilador verifica muito mais do que pontuação.

Coloque o ponto e vírgula de volta, salve e rode mais uma vez para confirmar que a saudação voltou.

## O que você fez

Neste capítulo você:

- instalou Grizzly e conferiu a instalação;
- escreveu um programa no arquivo `hello-world.grz`;
- compilou e rodou com `grizzly run`, e gerou um executável com `grizzly build`;
- viu o C que o compilador produz, com `grizzly emit-c`;
- provocou um erro de compilação e leu a mensagem.

Ficaram perguntas sem resposta. O que é `import std.io`? Por que `void` antes de `main`? Por que `io.println` e não só `println`? O que mais o comando `grizzly` sabe fazer? O Capítulo 2 responde a todas elas.
