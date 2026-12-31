# Um visualizador de bytes

> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 21 de 35 · prática
>
> **O projeto até aqui.** O protocolo tem a fila, com os testes dela ([Capítulo 19](ch19-testes-pratica.md)). Do condutor existem dois estudos, o leitor de configuração ([Capítulo 11](ch11-config-reader.md)) e o registro de ferramentas ([Capítulo 15](ch15-registry.md)).
>
> **Neste capítulo.** Você escreve o `hex-dump.grz`, que mostra os bytes exatos de um arquivo. É a primeira ferramenta do condutor: serve para descobrir por que um comando que parece certo não é entendido.
>
> **Depois.** O [Capítulo 22](ch22-closures-iteradores.md) explica as closures e os iteradores que aparecem aqui. No [Capítulo 27](ch27-counter-server.md) o condutor oferece esta ferramenta ao modelo de linguagem.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. O *protocolo* é a biblioteca `wire`, com o código que o aparelho e o condutor têm em comum. Uma *closure* é uma função sem nome, escrita no lugar em que é usada, e um *iterador* é um valor que entrega outros, um de cada vez. Um número *hexadecimal* é escrito em base 16, com os algarismos de `0` a `9` e as letras de `a` a `f`. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte III](parte-3.md).

Todo arquivo é uma fila de bytes. Um editor de texto mostra esses bytes como letras, e esconde o que não é letra. Quando o que interessa é o conteúdo exato, como num arquivo binário, num pacote de rede ou num texto que "parece certo" e não funciona, a ferramenta é um **hex dump**: uma listagem que mostra cada byte como um número, dezesseis por linha.

É a ferramenta de quem depura um protocolo. Quando o aparelho não entende um comando que parece correto, a resposta costuma estar num byte que o terminal não mostra: um espaço a mais, uma quebra de linha de outro sistema, uma letra acentuada que ocupa dois bytes.

Nesta prática você vai escrever o `hex-dump`, que mais adiante vira uma das ferramentas que o condutor oferece. Pelo caminho aparecem três novidades: um tipo que entrega valores um de cada vez, chamado **iterador**, uma função passada como argumento para outra, e uma função escrita no próprio lugar em que é usada, chamada **closure**. O Capítulo 22 explica as três em detalhe.

Crie o arquivo `hex-dump.grz` na sua pasta de práticas. Na mesma pasta, crie com o seu editor um arquivo `sample.txt` com estas duas linhas, para ter o que mostrar:

```text
Olá, mundo!
0123456789 abcdef
```

## Lendo o arquivo

O programa recebe o nome do arquivo na linha de comando. Para isso, a `main` declara um parâmetro, um slice de textos com o que foi digitado depois do nome do programa. A `main` só lê esses textos, e por isso o slice é `const`, como no Capítulo 6:

```c,grizzly
import std.fs;
import std.io;

void!fs.Error main(const str[] args) {
    if (args.len() != 1) {
        io.println("uso: hex-dump <arquivo>");
        return;
    }
    fs.File file = try fs.open(args[0]);
    u8[4096] block = {};
    usize offset = 0;

    while (true) {
        usize n = try file.read(&block);
        if (n == 0) {
            break;
        }
        offset += n;
    }

    io.println("{offset} bytes");
}
```

```console
$ grizzly run hex-dump.grz sample.txt
31 bytes
```

O que vem depois do nome do arquivo `.grz` é entregue ao programa. Aqui `args` tem um elemento, `"sample.txt"`. O nome do próprio programa não faz parte da lista: `args[0]` é o primeiro argumento. Sem argumentos, `args` é vazio. Cada um é um `str`, e vive até o fim do programa.

Só esta forma de parâmetro existe para a `main`, e ela pode ou não devolver um erro. Uma opção que começa com `-` seria lida pelo comando `grizzly`, e para que chegue ao programa escreva `--` antes dela, como no Capítulo 34. O executável feito por `grizzly build` recebe tudo o que vier depois do seu nome:

```console
$ grizzly build hex-dump.grz
$ ./hex-dump sample.txt
31 bytes
```

Um `str` é sempre texto, e o sistema permite argumentos que não são. Quando um deles não é texto válido, o programa nem começa: escreve a posição do argumento na saída de erros e termina com o código 1.

O método `read` enche o array com os próximos bytes do arquivo e devolve quantos leu. Quando devolve zero, o arquivo acabou. Um arquivo grande é lido em vários blocos de 4096 bytes, e o programa nunca precisa de mais memória do que isso.

A leitura pode falhar, e `read` devolve um `usize!fs.Error`. A `main` passa o erro adiante com `try`, como no Capítulo 12. Experimente um nome que não existe:

```console
$ grizzly run hex-dump.grz nada.txt
error: fs.Error.NotFound
```

O arquivo tem 31 bytes, e as duas linhas somam 28 letras e espaços. Os outros três são o que o dump vai revelar.

## Uma linha da listagem

Cada linha da listagem mostra a posição do primeiro byte, até dezesseis bytes em hexadecimal, e os mesmos bytes como letras:

```c,grizzly
bool printable(u8 b) {
    return b >= 32 && b < 127;
}

void print_row(usize offset, const u8[] row) {
    io.print("{offset:08x} ");
    for (b in row) {
        io.print(" {b:02x}");
    }
    for (i in row.len()..16) {
        io.print("   ");
    }
    io.print("  |");
    for (b in row) {
        if (printable(b)) {
            io.print("{b:c}");
        } else {
            io.print(".");
        }
    }
    io.println("|");
}
```

Há uma novidade no texto formatado. Dentro das chaves, depois do nome, dois-pontos abrem o **formato**:

| Escrita | Resultado |
| --- | --- |
| `{b:x}` | O número em hexadecimal |
| `{b:02x}` | Em hexadecimal, com pelo menos 2 casas, completadas com zeros |
| `{offset:08x}` | O mesmo, com 8 casas |
| `{b:c}` | O byte como uma letra |

O `x` serve a qualquer inteiro sem sinal, e o número de casas vai de 1 a 64. O `c` serve a um `u8`. De 128 para cima um byte sozinho não é letra nenhuma, e no lugar dele sai o sinal `�`, porque o que se escreve num texto formatado é sempre texto. As chaves vazias aceitam as mesmas escritas, como em `{:02x}`.

O segundo `for` completa com espaços uma linha que tenha menos de dezesseis bytes, para a coluna das letras ficar alinhada. A faixa `row.len()..16` é vazia quando a linha está cheia.

A função `printable` decide o que aparece na coluna das letras. Os bytes de 32 a 126 são as letras, os algarismos e os sinais do teclado. Os demais viram um ponto.

## Dezesseis de cada vez

Falta cortar cada bloco lido em linhas de dezesseis bytes. Com o que você já sabe, é um laço com duas posições:

```c,grizzly
        const u8[] data = block[0..n];
        usize start = 0;
        while (start < data.len()) {
            usize end = start + 16;
            if (end > data.len()) {
                end = data.len();
            }
            print_row(offset, data[start..end]);
            offset += end - start;
            start = end;
        }
```

Ponha esse trecho no lugar de `offset += n;` e rode:

```console
$ grizzly run hex-dump.grz sample.txt
00000000  4f 6c c3 a1 2c 20 6d 75 6e 64 6f 21 0a 30 31 32  |Ol.., mundo!.012|
00000010  33 34 35 36 37 38 39 20 61 62 63 64 65 66 0a     |3456789 abcdef.|
31 bytes
```

Funciona, e mostra os três bytes que faltavam na conta. O `á` ocupa dois, `c3` e `a1`, porque o texto está em UTF-8. E cada linha termina com um `0a`, a quebra de linha. Nenhum dos três é uma letra do teclado, e por isso aparecem como pontos.

Agora olhe o laço. Das nove linhas, só duas dizem o que o programa quer fazer: mostrar a linha e avançar a posição. As outras sete tratam de cortar um slice em pedaços, com o cuidado de não passar do fim. É um trecho que se escreve muitas vezes e no qual se erra uma conta com facilidade.

## Um iterador

A saída é separar as duas coisas. O trabalho de cortar vai para um tipo que sabe entregar o próximo pedaço:

```c,grizzly
struct Chunks : Iterator<const u8[]> {
    const u8[] rest;
    usize size;

    Chunks over(const u8[] bytes, usize size) {
        return { .rest = bytes, .size = size };
    }

    const u8[]? next(ref Self it) {
        if (it.rest.len() == 0) {
            return none;
        }
        usize n = it.size;
        if (n > it.rest.len()) {
            n = it.rest.len();
        }
        const u8[] row = it.rest[0..n];
        it.rest = it.rest[n..it.rest.len()];
        return row;
    }
}
```

A struct guarda o que ainda falta entregar, em `rest`, e o tamanho dos pedaços. Cada chamada a `next` devolve o começo de `rest` e fica com o resto. Quando não sobra nada, devolve `none`.

A função `over` não recebe uma `Chunks`, e por isso é chamada no tipo, como você viu no Capítulo 8: `Chunks.over(data, 16)` cria o valor.

A primeira linha declara que `Chunks` satisfaz a interface `Iterator<const u8[]>`, que vem com a linguagem. Ela pede um método só, `next`, que devolve um opcional. Um tipo que a satisfaz é um **iterador** de slices de bytes, e pode ser usado num `for`:

```c,grizzly
        const u8[] data = block[0..n];
        for (row in Chunks.over(data, 16)) {
            print_row(offset, row);
            offset += row.len();
        }
```

O `for` chama `next` a cada volta e termina quando recebe `none`. A saída do programa é a mesma. O laço voltou a ter só as duas linhas que interessam, e a conta delicada mora num lugar só, com nome, que pode ser testado sozinho e usado em outros programas.

Os arrays, os slices, as listas e as faixas, que você percorre com `for` desde o Capítulo 3, funcionam do mesmo jeito por dentro.

## Uma função como argumento

Para terminar, o programa vai dizer quantos bytes do arquivo são texto. É uma contagem com uma condição, e a condição já existe: é a função `printable`. Escreva uma função que conta os bytes aprovados por outra função:

```c,grizzly
usize count(const u8[] bytes, bool fn(u8) test) {
    usize total = 0;
    for (b in bytes) {
        if (test(b)) {
            total += 1;
        }
    }
    return total;
}
```

O parâmetro `test` tem um tipo novo. `bool fn(u8)` é o tipo de uma função que recebe um `u8` e devolve um `bool`. Dentro de `count`, `test` é chamada como qualquer função.

Na chamada, o argumento é o nome de uma função com esse formato, sem parênteses:

```c,grizzly
        text += count(data, printable);
```

A mesma `count` serve para qualquer pergunta que se faça a um byte. Só muda a função entregue.

## Uma closure

Conte também as quebras de linha. Seria preciso escrever mais uma função com nome, `is_newline`, usada num lugar só. Para esses casos existe a **closure**, uma função sem nome escrita no lugar do argumento:

```c,grizzly
        lines += count(data, b => b == 10);
```

Antes da seta vem o parâmetro, e depois dela, a expressão que dá o resultado. Os tipos não são escritos: `count` espera um `bool fn(u8)`, e daí o compilador sabe que `b` é um `u8` e que o resultado é um `bool`.

Uma closure faz uma coisa que uma função comum não faz. Ela enxerga as variáveis do lugar em que foi escrita:

```c,grizzly
    u8 newline = '\n';
```

```c,grizzly
        lines += count(data, b => b == newline);
```

A closure usa `newline`, uma variável da `main`, e `count` nem fica sabendo. Diz-se que a closure **captura** a variável.

O tipo esperado é conferido, como tudo. Uma closure que devolve outra coisa não serve:

**Não compila**

```c,grizzly
        lines += count(data, b => b + 1);
```

```console
error[E0205]: this closure gives a `u8`, and a `bool` is expected
 --> hex-dump.grz:82:30
   |
82 |         lines += count(data, b => b + 1);
   |                              ^^^^^^^^^^ its value is a `u8`
```

## O programa completo

```c,grizzly
import std.fs;
import std.io;

void!fs.Error main(const str[] args) {
    if (args.len() != 1) {
        io.println("uso: hex-dump <arquivo>");
        return;
    }
    fs.File file = try fs.open(args[0]);
    u8[4096] block = {};
    usize offset = 0;
    usize text = 0;
    usize lines = 0;
    u8 newline = '\n';

    while (true) {
        usize n = try file.read(&block);
        if (n == 0) {
            break;
        }
        const u8[] data = block[0..n];
        for (row in Chunks.over(data, 16)) {
            print_row(offset, row);
            offset += row.len();
        }
        text += count(data, printable);
        lines += count(data, b => b == newline);
    }

    io.println("{offset} bytes, {text} de texto, {lines} quebras de linha");
}

struct Chunks : Iterator<const u8[]> {
    const u8[] rest;
    usize size;

    Chunks over(const u8[] bytes, usize size) {
        return { .rest = bytes, .size = size };
    }

    const u8[]? next(ref Self it) {
        if (it.rest.len() == 0) {
            return none;
        }
        usize n = it.size;
        if (n > it.rest.len()) {
            n = it.rest.len();
        }
        const u8[] row = it.rest[0..n];
        it.rest = it.rest[n..it.rest.len()];
        return row;
    }
}

void print_row(usize offset, const u8[] row) {
    io.print("{offset:08x} ");
    for (b in row) {
        io.print(" {b:02x}");
    }
    for (i in row.len()..16) {
        io.print("   ");
    }
    io.print("  |");
    for (b in row) {
        if (printable(b)) {
            io.print("{b:c}");
        } else {
            io.print(".");
        }
    }
    io.println("|");
}

bool printable(u8 b) {
    return b >= 32 && b < 127;
}

usize count(const u8[] bytes, bool fn(u8) test) {
    usize total = 0;
    for (b in bytes) {
        if (test(b)) {
            total += 1;
        }
    }
    return total;
}
```

```console
$ grizzly run hex-dump.grz sample.txt
00000000  4f 6c c3 a1 2c 20 6d 75 6e 64 6f 21 0a 30 31 32  |Ol.., mundo!.012|
00000010  33 34 35 36 37 38 39 20 61 62 63 64 65 66 0a     |3456789 abcdef.|
31 bytes, 27 de texto, 2 quebras de linha
```

## Para experimentar

- Rode o programa sobre o próprio `hex-dump.grz`, e sobre uma imagem ou um executável.
- Troque o 16 por 8 em `Chunks.over` e em `print_row`. Em quantos lugares o número aparece? Transforme-o numa constante.
- Escreva um teste para `Chunks` com um slice de 5 bytes e pedaços de 2. Quantos pedaços saem, e de que tamanho?
- Conte os bytes acima de 127 com uma closure. Para o `sample.txt`, quantos são?
- Escreva `bool any(const u8[] bytes, bool fn(u8) test)`, que diz se algum byte passa no teste e para no primeiro que passar.
- Dentro do `for` das linhas, tente chamar `file.read(&block)` de novo. O que o compilador diz, e por quê?

## O que você fez

Neste capítulo você:

- escreveu a ferramenta que mostra os bytes exatos de um arquivo;
- recebeu argumentos da linha de comando, na `main`;
- leu um arquivo em blocos, com um buffer de tamanho fixo;
- escolheu o formato dos números no texto, como em `{b:02x}`;
- escreveu um iterador, um tipo com um método `next`, e o percorreu com `for`;
- passou uma função como argumento, com o tipo `bool fn(u8)`;
- escreveu uma closure, e a viu capturar uma variável.

O Capítulo 22 explica como as closures capturam e quanto tempo podem viver, o que mais um iterador sabe fazer, e por que nada disso custa mais do que o laço escrito à mão.
