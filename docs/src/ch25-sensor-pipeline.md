# Um produtor e um consumidor

> **Onde estamos** · [Parte IV: Concorrência](parte-4.md) · Capítulo 25 de 35 · prática
>
> **O projeto até aqui.** O aparelho atende a cinco comandos no computador ([Capítulo 13](ch13-modulos-pratica.md)), e faz uma coisa de cada vez.
>
> **Neste capítulo.** Você escreve o `sensor-pipeline.grz`, em que vários sensores medem ao mesmo tempo, cada um na sua tarefa, e outra parte do programa recebe as leituras. O programa é um estudo: o código dele não segue para os outros capítulos.
>
> **Depois.** O [Capítulo 26](ch26-concorrencia.md) explica as tarefas e os canais que aparecem aqui. No [Capítulo 27](ch27-counter-server.md) o aparelho atende a comandos enquanto conta o tempo.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Uma *tarefa* é um trecho do programa que roda ao mesmo tempo que os outros, e um *canal* é a fila que leva valores de uma tarefa a outra. Um número *atômico* é feito para ser alterado por várias tarefas. Uma *interrupção* é o aviso com que o chip para o programa, chama uma função dele e depois devolve o controle. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte IV](parte-4.md).

Todos os programas do livro, até aqui, fizeram uma coisa de cada vez. O aparelho não pode ser assim. Ele mede em vários pontos do circuito enquanto atende aos comandos que chegam, e um computador tem vários núcleos esperando trabalho. Em Grizzly, um trecho do programa que roda ao mesmo tempo que os outros é uma **tarefa**.

Programar assim tem má fama, e ela é merecida. Em C, duas threads que mexem na mesma variável produzem resultados que mudam de uma execução para outra, e o defeito some quando se tenta observá-lo. Nesta prática você vai escrever o `sensor-pipeline`, em que sensores produzem leituras, cada um na sua tarefa, e outra parte do programa as consome. Pelo caminho você vai tentar cometer o erro clássico, e ver o compilador recusá-lo. O Capítulo 26 explica as regras.

Crie o arquivo `sensor-pipeline.grz` na sua pasta de práticas.

## A primeira tarefa

As tarefas são criadas por um **grupo**, do módulo `std.task`:

```c,grizzly
import std.io;
import std.task;

void main() {
    task.Group workers = task.group();
    workers.spawn(() => io.println("da tarefa"));
    io.println("da main");
    workers.join();
    io.println("fim");
}
```

```console
$ grizzly run sensor-pipeline.grz
da main
da tarefa
fim
```

`task.group()` cria um grupo vazio. `spawn` recebe uma closure e a põe para rodar numa tarefa nova, sem esperar que ela termine. A `main` segue em frente, e as duas passam a rodar ao mesmo tempo. `join` espera todas as tarefas do grupo terminarem.

As duas primeiras linhas da saída podem aparecer na ordem inversa. Nada define qual das duas chega primeiro ao `println`, e a resposta pode mudar de uma execução para outra. A terceira linha é sempre a última, porque vem depois do `join`.

Qualquer função pode rodar numa tarefa. Não existe um tipo especial de função para isso, nem uma palavra a escrever em cada chamada. Num computador, as tarefas rodam sobre as threads do sistema operacional. Num microcontrolador, sobre um escalonador pequeno da biblioteca. O programa é o mesmo nos dois.

### O `join` não pode ser esquecido

Apague a linha do `join` e rode:

**Não compila**

```console
$ grizzly run sensor-pipeline.grz
error[E0510]: `workers` must be consumed before the function ends
 --> sensor-pipeline.grz:5:16
  |
5 |     task.Group workers = task.group();
  |                ^^^^^^^ declared here, and never handed to `join`
  note: `task.Group` declares `Linear`
  help: call `workers.join()` to wait for the tasks
```

O grupo declara `Linear`, a interface do Capítulo 24. Um grupo não pode ser abandonado com tarefas rodando: ele precisa ser entregue ao `join`. Não existe tarefa solta, que continua rodando sem que ninguém responda por ela. É essa garantia que permite o que vem a seguir.

## Duas tarefas e uma variável

Uma closure captura variáveis por empréstimo, e a closure de uma tarefa não é exceção. Como o `join` é obrigatório, e a função não segue adiante antes dele, as variáveis da função continuam existindo enquanto as tarefas rodam. Uma tarefa pode usá-las.

Tente então o programa que dá errado em toda linguagem. Duas tarefas somam mil vezes na mesma variável:

**Não compila**

```c,grizzly
import std.io;
import std.task;

void main() {
    u32 total = 0;
    task.Group workers = task.group();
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
   |             ^^^^^ `total` is changed here, in a second task
  note: the closure on line 7 has captured `total` for writing
  note: that closure is in use until `workers.join()` on line 17
  help: send the values through a `Channel`, or use an `Atomic<u32>` for a shared counter
```

Em C, e também em Go, este programa compila e escreve um número que muda a cada execução: 2000 de vez em quando, e valores como 1387 no resto do tempo. Somar 1 são três passos, ler, somar e gravar, e as duas tarefas se atropelam no meio deles. O nome disso é **corrida de dados**.

Aqui, a mensagem é a que você conhece desde o Capítulo 6. A primeira closure capturou `total` para escrita, e continua em uso até o `join`. A segunda quer fazer o mesmo. São dois caminhos de escrita para a mesma variável ao mesmo tempo, e a regra das referências nunca permitiu isso. A regra não foi criada para tarefas. Ela já existia, e é ela que impede a corrida.

A mensagem sugere duas saídas. A segunda, um `Atomic<u32>`, é um número feito para ser alterado por várias tarefas, e resolve este contador trocando `total += 1` por `total.add(1)`. O Capítulo 26 mostra o atômico e as travas. A primeira saída é a que Grizzly prefere, e é a que você vai usar no resto desta prática: **em vez de dividir uma variável, passe os valores adiante.**

## Um canal

Um **canal** é uma fila em que uma tarefa põe valores e outra os retira. Quem retira espera quando a fila está vazia, e quem põe espera quando ela está cheia.

O sensor desta prática é simulado: as leituras vêm de uma tabela. Cada sensor vai rodar na sua tarefa, e para isso ele é um tipo que declara `task.Job`, com um método `run`:

```c,grizzly
import std.io;
import std.sync: Channel, Sender;
import std.task;

const i32[4] INDOOR = { 21, 22, 22, 23 };

struct Reading {
    str place;
    i32 value;
}

struct Sensor : task.Job {
    str place;
    const i32[] samples;
    Sender<Reading> output;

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

O campo `output` é um `Sender<Reading>`, a ponta de envio de um canal de leituras. A capacidade do canal não faz parte do tipo da ponta, e mudá-la não exige mexer no sensor. `send` põe uma leitura na fila, esperando se ela estiver cheia. Ele devolve `false` quando ninguém mais vai receber, e o sensor para.

```c,grizzly
void main() {
    Channel<Reading, 4> readings = {};
    Sensor indoor = { .place = "sala", .samples = INDOOR, .output = readings.sender() };

    task.Group workers = task.group();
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

`readings.sender()` cria uma ponta de envio, que vai morar dentro do sensor. `workers.start(indoor)` entrega o sensor à tarefa nova, que chama o `run` dele. A palavra é entregar: `indoor` muda de dono, e a `main` não pode mais usá-lo. Uma tarefa recebe trabalho de dois jeitos. Com `spawn`, ela toma variáveis emprestadas. Com `start`, ela passa a ser dona de um valor.

`readings.receiver()` é a ponta de recebimento, e é um iterador. O `for` recebe cada leitura quando ela chega, e espera quando não há nenhuma.

Falta explicar por que o `for` termina. Quando `run` retorna, o sensor acaba, e o `Sender` que estava dentro dele acaba junto. `Sender` tem `Drop`, e é ali que o canal fica sabendo que perdeu uma ponta de envio. Um canal sem nenhuma ponta de envio, e com a fila vazia, está encerrado, e o iterador devolve `none`. Você não escreveu nenhum "fechar o canal", e portanto não pode esquecer de escrevê-lo, nem fechá-lo duas vezes.

## Mais um sensor

Um canal aceita várias pontas de envio. Acrescente um segundo sensor, com outra tabela:

```c,grizzly
const i32[4] OUTDOOR = { 9, 8, 35, 8 };
```

```c,grizzly
    Sensor outdoor = { .place = "rua", .samples = OUTDOOR, .output = readings.sender() };
```

```c,grizzly
    workers.start(outdoor);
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
```

As leituras dos dois sensores chegam misturadas, e a mistura muda a cada execução. A ordem dentro de cada sensor nunca muda. O canal só se encerra quando os dois sensores terminam, porque só então a última ponta de envio deixa de existir.

Cada leitura atravessa de uma tarefa para a outra pelo canal, e tem um dono só em cada momento. Nenhuma variável é dividida, e por isso não há o que proteger.

## Sensores que não param

Um sensor de verdade não tem uma tabela que acaba. Ele mede para sempre, de tempos em tempos. Dê um período a cada sensor e faça o `run` repetir a tabela:

```c,grizzly
    time.Duration period;
```

```c,grizzly
    void run(Self sensor) {
        usize i = 0;
        while (!task.stopping()) {
            i32 value = sensor.samples[i % sensor.samples.len()];
            Reading reading = { .place = sensor.place, .value = value };
            if (!sensor.output.send(reading)) {
                return;
            }
            i += 1;
            task.sleep(sensor.period);
        }
    }
```

Um tempo não é um número solto: é um `time.Duration`, criado com `time.ms(200)` ou `time.s(2)`. Assim ninguém passa segundos onde se esperavam milissegundos. `task.sleep` põe a tarefa para dormir pelo tempo pedido, e as outras seguem rodando. `task.stopping()` você vai entender daqui a pouco.

Com sensores que nunca terminam, o canal nunca se encerra, e o `for` da `main` nunca acabaria. A `main` precisa esperar por duas coisas ao mesmo tempo: a próxima leitura e o fim de um prazo. Quem faz isso é o `select`:

```c,grizzly
    Receiver<Reading> input = readings.receiver();
    time.Timer limit = time.timer(time.ms(950));
    u32 count = 0;
    u32 high = 0;
    while (true) {
        select {
            case input.receive() is some reading {
                io.println("{reading.place}: {reading.value}");
                count += 1;
                if (reading.value > 30) {
                    high += 1;
                }
            } else {
                break;
            }
            case limit.done() {
                break;
            }
        }
    }
    workers.stop();
    workers.join();

    io.println("{count} leituras, {high} acima de 30");
```

O `select` tem a forma do `switch`, e cada caso é uma espera. Ele dorme até que uma delas possa acontecer, executa esse caso e só ele, e termina. Aqui ele pode acordar por três motivos:

- chegou uma leitura, que o caso recebe em `reading`;
- o canal se encerrou, e roda o `else` do mesmo caso;
- o temporizador `limit`, de 950 milissegundos, venceu.

O `break` sai do `while`, como sairia de dentro de um `switch`.

O `else` parece inútil neste programa, já que os sensores não param. Apague-o e veja:

**Não compila**

```console
error[E0213]: this `select` does not say what to do when the channel is closed
 --> sensor-pipeline.grz:55:18
   |
55 |             case input.receive() is some reading {
   |                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ `receive` can also give `none`
  help: add `else { ... }` after this case
```

É a regra do `switch` do Capítulo 10, que exige todas as variantes de um enum. Um `receive` pode entregar um valor ou `none`, e o caso precisa tratar os dois: o valor no corpo, e o `none` no `else`. Um canal encerrado nunca fica esquecido num laço que gira para sempre.

## Pedindo para parar

Depois do laço há uma linha nova, `workers.stop()`. Sem ela, o `join` esperaria para sempre por sensores que nunca terminam.

`stop` não interrompe ninguém à força. Ele avisa todas as tarefas do grupo de que é hora de terminar, e cada uma termina por conta própria, num ponto em que os dados dela estão em ordem. O aviso chega de três formas:

- `task.stopping()` passa a devolver `true`, e é o que encerra o `while` do sensor;
- uma tarefa que está dormindo em `task.sleep` acorda na hora;
- uma tarefa que está esperando num `send` ou num `receive` para de esperar, e recebe `false` ou `none`.

O sinal não é passado de função em função. Ele pertence ao grupo, e toda tarefa do grupo o enxerga.

```console
$ grizzly run sensor-pipeline.grz
sala: 21
rua: 9
sala: 22
rua: 8
sala: 22
sala: 23
rua: 35
sala: 21
rua: 8
9 leituras, 1 acima de 30
```

O programa roda por pouco menos de um segundo. O sensor da sala mede a cada 200 milissegundos e o da rua a cada 300. As variáveis `count` e `high` são comuns, sem proteção nenhuma, porque só a `main` mexe nelas.

## O programa completo

```c,grizzly
import std.io;
import std.sync: Channel, Receiver, Sender;
import std.task;
import std.time;

const i32[4] INDOOR = { 21, 22, 22, 23 };
const i32[4] OUTDOOR = { 9, 8, 35, 8 };

void main() {
    Channel<Reading, 4> readings = {};
    Sensor indoor = {
        .place = "sala", .samples = INDOOR, .period = time.ms(200),
        .output = readings.sender(),
    };
    Sensor outdoor = {
        .place = "rua", .samples = OUTDOOR, .period = time.ms(300),
        .output = readings.sender(),
    };

    task.Group workers = task.group();
    workers.start(indoor);
    workers.start(outdoor);

    Receiver<Reading> input = readings.receiver();
    time.Timer limit = time.timer(time.ms(950));
    u32 count = 0;
    u32 high = 0;
    while (true) {
        select {
            case input.receive() is some reading {
                io.println("{reading.place}: {reading.value}");
                count += 1;
                if (reading.value > 30) {
                    high += 1;
                }
            } else {
                break;
            }
            case limit.done() {
                break;
            }
        }
    }
    workers.stop();
    workers.join();

    io.println("{count} leituras, {high} acima de 30");
}

struct Reading {
    str place;
    i32 value;
}

struct Sensor : task.Job {
    str place;
    const i32[] samples;
    time.Duration period;
    Sender<Reading> output;

    void run(Self sensor) {
        usize i = 0;
        while (!task.stopping()) {
            i32 value = sensor.samples[i % sensor.samples.len()];
            Reading reading = { .place = sensor.place, .value = value };
            if (!sensor.output.send(reading)) {
                return;
            }
            i += 1;
            task.sleep(sensor.period);
        }
    }
}
```

## Para experimentar

- Tente usar `indoor.place` na `main` depois de `workers.start(indoor)`. Que erro aparece? É um que você conhece do Capítulo 6.
- Troque a capacidade do canal de 4 para 1. O resultado muda?
- Apague a linha `workers.stop()`. O programa compila, e ao rodar termina com um trap novo, `deadlock`. Nem todo defeito entre tarefas é visto pelo compilador, e o Capítulo 26 explica quais são e o que acontece com eles.
- Acrescente um terceiro caso ao `select`, com um segundo temporizador de 500 milissegundos que escreve "meio caminho" uma vez.
- Faça a `main` parar quando chegar a primeira leitura acima de 30, em vez de esperar o prazo.
- Faça a contagem numa terceira tarefa, criada com `spawn`, que recebe do canal. Do que a closure precisa, e o que sobra para a `main`?

## O que você fez

Neste capítulo você:

- fez o aparelho medir em vários pontos ao mesmo tempo, cada um na sua tarefa;
- criou tarefas com um grupo, e viu o compilador exigir o `join`;
- viu a regra das referências recusar duas tarefas escrevendo na mesma variável;
- entregou um valor a uma tarefa, que passou a ser dona dele;
- ligou tarefas por um canal, que se encerra sozinho quando a última ponta de envio acaba;
- esperou por várias coisas ao mesmo tempo com `select`;
- pediu às tarefas que parassem, com `stop`.

O Capítulo 26 explica o modelo por inteiro: o que pode atravessar de uma tarefa para outra, quanta pilha cada tarefa recebe e como o compilador calcula isso, os atômicos e as travas, e como as mesmas regras chegam às interrupções de um microcontrolador.
