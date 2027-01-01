# Uma fila para qualquer tipo

> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 17 de 35 · prática
>
> **O projeto até aqui.** O aparelho entende comandos no computador e está dividido em módulos ([Capítulo 13](ch13-modulos-pratica.md)). A fila dele guarda só bytes, e exatamente oito ([Capítulo 7](ch07-ring-buffer.md)). O protocolo ainda não existe.
>
> **Neste capítulo.** Você começa o protocolo, a pasta `wire`, com uma fila escrita uma vez para qualquer tipo e qualquer capacidade. O aparelho e o condutor precisam de filas diferentes, e as duas saem deste código, que segue até o fim do livro.
>
> **Depois.** O [Capítulo 18](ch18-generics.md) explica as regras. O [Capítulo 19](ch19-testes-pratica.md) testa a fila, e o [Capítulo 33](ch33-biblioteca.md) a publica como biblioteca.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. O *protocolo* é a biblioteca `wire`, com o código que o aparelho e o condutor têm em comum. Um *generic* é um tipo ou uma função escritos uma vez para muitos tipos, e um *parâmetro de tipo* é o nome, como `T`, que fica no lugar do tipo escolhido no uso. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte III](parte-3.md).

A fila circular do Capítulo 7 guardava bytes, e exatamente oito. O sistema precisa de mais do que isso. O aparelho enfileira os bytes que chegam e as medidas que faz. O condutor enfileira os comandos que ainda vai mandar. Cada fila tem o seu tipo e o seu tamanho. Copiar a struct e as funções para cada caso funciona, e deixa o mesmo defeito para ser corrigido em cinco lugares.

A `List` do Capítulo 15 mostrou que há outro caminho: `List<Entry, 32>` e `List<u32, 8>` são o mesmo código, escrito uma vez. Nesta prática você vai fazer o mesmo com a fila. O resultado é o primeiro módulo do `wire`, o protocolo que o aparelho e o condutor têm em comum. É um módulo que você vai testar no Capítulo 19 e publicar como biblioteca no Capítulo 33. O Capítulo 18 explica as regras em detalhe.

## O ponto de partida

Crie a pasta `wire`, com um `main.grz` vazio por enquanto e um módulo `queue.grz`. Comece pela fila do Capítulo 7, com três melhorias que os capítulos seguintes ensinaram: `push` devolve um erro, `pop` devolve um opcional, e os campos da struct são privados, para que só o módulo mexa neles.

```c,grizzly
pub enum Error {
    Full,
}

pub struct Queue : Zero {
    u8[8] data;
    usize head;
    usize count;

    pub void!Error push(ref Self queue, u8 value) {
        if (queue.count == 8) {
            return Error.Full;
        }
        usize tail = (queue.head + queue.count) % 8;
        queue.data[tail] = value;
        queue.count += 1;
    }

    pub u8? pop(ref Self queue) {
        if (queue.count == 0) {
            return none;
        }
        u8 value = queue.data[queue.head];
        queue.head = (queue.head + 1) % 8;
        queue.count -= 1;
        return value;
    }
}
```

A struct tem `pub`, e os campos não, como você viu no Capítulo 14. O nome `Queue` fica visível para os outros módulos e os campos ficam escondidos: de fora, ninguém lê nem altera `data`, `head` ou `count`, e a fila só muda por `push` e `pop`. É o que impede outro módulo de escrever `queue.count = 99` e quebrar a fila. Nos métodos, `Self` é o nome da própria struct, como no Capítulo 8. O `: Zero` depois do nome é a promessa do Capítulo 14: uma fila zerada é uma fila vazia, e por isso outros módulos podem criá-la com `{}`.

Leia o código procurando o que depende de os elementos serem bytes. São só três lugares: o tipo do array, o parâmetro `value` de `push` e o que `pop` devolve. Nenhuma conta, nenhuma comparação. A lógica da fila não quer saber o que está guardando.

## Um tipo no lugar de um nome

Para dizer isso ao compilador, troque `u8` por um nome que representa "algum tipo", e declare esse nome entre `<` e `>`:

```c,grizzly
pub struct Queue<T> : Zero {
    T[8] data;
    usize head;
    usize count;
}
```

`T` é um **parâmetro de tipo**. A struct deixou de ser um tipo e passou a ser um molde: `Queue<u8>` é uma fila de bytes, `Queue<u32>` é uma fila de números, e cada uma é um tipo diferente.

O parâmetro vale para tudo o que está entre as chaves da struct, e isso inclui os métodos. Troque `u8` por `T` neles também:

```c,grizzly
    pub void!Error push(ref Self queue, T value) {
        if (queue.count == 8) {
            return Error.Full;
        }
        usize tail = (queue.head + queue.count) % 8;
        queue.data[tail] = value;
        queue.count += 1;
    }

    pub T? pop(ref Self queue) {
        if (queue.count == 0) {
            return none;
        }
        T value = take(queue.data[queue.head]);
        queue.head = (queue.head + 1) % 8;
        queue.count -= 1;
        return value;
    }
```

Leia a primeira linha de `push` assim: para qualquer tipo `T`, `push` recebe uma fila de `T` e um valor do tipo `T`. O corpo não mudou. O `Self` passou a significar `Queue<T>`, sem que você precisasse escrever isso.

Em `pop` mudou uma palavra. Com bytes, ler uma posição do array era copiar. Um `T` pode ser um tipo que não se copia, como um arquivo aberto, e por isso o valor é retirado com `take`, que entrega o valor e deixa a posição zerada. O Capítulo 18 explica.

## A capacidade também

O número 8 aparece quatro vezes no módulo, e uma fila de leituras pode precisar de 64 lugares. Um parâmetro também pode ser um valor, desde que conhecido na compilação. Ele é declarado com o seu tipo:

```c,grizzly
pub struct Queue<T, usize N> : Zero {
    T[N] data;
    usize head;
    usize count;
}
```

`Queue<u8, 4>` é uma fila de até 4 bytes, e `Queue<u8, 64>`, de até 64.

Troque também o 8 por `N` dentro dos métodos. O módulo fica assim:

```c,grizzly
pub struct Queue<T, usize N> : Zero {
    T[N] data;
    usize head;
    usize count;

    pub void!Error push(ref Self queue, T value) {
        if (queue.count == N) {
            return Error.Full;
        }
        usize tail = (queue.head + queue.count) % N;
        queue.data[tail] = value;
        queue.count += 1;
    }

    pub T? pop(ref Self queue) {
        if (queue.count == 0) {
            return none;
        }
        T value = take(queue.data[queue.head]);
        queue.head = (queue.head + 1) % N;
        queue.count -= 1;
        return value;
    }
}
```

Dentro dos métodos, `N` é usado como uma constante. Os parâmetros são escritos uma vez, na primeira linha, e valem para tudo o que está entre as chaves: os campos, os métodos e o `Self`, que aqui é `Queue<T, N>`. É assim que a `List<T, N>` da biblioteca padrão é declarada.

## Usando a fila

Em `main.grz`:

```c,grizzly
import std.io;
import queue: Queue;

void main() {
    Queue<u8, 4> bytes = {};
    u8 next = 1;
    for (i in 0..6) {
        try bytes.push(next) else {
            io.println("fila cheia, {next} ficou de fora");
        }
        next += 1;
    }
    while (bytes.pop() is some value) {
        io.println("{value}");
    }
}
```

```console
$ grizzly run wire
fila cheia, 5 ficou de fora
fila cheia, 6 ficou de fora
1
2
3
4
```

Duas coisas merecem atenção.

Os campos da fila são privados, e mesmo assim ela nasce com `{}`, o valor zerado. É o `: Zero` da declaração que permite isso. Uma fila zerada é uma fila vazia, e o módulo foi escrito para que isso seja verdade.

Em `bytes.push(next)` não há nada a dizer sobre tipos. `bytes` é uma `Queue<u8, 4>`, e portanto, dentro de `push`, `T` é `u8` e `N` é 4. E isso é conferido. Guardar outra coisa numa fila de bytes não compila:

**Não compila**

```c,grizzly
    bytes.push("texto");
```

```console
error[E0205]: `push` expects a `u8` here, and this is a `str`
 --> main.grz:7:16
  |
7 |     bytes.push("texto");
  |                ^^^^^^^ this is a `str`
  note: `T` is `u8` because `bytes` is a `Queue<u8, 4>`
```

## Uma fila de structs

O mesmo módulo serve para um tipo seu, sem mudar uma linha de `queue.grz`:

```c,grizzly
struct Reading {
    u16 sensor;
    i16 value;
}
```

```c,grizzly
    Queue<Reading, 8> readings = {};
    Reading first = { .sensor = 2, .value = -40 };
    try readings.push(first) else { return; }
```

Acrescente, dentro da struct, um método que diz quantos elementos há, já que o campo `count` é privado:

```c,grizzly
    pub usize len(const ref Self queue) {
        return queue.count;
    }
```

## O que se pode fazer com um `T`

Agora um método que diz se um valor está na fila. Acrescente-o depois de `len`:

**Não compila**

```c,grizzly
    pub bool contains(const ref Self queue, T value) {
        for (i in 0..queue.count) {
            usize at = (queue.head + i) % N;
            if (queue.data[at] == value) {
                return true;
            }
        }
        return false;
    }
```

```console
error[E0701]: `==` is used on a `T`, and not every type can be compared
 --> queue.grz:36:32
   |
36 |             if (queue.data[at] == value) {
   |                                ^^ `T` may not have `==`
  help: add `where T: Eq` to accept only types that can be compared
```

O compilador recusou o método antes de alguém chamá-lo. `push` e `pop` só guardam e devolvem valores, e isso todo tipo permite. `contains` compara, e nem todo tipo tem comparação. Um arquivo aberto, por exemplo, não tem.

Dentro de um molde, só se pode fazer com um `T` o que a declaração promete. Para comparar, o método precisa exigir essa capacidade, com `where`:

```c,grizzly
    pub bool contains(const ref Self queue, T value) where T: Eq {
```

A fila continua servindo para qualquer tipo. Só este método pede mais, e ele só existe nas filas cujo `T` pode ser comparado. Numa fila de arquivos abertos, `push` e `pop` funcionam, e chamar `contains` é um erro de compilação.

`T: Eq` lê-se "qualquer tipo `T` que possa ser comparado com `==`". `Eq` é uma **interface**, o nome de uma capacidade que um tipo pode ter. Os números, `bool`, os textos e os enums a têm. Uma struct a tem quando todos os campos a têm, pela regra do Capítulo 8. Por isso a `Reading` serve, sem que você tenha escrito nada a mais.

Essa verificação na definição é uma diferença importante para quem vem dos templates do C++, em que o erro só aparece quando alguém usa o molde com um tipo que não serve, numa mensagem que atravessa o código da biblioteca. Aqui o módulo é conferido uma vez, sozinho, e quem o usa recebe erros sobre o próprio código.

## O programa completo

O módulo `queue.grz`:

```c,grizzly
pub enum Error {
    Full,
}

pub struct Queue<T, usize N> : Zero {
    T[N] data;
    usize head;
    usize count;

    pub void!Error push(ref Self queue, T value) {
        if (queue.count == N) {
            return Error.Full;
        }
        usize tail = (queue.head + queue.count) % N;
        queue.data[tail] = value;
        queue.count += 1;
    }

    pub T? pop(ref Self queue) {
        if (queue.count == 0) {
            return none;
        }
        T value = take(queue.data[queue.head]);
        queue.head = (queue.head + 1) % N;
        queue.count -= 1;
        return value;
    }

    pub usize len(const ref Self queue) {
        return queue.count;
    }

    pub bool contains(const ref Self queue, T value) where T: Eq {
        for (i in 0..queue.count) {
            usize at = (queue.head + i) % N;
            if (queue.data[at] == value) {
                return true;
            }
        }
        return false;
    }
}
```

E o `main.grz`:

```c,grizzly
import std.io;
import queue: Queue;

void main() {
    Queue<u8, 4> bytes = {};
    u8 next = 1;
    for (i in 0..6) {
        try bytes.push(next) else {
            io.println("fila cheia, {next} ficou de fora");
        }
        next += 1;
    }
    while (bytes.pop() is some value) {
        io.println("{value}");
    }

    Queue<Reading, 8> readings = {};
    Reading first = { .sensor = 2, .value = -40 };
    Reading second = { .sensor = 5, .value = 17 };
    try readings.push(first) else { return; }

    io.println("{} leitura na fila", readings.len());
    io.println("tem a primeira? {}", readings.contains(first));
    io.println("tem a segunda? {}", readings.contains(second));
}

struct Reading {
    u16 sensor;
    i16 value;
}
```

```console
$ grizzly run wire
fila cheia, 5 ficou de fora
fila cheia, 6 ficou de fora
1
2
3
4
1 leitura na fila
tem a primeira? true
tem a segunda? false
```

## Quanto isso custa

Nada. Para cada combinação usada no programa, o compilador gera uma versão do código com os tipos no lugar, como se você a tivesse escrito à mão. Peça o C gerado com `grizzly emit-c wire` e procure as funções: há um `push` para a fila de bytes de 4 lugares e outro para a fila de leituras de 8, cada um com o tipo e a capacidade já fixados.

Não há ponteiro genérico nem conversão ao rodar, como numa fila de `void *` em C, que além de mais lenta aceita qualquer coisa e devolve qualquer coisa.

## Para experimentar

- Crie uma `Queue<str, 4>` e guarde nela três textos literais. Depois tente guardar uma linha lida com `io.ask_str`, num laço. O que o compilador diz, e por quê?
- Escreva, dentro da struct, `pub bool is_full(const ref Self queue)`.
- Escreva `pub T? peek(const ref Self queue) where T: Copy`, que devolve o primeiro elemento sem retirá-lo. Por que ela precisa de `Copy`?
- Escreva `pub void clear(ref Self queue)`.
- Tire o `where T: Eq` de `contains` e chame o método com uma fila de `Reading`. O erro aparece em `queue.grz` ou em `main.grz`?
- Declare uma `Queue<u8, 0>` e tente guardar um valor. O que acontece? O Capítulo 18 mostra como impedir isso na compilação.

## O que você fez

Neste capítulo você:

- começou o `wire`, com a fila que os dois lados do sistema vão usar;
- transformou uma struct e os seus métodos num molde, com um parâmetro de tipo;
- acrescentou um parâmetro de valor, para a capacidade;
- usou `T`, `N` e `Self` dentro dos métodos, sem declarar nada de novo;
- usou o mesmo módulo com um tipo primitivo e com uma struct sua;
- viu o compilador deduzir os parâmetros pelos argumentos;
- viu o compilador recusar, na definição, uma operação que nem todo tipo permite;
- exigiu uma capacidade do tipo com uma interface, em `where T: Eq`.

O Capítulo 18 explica os generics por inteiro: como declarar as suas próprias interfaces, como um tipo passa a satisfazer uma, e como dizer ao compilador de onde vem uma referência devolvida por uma função.
