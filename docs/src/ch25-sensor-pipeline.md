# Um produtor e um consumidor

Todos os programas do livro, até aqui, fizeram uma coisa de cada vez. Um equipamento de verdade lê um sensor enquanto atende a rede e atualiza uma tela, e um computador tem vários núcleos esperando trabalho. Uma **thread** é um trecho do programa que roda ao mesmo tempo que os outros.

Programar com threads tem má fama, e ela é merecida. Em C, duas threads que mexem na mesma variável produzem resultados que mudam de uma execução para outra, e o defeito some quando se tenta observá-lo. Nesta prática você vai escrever o `sensor-pipeline`, em que sensores produzem leituras numa thread e outra parte do programa as consome. Pelo caminho você vai tentar cometer o erro clássico, e ver o compilador recusá-lo. O Capítulo 26 explica as regras.

Crie o arquivo `sensor-pipeline.grz` na sua pasta de práticas.

## A primeira thread

As threads são criadas por um **grupo**, do módulo `std.thread`:

```c
import std.io;
import std.thread;

void main() {
    thread.Group workers = thread.group();
    workers.spawn(() => io.println("da thread"));
    io.println("da main");
    workers.join();
    io.println("fim");
}
```

```console
$ grizzly run sensor-pipeline.grz
da main
da thread
fim
```

`thread.group()` cria um grupo vazio. `spawn` recebe uma closure e a põe para rodar numa thread nova, sem esperar que ela termine. A `main` segue em frente, e as duas passam a rodar ao mesmo tempo. `join` espera todas as threads do grupo terminarem.

As duas primeiras linhas da saída podem aparecer na ordem inversa. Nada define qual das duas threads chega primeiro ao `println`, e a resposta pode mudar de uma execução para outra. A terceira linha é sempre a última, porque vem depois do `join`.

### O `join` não pode ser esquecido

Apague a linha do `join` e rode:

**Não compila**

```console
$ grizzly run sensor-pipeline.grz
error[E0510]: `workers` must be consumed before the function ends
 --> sensor-pipeline.grz:5:18
  |
5 |     thread.Group workers = thread.group();
  |                  ^^^^^^^ declared here, and never handed to `join`
  note: `thread.Group` is a `linear struct`
  help: call `workers.join()` to wait for the threads
```

O grupo é uma `linear struct`, a do Capítulo 24. Um grupo não pode ser abandonado com threads rodando: ele precisa ser entregue ao `join`. É essa garantia que permite o que vem a seguir.

## Duas threads e uma variável

Uma closure captura variáveis por empréstimo, e a closure de uma thread não é exceção. Como o `join` é obrigatório, e a função não segue adiante antes dele, as variáveis da função continuam existindo enquanto as threads rodam. Uma thread pode usá-las.

Tente então o programa que dá errado em toda linguagem. Duas threads somam mil vezes na mesma variável:

**Não compila**

```c
import std.io;
import std.thread;

void main() {
    u32 total = 0;
    thread.Group workers = thread.group();
    workers.spawn(() => {
        for (i in 0..1000) {
            total += 1;
        }
    });
    workers.spawn(() => {
        for (i in 0..1000) {
            total += 1;
        }
    });
    workers.join();
    io.println("{total}");
}
```

```console
error[E0501]: `total` is changed while a reference to it is still in use
 --> sensor-pipeline.grz:14:13
   |
14 |             total += 1;
   |             ^^^^^ `total` is changed here, in a second thread
  note: the closure on line 7 has captured `total` for writing
  note: that closure is in use until `workers.join()` on line 17
  help: for a counter shared by threads, use an `Atomic<u32>`
```

Em C, este programa compila e escreve um número que muda a cada execução: 2000 de vez em quando, e valores como 1387 no resto do tempo. Somar 1 são três passos, ler, somar e gravar, e as duas threads se atropelam no meio deles. O nome disso é **corrida de dados**.

Aqui, a mensagem é a que você conhece desde o Capítulo 6. A primeira closure capturou `total` para escrita, e continua em uso até o `join`. A segunda quer fazer o mesmo. São dois caminhos de escrita para a mesma variável ao mesmo tempo, e a regra das referências nunca permitiu isso. A regra não foi criada para threads. Ela já existia, e é ela que impede a corrida.

## Um contador que pode ser dividido

A mensagem sugeriu a saída. Um `Atomic<u32>` é um número feito para ser alterado por várias threads. Cada operação dele acontece de uma vez só, sem meio do caminho:

```c
import std.io;
import std.sync: Atomic;
import std.thread;

void main() {
    Atomic<u32> total = {};
    thread.Group workers = thread.group();
    workers.spawn(() => {
        for (i in 0..1000) {
            total.add(1);
        }
    });
    workers.spawn(() => {
        for (i in 0..1000) {
            total.add(1);
        }
    });
    workers.join();
    io.println("{}", total.get());
}
```

```console
$ grizzly run sensor-pipeline.grz
2000
```

Sempre 2000. Repare no que mudou para o compilador. `total.add(1)` não exige acesso exclusivo: o método recebe o atômico para leitura, e a alteração acontece lá dentro, de forma segura. As duas closures capturam `total` para leitura, e várias leituras ao mesmo tempo sempre foram permitidas.

Um atômico serve para um número. Para entregar valores de uma thread a outra, a ferramenta é outra.

## Um canal

Um **canal** é uma fila em que uma thread põe valores e outra os retira. Quem retira espera quando a fila está vazia, e quem põe espera quando ela está cheia.

O sensor desta prática é simulado: as leituras vêm de uma tabela. Cada sensor vai rodar na sua thread, e para isso ele é um tipo que declara `thread.Job`, com um método `run`:

```c
import std.io;
import std.sync: Channel, Sender;
import std.thread;

const i32[4] INDOOR = { 21, 22, 22, 23 };

struct Reading {
    str place;
    i32 value;
}

struct Sensor : thread.Job {
    str place;
    const i32[] samples;
    Sender<Reading, 4> output;

    void run(Self sensor) {
        for (value in sensor.samples) {
            Reading reading = { .place = sensor.place, .value = value };
            if (!sensor.output.send(reading)) {
                return;
            }
        }
    }
}
```

O campo `output` é um `Sender`, a ponta de envio de um canal de até 4 leituras. `send` põe uma leitura na fila, esperando se ela estiver cheia. Ele devolve `false` quando ninguém mais vai receber, e o sensor para.

```c
void main() {
    Channel<Reading, 4> readings = {};
    Sensor indoor = { .place = "sala", .samples = INDOOR, .output = readings.sender() };

    thread.Group workers = thread.group();
    workers.start(indoor);
    for (reading in readings.receiver()) {
        io.println("{reading.place}: {reading.value}");
    }
    workers.join();
}
```

```console
$ grizzly run sensor-pipeline.grz
sala: 21
sala: 22
sala: 22
sala: 23
```

`readings.sender()` cria uma ponta de envio, que vai morar dentro do sensor. `workers.start(indoor)` entrega o sensor à thread nova, que chama o `run` dele. A palavra é entregar: `indoor` muda de dono, e a `main` não pode mais usá-lo. Uma thread recebe trabalho de dois jeitos. Com `spawn`, ela toma variáveis emprestadas. Com `start`, ela passa a ser dona de um valor.

`readings.receiver()` é a ponta de recebimento, e é um iterador. O `for` recebe cada leitura quando ela chega, e espera quando não há nenhuma.

Falta explicar por que o `for` termina. Quando `run` retorna, o sensor acaba, e o `Sender` que estava dentro dele acaba junto. `Sender` tem `Drop`, e é ali que o canal fica sabendo que perdeu uma ponta de envio. Um canal sem nenhuma ponta de envio, e com a fila vazia, está encerrado, e o iterador devolve `none`. Você não escreveu nenhum "fechar o canal", e portanto não pode esquecer de escrevê-lo.

## Mais um sensor

Um canal aceita várias pontas de envio. Acrescente um segundo sensor, com outra tabela, e conte as leituras acima de 30:

```c
const i32[4] OUTDOOR = { 9, 8, 35, 8 };
```

```c
    Sensor outdoor = { .place = "rua", .samples = OUTDOOR, .output = readings.sender() };
```

```console
$ grizzly run sensor-pipeline.grz
sala: 21
rua: 9
rua: 8
sala: 22
sala: 22
rua: 35
sala: 23
rua: 8
8 leituras, 1 acima de 30
```

As leituras dos dois sensores chegam misturadas, e a mistura muda a cada execução. A ordem dentro de cada sensor nunca muda, e a última linha é sempre a mesma. O canal só se encerra quando os dois sensores terminam, porque só então a última ponta de envio deixa de existir.

As variáveis `count` e `high` são comuns, sem atômico nenhum. Só a `main` mexe nelas. As leituras atravessam de uma thread para a outra pelo canal, uma de cada vez, e cada uma tem um dono só em cada momento. Essa é a forma mais tranquila de escrever um programa com threads: **em vez de dividir uma variável, passe os valores adiante.**

## O programa completo

```c
import std.io;
import std.sync: Channel, Sender;
import std.thread;

const i32[4] INDOOR = { 21, 22, 22, 23 };
const i32[4] OUTDOOR = { 9, 8, 35, 8 };

struct Reading {
    str place;
    i32 value;
}

struct Sensor : thread.Job {
    str place;
    const i32[] samples;
    Sender<Reading, 4> output;

    void run(Self sensor) {
        for (value in sensor.samples) {
            Reading reading = { .place = sensor.place, .value = value };
            if (!sensor.output.send(reading)) {
                return;
            }
        }
    }
}

void main() {
    Channel<Reading, 4> readings = {};
    Sensor indoor = { .place = "sala", .samples = INDOOR, .output = readings.sender() };
    Sensor outdoor = { .place = "rua", .samples = OUTDOOR, .output = readings.sender() };

    thread.Group workers = thread.group();
    workers.start(indoor);
    workers.start(outdoor);

    u32 count = 0;
    u32 high = 0;
    for (reading in readings.receiver()) {
        io.println("{reading.place}: {reading.value}");
        count += 1;
        if (reading.value > 30) {
            high += 1;
        }
    }
    workers.join();

    io.println("{count} leituras, {high} acima de 30");
}
```

## Para experimentar

- Tente usar `indoor.place` na `main` depois de `workers.start(indoor)`. Que erro aparece? É um que você conhece do Capítulo 6.
- Troque a capacidade do canal de 4 para 1. O resultado muda? E a mistura das leituras?
- Crie o canal e o sensor, e não chame `start`. O que acontece quando o programa roda, e por quê?
- Ponha um `return` antes do `join`, dentro de um `if`. O que o compilador exige?
- Faça a contagem das leituras altas numa terceira thread, com `spawn`, em vez de fazê-la na `main`. Do que a closure precisa?
- Na versão do contador, troque `total.add(1)` por `total.set(total.get() + 1)`. O programa compila? O resultado é sempre 2000? O Capítulo 26 explica.

## O que você fez

Neste capítulo você:

- criou threads com um grupo, e viu o compilador exigir o `join`;
- viu a regra das referências recusar duas threads escrevendo na mesma variável;
- dividiu um contador entre threads com `Atomic`;
- entregou um valor a uma thread, que passou a ser dona dele;
- ligou threads por um canal, com uma ponta de envio e uma de recebimento;
- viu o canal se encerrar sozinho quando a última ponta de envio acabou.

O Capítulo 26 explica o que pode e o que não pode atravessar de uma thread para outra, as travas para dados maiores que um número, e como essas regras chegam até as interrupções de um microcontrolador.
