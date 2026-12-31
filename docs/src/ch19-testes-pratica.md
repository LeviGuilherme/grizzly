# Testando a fila

> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 19 de 35 · prática
>
> **O projeto até aqui.** O protocolo tem a primeira parte pronta, a fila do [Capítulo 17](ch17-generic-queue.md). Ela compila, e ninguém conferiu ainda se devolve os valores na ordem certa.
>
> **Neste capítulo.** Você escreve os testes da fila, no mesmo arquivo dela, e vê dois deles pegarem defeitos.
>
> **Depois.** O [Capítulo 20](ch20-testes.md) explica os testes por inteiro. A fila e os testes seguem juntos para a biblioteca publicada no [Capítulo 33](ch33-biblioteca.md).
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. O *protocolo* é a biblioteca `wire`, com o código que o aparelho e o condutor têm em comum. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte III](parte-3.md).

A fila do `wire`, do Capítulo 17, compila, e isso já quer dizer muito: nenhuma posição fora do array, nenhum tipo trocado, nenhum erro ignorado. Não quer dizer que ela esteja certa. O compilador não sabe que uma fila deve devolver os elementos na ordem em que entraram. Se `pop` devolvesse sempre o último, o programa compilaria do mesmo jeito. E um defeito desses estragaria os comandos nos dois lados do sistema, porque o aparelho e o condutor usam a mesma fila.

O que o compilador não sabe, você confere com **testes**: pequenos trechos de código que usam a fila e verificam o resultado. Nesta prática você vai escrever os testes dela e ver um deles pegar um defeito. O Capítulo 20 explica o assunto em detalhe.

## O primeiro teste

Um teste é uma função marcada com o atributo `@test`. Abra `queue.grz` e acrescente no fim do arquivo:

```c,grizzly
@test
void starts_empty() {
    Queue<u8, 4> queue = {};
    assert(queue.len() == 0);
    assert(queue.pop() is none);
}
```

O teste cria uma fila e faz duas afirmações sobre ela, com `assert`. Uma afirmação recebe uma condição. Se a condição é verdadeira, nada acontece. Se é falsa, o teste falha naquele ponto.

Os testes não são rodados com `grizzly run`. Eles têm um comando próprio:

```console
$ grizzly test wire
running 1 test
  queue.starts_empty ... ok
1 passed, 0 failed
```

O comando procura as funções `@test` de todos os módulos do pacote, roda cada uma e mostra o resultado. Uma função `@test` não tem parâmetros, não é chamada por ninguém e não entra no programa: `grizzly build` e `grizzly run` a ignoram.

O teste foi escrito no próprio módulo da fila. É o costume, por dois motivos. O teste fica ao lado do código que confere, e é atualizado junto com ele. E, estando dentro do módulo, ele enxerga o que é privado.

## A ordem dos elementos

Agora a propriedade que define uma fila:

```c,grizzly
@test
void!Error keeps_the_order() {
    Queue<u8, 4> queue = {};
    try queue.push(1);
    try queue.push(2);
    try queue.push(3);
    assert(queue.pop() is some 1);
    assert(queue.pop() is some 2);
    assert(queue.pop() is some 3);
    assert(queue.pop() is none);
}
```

Há duas novidades. A primeira é o tipo do teste, `void!Error`. Um teste pode devolver um erro, e com isso pode usar `try`. Se um dos `push` falhar, o erro sai do teste e o teste falha, sem que você precise tratar cada chamada.

A segunda é o padrão `some 1`. Você conhece `is some value`, que dá um nome ao valor. No lugar do nome pode ir um valor fixo, e o padrão passa a exigir aquele valor. `queue.pop() is some 1` é verdadeiro quando `pop` devolveu um valor e esse valor é 1.

## A fila cheia

Um bom teste confere também o caminho em que as coisas dão errado:

```c,grizzly
@test
void!Error refuses_when_full() {
    Queue<u8, 2> queue = {};
    try queue.push(1);
    try queue.push(2);
    assert(queue.push(3) is err Error.Full);
    assert(queue.len() == 2);
}
```

O terceiro `push` precisa falhar, e com o erro certo. A última linha confere que a tentativa recusada não estragou nada: a fila continua com dois elementos.

Como a capacidade é um parâmetro, o teste usa uma fila de 2 lugares. Testar o limite de uma fila de 64 daria o mesmo resultado com muito mais linhas.

## A volta no array

A parte delicada de uma fila circular é a volta: o momento em que a posição passa do fim do array e recomeça do zero. Um teste que só enche e esvazia a fila uma vez nunca passa por ali.

```c,grizzly
@test
void!Error wraps_around() {
    Queue<u8, 3> queue = {};
    for (round in 0..10) {
        try queue.push(1);
        try queue.push(2);
        assert(queue.pop() is some 1);
        assert(queue.pop() is some 2);
    }
    assert(queue.len() == 0);
}
```

Dez rodadas de dois elementos numa fila de três lugares fazem a posição dar a volta várias vezes.

## Um teste que falha

O último teste é para `contains`:

```c,grizzly
@test
void!Error finds_only_what_is_inside() {
    Queue<u8, 4> queue = {};
    assert(!queue.contains(0));
    try queue.push(7);
    assert(queue.contains(7));
    _ = queue.pop();
    assert(!queue.contains(7));
}
```

```console
$ grizzly test wire
running 5 tests
  queue.starts_empty ... ok
  queue.keeps_the_order ... ok
  queue.refuses_when_full ... ok
  queue.wraps_around ... ok
  queue.finds_only_what_is_inside ... ok
5 passed, 0 failed
```

Todos passam. Para ver o que acontece quando um defeito aparece, ponha um na função `contains`. Troque o limite do laço, de `queue.count` para `N`:

```c,grizzly
    for (i in 0..N) {
```

A mudança parece inofensiva, e o programa compila. É um defeito fácil de cometer: em vez de olhar só os elementos que estão na fila, a função olha o array inteiro, inclusive as posições vazias.

```console
$ grizzly test wire
running 5 tests
  queue.starts_empty ... ok
  queue.keeps_the_order ... ok
  queue.refuses_when_full ... ok
  queue.wraps_around ... ok
  queue.finds_only_what_is_inside ... FAILED
    assert failed at queue.grz:82: !queue.contains(0)
4 passed, 1 failed
```

O teste falhou na primeira afirmação. Uma fila vazia disse que contém o zero, porque as posições vazias do array valem zero. A mensagem traz o arquivo, a linha e a condição que não se cumpriu.

Repare também no que não aconteceu. A falha de um teste não interrompeu os outros: cada teste roda isolado, e o resumo final conta todos.

Desfaça a mudança e rode de novo, para ver os cinco passarem.

## Quando um teste para num trap

Um defeito pode provocar um trap em vez de uma afirmação falsa. Em `pop`, tire o `% N` da linha que avança a posição:

```c,grizzly
        queue.head = queue.head + 1;
```

```console
$ grizzly test wire
running 5 tests
  queue.starts_empty ... ok
  queue.keeps_the_order ... ok
  queue.refuses_when_full ... ok
  queue.wraps_around ... FAILED
    trap: bounds at queue.grz:23
  queue.finds_only_what_is_inside ... ok
4 passed, 1 failed
```

Sem a volta, a posição passou do fim do array, e a verificação de limites parou o teste. Em C, o mesmo defeito leria e escreveria na memória vizinha, e o teste talvez passasse.

Só o teste da volta pegou o defeito. Os outros nunca chegam ao fim do array. É por isso que ele foi escrito: um defeito que nenhum teste exercita passa por todos eles. Desfaça a mudança.

## Uma fila de outro tipo

Os testes até aqui usaram bytes. A fila é genérica, e vale conferir um tipo que não seja um número:

```c,grizzly
struct Point {
    i16 x;
    i16 y;
}

@test
void!Error holds_structs() {
    Queue<Point, 2> queue = {};
    Point a = { .x = 1, .y = 2 };
    Point b = { .x = -3, .y = 4 };
    try queue.push(a);
    try queue.push(b);
    assert(queue.contains(b));
    assert(queue.pop() is some first && first == a);
}
```

A struct `Point` existe só para o teste. Como ela não é `pub` e só é usada por uma função `@test`, também não entra no programa.

A última linha combina o padrão com uma comparação: se `pop` devolveu um valor, ele ganha o nome `first`, e esse nome já pode ser usado do outro lado do `&&`.

## Rodar só alguns

Com muitos testes, você nem sempre quer rodar todos. Um texto depois do nome do pacote escolhe os testes cujo nome o contém:

```console
$ grizzly test wire wraps
running 1 test
  queue.wraps_around ... ok
1 passed, 0 failed
```

## Para experimentar

- Em `push`, troque `queue.count == N` por `queue.count > N`. Quais testes falham, e com que mensagem?
- Escreva um teste para a função `peek` que você fez no Capítulo 17.
- Escreva um teste que enche a fila, esvazia e enche de novo, conferindo a ordem na segunda vez.
- Escreva um teste com uma `Queue<str, 2>`, guardando textos literais.
- Faça um teste devolver um erro de propósito, com `return Error.Full;`. Como o resultado aparece?
- Dentro de um teste, leia o campo privado `queue.head` depois de três `push` e três `pop` numa fila de 4. Que valor ele deve ter?

## O que você fez

Neste capítulo você:

- escreveu funções `@test`, no mesmo módulo do código que elas conferem;
- usou `assert` para afirmar o que deve ser verdade;
- rodou os testes com `grizzly test`, todos ou só alguns;
- escreveu testes que devolvem erro, para usar `try`;
- testou o caminho de erro e o caso delicado, além do caso comum;
- viu um teste falhar numa afirmação e outro parar num trap, sem interromper os demais.

O Capítulo 20 trata de testes por inteiro: o que vale a pena testar, como organizar os testes de um pacote, como testar um programa pelo lado de fora e o que os testes ganham das garantias da linguagem.
