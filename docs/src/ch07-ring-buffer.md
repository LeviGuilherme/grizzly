# Uma fila circular

> **Onde estamos** · [Parte II: Memória e tipos](parte-2.md) · Capítulo 7 de 35 · prática
>
> **O projeto até aqui.** O aparelho lê uma linha inteira e separa as palavras de um comando ([Capítulo 5](ch05-palavras.md)). Na placa os bytes vão chegar um a um, e ele ainda não tem onde guardá-los.
>
> **Neste capítulo.** Você escreve o `ring-buffer.grz`, a fila circular em que os bytes de um comando vão esperar.
>
> **Depois.** O [Capítulo 8](ch08-structs.md) explica as structs e os métodos que aparecem aqui. No [Capítulo 13](ch13-modulos-pratica.md) a fila entra na pasta do aparelho, e no [Capítulo 17](ch17-generic-queue.md) ela é o ponto de partida da fila do protocolo.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. A *placa* é a placa de desenvolvimento em que ele vai rodar. Uma *porta serial* é a ligação por onde a placa e o computador trocam um byte de cada vez. O *protocolo* é a biblioteca com o código que os dois lados do projeto têm em comum. Uma *interrupção* é o aviso com que o chip para o programa, chama uma função dele e depois devolve o controle. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte II](parte-2.md).

O `probe` do Capítulo 5 lia uma linha inteira de cada vez, porque o teclado e o sistema operacional a entregavam pronta. Na placa não vai ser assim. Os comandos chegam pela porta serial, um byte por vez, na hora em que o outro lado quiser, e precisam esperar em algum lugar até o aparelho ter tempo de tratá-los.

Esse lugar é uma **fila circular**, conhecida em inglês como *ring buffer*, e nesta prática você vai construir a do aparelho. É uma das estruturas mais usadas em programas que conversam com o mundo de fora: bytes de uma porta serial, teclas apertadas e leituras de um sensor costumam esperar numa fila dessas.

Uma fila circular guarda um número fixo de valores e os devolve na ordem em que chegaram. Ela nunca pede memória nova: quando chega ao fim do seu array, volta a usar o começo.

Para construí-la você vai precisar de uma coisa que ainda não tem: um jeito de juntar, num tipo só, os dados que andam juntos. O Capítulo 8 explica esse assunto em detalhe.

Crie o arquivo `ring-buffer.grz` na sua pasta de práticas, ao lado do `probe.grz`. Por enquanto os dois são programas separados. No Capítulo 13 eles se juntam numa pasta só.

## Dados que andam juntos

Uma fila circular precisa de três informações:

- um array, onde os valores ficam guardados;
- a posição do valor mais antigo, que é o próximo a sair;
- quantos valores estão guardados agora.

Com o que você conhece até aqui, seriam três variáveis soltas, e a função que põe um valor na fila teria esta cara:

```c,grizzly
bool push(ref u8[8] data, ref usize head, ref usize count, u8 value) {
```

Funciona, mas é frágil. Toda chamada precisa levar as três variáveis, na ordem certa. Se o programa tiver duas filas, nada impede que alguém passe o array de uma com a posição da outra. As três variáveis são uma coisa só, e o programa deveria dizer isso.

## Uma struct

Uma `struct` cria um tipo novo, formado por outros tipos. Cada parte tem um nome e se chama **campo**.

```c,grizzly
import std.io;

void main() {
    Ring ring = {};
    io.println("{ring.count} de {}", ring.data.len());
}

struct Ring {
    u8[8] data;
    usize head;
    usize count;
}
```

```console
$ grizzly run ring-buffer.grz
0 de 8
```

A declaração `struct Ring` fica fora das funções, e o nome do tipo começa com maiúscula. A partir dela, `Ring` é um tipo como `u32` ou `bool`, e `Ring ring = {};` cria uma variável desse tipo. As chaves vazias põem zero em todos os campos, como já faziam com os arrays.

Um campo é alcançado com um ponto: `ring.count` é o campo `count` da variável `ring`.

## Colocando valores na fila

A função `push` põe um valor no fim da fila. Ela recebe a fila com `ref`, porque vai alterá-la:

```c,grizzly
import std.io;

void main() {
    Ring ring = {};
    push(&ring, 10);
    push(&ring, 20);

    io.println("{ring.count} de {}", ring.data.len());
}

struct Ring {
    u8[8] data;
    usize head;
    usize count;
}

bool push(ref Ring ring, u8 value) {
    if (ring.count == ring.data.len()) {
        return false;
    }
    usize tail = (ring.head + ring.count) % ring.data.len();
    ring.data[tail] = value;
    ring.count += 1;
    return true;
}
```

Olhe primeiro para a função. Se a fila está cheia, ela devolve `false` e não faz nada. Senão, calcula a posição livre, guarda o valor e devolve `true`.

A posição livre é `head + count`: o lugar do valor mais antigo, mais a quantidade de valores guardados. O `%` é o que faz a fila ser circular. Quando a conta passa do fim do array, o resto da divisão a traz de volta para o começo. Num array de 8 posições, a posição 9 vira a posição 1.

Agora rode o programa:

**Não compila**

```console
$ grizzly run ring-buffer.grz
error[E0210]: the result of `push` is not used
 --> ring-buffer.grz:5:5
  |
5 |     push(&ring, 10);
  |     ^^^^^^^^^^^^^^^ returns a `bool`
  help: write `_ = push(...)` to discard it on purpose

error[E0210]: the result of `push` is not used
 --> ring-buffer.grz:6:5
  |
6 |     push(&ring, 20);
  |     ^^^^^^^^^^^^^^^ returns a `bool`
  help: write `_ = push(...)` to discard it on purpose
```

São dois erros, um para cada chamada. O compilador relata de uma vez tudo o que encontra, para você não precisar consertar um erro para descobrir o próximo.

A função `push` devolve uma resposta, e a `main` não olhou para ela. Em Grizzly isso é um erro. Uma função que devolve `false` para avisar que não conseguiu está dizendo algo importante, e ignorar esse aviso sem querer é uma fonte clássica de defeitos em C.

Há duas saídas. Quando você realmente não precisa da resposta, diz isso com `_ =`:

```c,grizzly
    _ = push(&ring, 10);
```

Aqui a resposta interessa, e o melhor é usá-la. Troque a `main` por esta, que enche a fila até ela recusar:

```c,grizzly
void main() {
    Ring ring = {};

    u8 value = 10;
    while (push(&ring, value)) {
        value += 10;
    }

    io.println("{ring.count} de {}", ring.data.len());
}
```

```console
$ grizzly run ring-buffer.grz
8 de 8
```

Entraram oito valores, de 10 a 80. A nona chamada devolveu `false` e o laço terminou.

## Retirando valores

A função `pop` retira o valor mais antigo. Ela tem duas coisas a entregar: o valor retirado e a informação de que havia um valor para retirar. O valor sai por um parâmetro `ref`, e a função devolve um `bool`:

```c,grizzly
bool pop(ref Ring ring, ref u8 value) {
    if (ring.count == 0) {
        return false;
    }
    value = ring.data[ring.head];
    ring.head = (ring.head + 1) % ring.data.len();
    ring.count -= 1;
    return true;
}
```

Retirar não apaga nada. A função copia o valor, avança `head` para o seguinte e diminui a contagem. O byte antigo continua no array até que um `push` escreva por cima dele.

Acrescente à `main` um laço que esvazia a fila:

```c,grizzly
void main() {
    Ring ring = {};

    u8 value = 10;
    while (push(&ring, value)) {
        value += 10;
    }

    while (pop(&ring, &value)) {
        io.println("{value}");
    }
}
```

```console
$ grizzly run ring-buffer.grz
10
20
30
40
50
60
70
80
```

Os valores saem na ordem em que entraram. Repare na chamada `pop(&ring, &value)`: os dois `&` mostram que a função pode alterar tanto a fila quanto a variável `value`.

No Capítulo 10 você vai conhecer um jeito melhor de devolver "um valor, ou nada". Por enquanto, o `bool` com um parâmetro `ref` resolve.

## Métodos

As funções `push` e `pop` existem para trabalhar com uma `Ring`. Em Grizzly, o lugar de uma função assim é dentro da struct, depois dos campos. Mova as duas para lá:

```c,grizzly
struct Ring {
    u8[8] data;
    usize head;
    usize count;

    bool push(ref Ring ring, u8 value) {
        if (ring.count == ring.data.len()) {
            return false;
        }
        usize tail = (ring.head + ring.count) % ring.data.len();
        ring.data[tail] = value;
        ring.count += 1;
        return true;
    }

    bool pop(ref Ring ring, ref u8 value) {
        if (ring.count == 0) {
            return false;
        }
        value = ring.data[ring.head];
        ring.head = (ring.head + 1) % ring.data.len();
        ring.count -= 1;
        return true;
    }
}
```

O corpo das funções não mudou, só o lugar. Uma função escrita dentro da struct se chama **método**, e é chamada com um ponto depois do valor:

```c,grizzly
    while (ring.push(value)) {
        value += 10;
    }

    while (ring.pop(&value)) {
        io.println("{value}");
    }
```

Em `ring.push(value)`, a variável antes do ponto vira o primeiro argumento, e o `&` dela fica por conta do ponto. Os outros argumentos continuam como eram, e é por isso que `&value` permanece em `ring.pop(&value)`.

A struct agora diz num lugar só o que a fila guarda e o que se pode fazer com ela. A forma anterior, `push(&ring, value)`, deixa de valer: um método é sempre chamado com ponto.

## Olhando sem alterar

Nem todo método precisa mudar a fila. Um método que só mostra o conteúdo a recebe com `const ref`. Acrescente este dentro da struct:

```c,grizzly
    void show(const ref Ring ring) {
        io.print("[");
        for (i in 0..ring.count) {
            usize at = (ring.head + i) % ring.data.len();
            io.print(" {}", ring.data[at]);
        }
        io.println(" ] {ring.count} de {}", ring.data.len());
    }
```

O método percorre os valores do mais antigo ao mais novo, usando a mesma conta com `%` para dar a volta no array. A chamada é `ring.show()`.

Agora dá para ver a fila dando a volta. Encha a fila, retire três valores e coloque três novos:

```c,grizzly
void main() {
    Ring ring = {};

    u8 value = 10;
    while (ring.push(value)) {
        value += 10;
    }

    u8 taken = 0;
    for (i in 0..3) {
        _ = ring.pop(&taken);
    }
    ring.show();

    for (i in 0..3) {
        _ = ring.push(value);
        value += 10;
    }
    ring.show();

    for (b in ring.data) {
        io.print("{b} ");
    }
    io.println("");
}
```

```console
$ grizzly run ring-buffer.grz
[ 40 50 60 70 80 ] 5 de 8
[ 40 50 60 70 80 90 100 110 ] 8 de 8
90 100 110 40 50 60 70 80 
```

As duas primeiras linhas mostram a fila como quem a usa enxerga: os valores em ordem de chegada. A terceira mostra o array por dentro. Os valores 90, 100 e 110 foram parar nas três primeiras posições, que tinham ficado livres quando 10, 20 e 30 saíram. O campo `head` vale 3, e é a partir dali que a fila começa.

Quem usa `push`, `pop` e `show` não precisa saber nada disso. A struct e os seus métodos escondem a volta.

## Quando a fila enche

Para terminar, uma simulação do que vai acontecer na placa. A porta serial entrega três bytes por rodada, e o aparelho só consegue tratar dois. A fila absorve a diferença enquanto pode.

Este é o programa completo:

```c,grizzly
import std.io;

void main() {
    Ring ring = {};
    u8 byte = 1;
    u8 taken = 0;
    u32 lost = 0;

    u32 rounds = io.ask_u32("Quantas rodadas? ");
    for (round in 0..rounds) {
        for (i in 0..3) {
            if (!ring.push(byte)) {
                lost += 1;
            }
            byte = wrap(byte + 1);
        }
        for (i in 0..2) {
            _ = ring.pop(&taken);
        }
        ring.show();
    }

    io.println("{lost} bytes perdidos");
}

struct Ring {
    u8[8] data;
    usize head;
    usize count;

    bool push(ref Ring ring, u8 value) {
        if (ring.count == ring.data.len()) {
            return false;
        }
        usize tail = (ring.head + ring.count) % ring.data.len();
        ring.data[tail] = value;
        ring.count += 1;
        return true;
    }

    bool pop(ref Ring ring, ref u8 value) {
        if (ring.count == 0) {
            return false;
        }
        value = ring.data[ring.head];
        ring.head = (ring.head + 1) % ring.data.len();
        ring.count -= 1;
        return true;
    }

    void show(const ref Ring ring) {
        io.print("[");
        for (i in 0..ring.count) {
            usize at = (ring.head + i) % ring.data.len();
            io.print(" {}", ring.data[at]);
        }
        io.println(" ] {ring.count} de {}", ring.data.len());
    }
}
```

```console
$ grizzly run ring-buffer.grz
Quantas rodadas? 8
[ 3 ] 1 de 8
[ 5 6 ] 2 de 8
[ 7 8 9 ] 3 de 8
[ 9 10 11 12 ] 4 de 8
[ 11 12 13 14 15 ] 5 de 8
[ 13 14 15 16 17 18 ] 6 de 8
[ 15 16 17 18 19 20 ] 6 de 8
[ 17 18 19 20 22 23 ] 6 de 8
2 bytes perdidos
```

A fila cresce um valor por rodada até a sexta. Na sétima, ela tem seis valores e chegam três: dois entram e o terceiro, o byte 21, é recusado. Veja que o 21 não aparece na última linha. Daí em diante a fila perde um byte por rodada. Num aparelho, um byte perdido é um comando estragado, e por isso o Capítulo 30 vai tratar a chegada de cada byte na hora, com uma interrupção.

O programa soube disso porque olhou a resposta de `push`. Na chamada de `pop` a resposta foi dispensada de propósito, com `_ =`, porque a fila nunca está vazia naquele ponto.

O `wrap` em `byte = wrap(byte + 1)` faz a numeração dos bytes voltar a zero depois de 255, em vez de gerar um trap numa simulação longa.

## Para experimentar

- Mude o array para `u8[16]`. O que mais você precisou alterar no programa? Por quê?
- Escreva o método `bool peek(const ref Ring ring, ref u8 value)`, que entrega o valor mais antigo sem retirá-lo.
- Escreva o método `void clear(ref Ring ring)`, que esvazia a fila. Ele precisa mexer no array?
- Troque `ref Ring ring` por `const ref Ring ring` no método `push` e leia o que o compilador diz.
- Mude a fila para que, quando cheia, um `push` descarte o valor mais antigo em vez de recusar o novo. É assim que se guardam "as últimas oito leituras" de uma medida.

## O que você fez

Neste capítulo você:

- construiu a fila em que os bytes de um comando vão esperar;
- juntou três dados que andam juntos num tipo novo, com `struct`;
- criou uma variável desse tipo e alcançou os campos com ponto;
- escreveu funções que alteram a struct, com `ref`, e uma que só a lê, com `const ref`;
- moveu essas funções para dentro da struct e as chamou com ponto, como métodos;
- viu o compilador exigir que a resposta de uma função seja usada, ou dispensada com `_ =`.

O Capítulo 8 volta a cada um desses pontos com calma: as formas de criar uma struct, o que acontece quando ela é copiada, structs dentro de structs e como organizar os métodos de um tipo.
