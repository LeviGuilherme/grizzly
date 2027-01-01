# A sequência de granizo

> **Onde estamos** · [Parte I: O começo](parte-1.md) · Capítulo 3 de 35 · prática
>
> **O projeto até aqui.** O projeto do livro ainda não começou. Você já sabe escrever, compilar e rodar um programa ([Capítulo 1](ch01-hello-world.md)).
>
> **Neste capítulo.** Você escreve o `hailstone`, que recebe um número e calcula uma sequência. Nele aparece o primeiro trap. É um programa solto, e fica para trás quando o capítulo termina.
>
> **Depois.** O [Capítulo 4](ch04-conceitos-comuns.md) explica as variáveis, os tipos, as contas e os laços que aparecem aqui. O projeto começa no [Capítulo 5](ch05-palavras.md).
>
> **Termos.** Um *trap* é a parada do programa no ponto em que ele detectou um defeito. Um *bit* vale 0 ou 1, e é a unidade em que se mede o tamanho de um número. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte I](parte-1.md).

Nesta prática o programa começa a fazer contas. Você vai escrever o `hailstone`, que recebe um número e aplica a ele uma regra muito simples, repetidas vezes:

- se o número é par, divide por 2;
- se é ímpar, multiplica por 3 e soma 1.

O programa para quando chega em 1. Começando em 6, por exemplo, a sequência é 3, 10, 5, 16, 8, 4, 2, 1.

Essa é a sequência de Collatz. Os números sobem e descem sem padrão aparente antes de cair, como uma pedra de granizo dentro de uma nuvem, e daí vem o nome em inglês, _hailstone_. Até hoje ninguém conseguiu provar que ela sempre chega em 1, embora chegue para todo número já testado.

Como na prática anterior, digite, rode e observe. O Capítulo 4 explica cada peça.

## Um passo da regra

Crie o arquivo `hailstone.grz` na sua pasta de práticas e comece por um único passo da regra:

```c,grizzly
import std.io;

void main() {
    u8 n = 6;
    if (n % 2 == 0) {
        n = n / 2;
    } else {
        n = 3 * n + 1;
    }
    io.println("{n}");
}
```

Rode:

```console
$ grizzly run hailstone.grz
3
```

Seis é par, e a metade de seis é três. Troque o `6` por `7`, rode de novo e a resposta passa a ser 22.

Há quatro novidades aqui, e por enquanto basta uma frase para cada:

- `u8 n = 6;` cria uma **variável** chamada `n`, que guarda um número, e põe nela o valor 6.
- `n % 2` é o resto da divisão de `n` por 2. Quando o resto é zero, o número é par.
- `if` e `else` escolhem um de dois caminhos.
- Em `io.println("{n}")`, as chaves marcam o lugar onde o valor de `n` é escrito. Dentro das chaves cabe o nome de uma variável ou de um campo, como `{item.name}`, e o compilador confere que ele existe.

## Repetindo até chegar em 1

Um passo só não é uma sequência. Envolva a regra num `while`, que repete o bloco enquanto a condição for verdadeira:

```c,grizzly
import std.io;

void main() {
    u8 n = 6;
    while (n != 1) {
        if (n % 2 == 0) {
            n = n / 2;
        } else {
            n = 3 * n + 1;
        }
        io.println("{n}");
    }
}
```

```console
$ grizzly run hailstone.grz
3
10
5
16
8
4
2
1
```

O `!=` quer dizer "diferente de". O programa repete a regra enquanto `n` for diferente de 1, e escreve o número a cada volta.

## O número que não coube

Agora troque o número inicial por 27, que tem uma sequência famosa por ser longa:

**Gera trap**

```c,grizzly
import std.io;

void main() {
    u8 n = 27;
    while (n != 1) {
        if (n % 2 == 0) {
            n = n / 2;
        } else {
            n = 3 * n + 1;
        }
        io.println("{n}");
    }
}
```

```console
$ grizzly run hailstone.grz
82
41
124
62
31
94
47
142
71
214
107
trap: overflow at hailstone.grz:9
```

O programa compilou, começou a rodar e parou no meio com uma mensagem. Isso é um **trap**: o programa detectou, enquanto rodava, que ia fazer algo errado, e parou antes de fazer.

A mensagem diz o que houve e onde. Um _overflow_ é uma conta cujo resultado não cabe no lugar reservado para ele. O número depois do nome do arquivo é a linha em que a conta está: aqui, `n = 3 * n + 1;`. O último número escrito foi 107. O próximo seria 3 × 107 + 1 = 322.

O problema está no `u8`. Esse é o **tipo** da variável, e ele diz quanto espaço ela ocupa: 8 bits, o suficiente para os números de 0 a 255. O 322 não cabe.

Vale parar um instante aqui, porque este é um dos comportamentos que definem Grizzly. Em C, a mesma conta daria 66, que são os 8 bits que sobram de 322, e o programa seguiria em frente com um número errado, sem aviso nenhum. Em Grizzly, uma conta que estoura o tipo nunca produz um resultado errado em silêncio. O programa para e aponta a linha.

A correção é dar mais espaço à variável. Troque `u8` por `u32`, que tem 32 bits e guarda números até pouco mais de 4 bilhões:

```c,grizzly
    u32 n = 27;
```

Rode de novo. Agora a sequência vai até o fim: sobe até 9232 antes de cair, e chega em 1 depois de 111 passos.

## Contando os passos

Cento e onze linhas são muitas para contar com o dedo. Faça o programa contar, com uma segunda variável:

```c,grizzly
import std.io;

void main() {
    u32 n = 27;
    u32 steps = 0;
    while (n != 1) {
        if (n % 2 == 0) {
            n = n / 2;
        } else {
            n = 3 * n + 1;
        }
        steps += 1;
        io.println("{n}");
    }
    io.println("Chegou a 1 em {steps} passos.");
}
```

A instrução `steps += 1;` soma 1 ao que já estava em `steps`. A última linha da saída passa a ser:

```console
Chegou a 1 em 111 passos.
```

## Perguntando o número

Mudar o programa a cada número novo cansa. Peça o número a quem está usando o programa:

```c,grizzly
    u32 n = io.ask_u32("Digite um número: ");
```

A função `io.ask_u32` escreve a pergunta, espera a pessoa digitar e devolve o número digitado. Se a pessoa digitar algo que não é um número, ela pergunta de novo.

```console
$ grizzly run hailstone.grz
Digite um número: 6
3
10
5
16
8
4
2
1
Chegou a 1 em 8 passos.
```

Experimente outros números. Depois experimente o zero:

**Comportamento indesejado**

```console
$ grizzly run hailstone.grz
Digite um número: 0
0
0
0
0
```

O programa não para mais. Zero é par, a metade de zero é zero, e a condição `n != 1` continua verdadeira para sempre. Aperte `Ctrl+C` para interromper.

Repare que desta vez o compilador não reclamou e não houve trap. O programa faz exatamente o que você escreveu; o que você escreveu é que não era o que queria. Esse tipo de erro é seu para resolver. Recuse o zero antes de começar:

```c,grizzly
    u32 n = io.ask_u32("Digite um número: ");
    if (n == 0) {
        io.println("O zero não vale: a sequência nunca sairia dele.");
        return;
    }
```

O `==` compara dois valores, e o `return` encerra a função ali mesmo. Como a função é a `main`, o programa termina.

## Dando nome à regra

A regra da sequência está misturada com o resto do programa. Ela merece uma função própria:

```c,grizzly
import std.io;

void main() {
    u32 n = io.ask_u32("Digite um número: ");
    if (n == 0) {
        io.println("O zero não vale: a sequência nunca sairia dele.");
        return;
    }

    u32 steps = 0;
    while (n != 1) {
        n = next(n);
        steps += 1;
        io.println("{n}");
    }
    io.println("Chegou a 1 em {steps} passos.");
}

// Calcula o termo seguinte da sequência.
u32 next(u32 n) {
    if (n % 2 == 0) {
        return n / 2;
    }
    return 3 * n + 1;
}
```

A função `next` recebe um número e devolve o seguinte. Compare a primeira linha dela com a da `main`: no lugar de `void` está `u32`, que é o tipo do valor devolvido, e entre os parênteses está `u32 n`, o valor que ela recebe. O `return` agora leva um valor junto.

A linha que começa com `//` é um **comentário**. O compilador a ignora; ela está ali para quem lê.

O programa faz o mesmo que antes, mas o laço da `main` ficou mais fácil de ler: calcula o próximo, conta um passo, escreve.

## Uma tabela

Para fechar, uma variação. Em vez de mostrar a sequência de um número, mostre quantos passos leva cada número de 1 a 10. Guarde o programa anterior e troque a `main` por estas duas funções:

```c,grizzly
void main() {
    const u32 LAST = 10;
    for (i in 1..LAST + 1) {
        io.println("{i} leva {} passos", count_steps(i));
    }
}

// Conta quantos passos a sequência leva para ir de `start` até 1.
u32 count_steps(u32 start) {
    u32 n = start;
    u32 steps = 0;
    while (n != 1) {
        n = next(n);
        steps += 1;
    }
    return steps;
}
```

```console
$ grizzly run hailstone.grz
1 leva 0 passos
2 leva 1 passos
3 leva 7 passos
4 leva 2 passos
5 leva 5 passos
6 leva 8 passos
7 leva 16 passos
8 leva 3 passos
9 leva 19 passos
10 leva 6 passos
```

O `for` repete o bloco uma vez para cada número de uma faixa, e `i` é o número da vez. A faixa `1..LAST + 1` começa em 1 e vai até 11, sem incluir o 11. A palavra `const` cria um valor com nome que não muda depois de criado.

O `io.println` desta versão usa a outra forma de marcar um lugar no texto. Entre as chaves só cabe um nome, de variável ou de campo, e `count_steps(i)` é uma chamada. Para valores assim, as chaves ficam vazias e o valor vem depois do texto: cada `{}` recebe o próximo valor da lista, na ordem, como no `printf` do C. As duas formas podem aparecer no mesmo texto, como em `"{i} leva {} passos"`. Este livro segue uma regra simples, e é a que recomendamos: um nome vai dentro das chaves, e uma conta ou uma chamada vai depois do texto.

Mude `LAST` para 30 e procure o 27 na tabela.

## Para experimentar

- Volte à versão que pergunta o número e digite 159487. O que acontece, e em que linha? Que troca resolve?
- Faça o programa mostrar também o maior número que a sequência atingiu. Você vai precisar de mais uma variável e de mais um `if`.
- Na tabela, troque `1..LAST + 1` por `1..LAST`. Qual linha some?

## O que você fez

Neste capítulo você:

- guardou números em variáveis e mudou o valor delas;
- escolheu o tipo de uma variável e viu o que acontece quando o número não cabe nele;
- tomou decisões com `if` e `else`, e repetiu com `while` e `for`;
- escreveu funções que recebem e devolvem valores;
- leu um número do teclado e escreveu números na tela;
- conheceu o trap, que para o programa em vez de deixá-lo seguir com um valor errado.

O Capítulo 4 retoma cada um desses itens: que tipos existem, o que pode e o que não pode mudar, como as funções trocam valores e todas as formas de decidir e de repetir.
