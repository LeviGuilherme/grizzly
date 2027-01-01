# Tarefas que dependem de tarefas

> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 23 de 35 · prática
>
> **O projeto até aqui.** O condutor tem a primeira ferramenta, o `hex-dump` ([Capítulo 21](ch21-hex-dump.md)), e dois estudos ([Capítulo 11](ch11-config-reader.md) e [Capítulo 15](ch15-registry.md)). Falta saber como guardar os passos de um teste que um agente planeja.
>
> **Neste capítulo.** Você escreve o `task-graph.grz`, que guarda o plano de um teste de bancada e diz em que ordem fazer cada passo. Aqui uma tarefa é um passo do plano. O programa é um estudo: o código dele não segue para os outros capítulos.
>
> **Depois.** O [Capítulo 24](ch24-pools.md) explica os pools e os handles que aparecem aqui. A [Parte IV](parte-4.md) usa a palavra tarefa em outro sentido, o de um trecho do programa que roda ao mesmo tempo que os outros.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. Uma *bancada* é a mesa em que se monta e se testa um circuito. A *placa* é a placa de desenvolvimento em que o aparelho vai rodar. Um *pool* é um conjunto de valores do mesmo tipo em que cada um tem um lugar que não muda, e um *handle* é o que o pool entrega para chegar a um deles. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte III](parte-3.md).

Até aqui, as estruturas de dados do livro foram filas e tabelas: valores lado a lado, cada um independente dos outros. Muitos problemas não têm essa forma. Numa lista de tarefas, uma tarefa espera por outras. Numa árvore, cada nó conhece os filhos. Num mapa de rede, cada equipamento conhece os vizinhos. São valores que **apontam uns para os outros**.

Um teste de bancada tem essa forma. Antes de medir uma tensão é preciso ligar a fonte, e antes de anotar o resultado é preciso medir. Quando um agente planeja um teste, o condutor precisa guardar o plano e saber o que pode ser feito agora.

Nesta prática você vai escrever o `task-graph`, que recebe tarefas com dependências e diz em que ordem fazê-las. O programa em si é pequeno. O assunto é como um valor se refere a outro, e por que a resposta de Grizzly não é um ponteiro nem uma referência. O Capítulo 24 explica as regras.

Crie o arquivo `task-graph.grz` na sua pasta de práticas.

## Por que não uma referência

Em C, cada tarefa teria um ponteiro para as tarefas de que depende. Funciona até o dia em que uma tarefa é apagada, ou o array que as guarda muda de lugar, e os ponteiros das outras continuam apontando para onde ela estava.

As referências de Grizzly não deixam isso acontecer, e é justamente por isso que não servem aqui. Uma referência para dentro de uma lista congela a lista enquanto existir, pela regra do Capítulo 6. Se cada tarefa guardasse referências para outras tarefas da mesma lista, a lista nunca mais poderia receber, perder ou alterar uma tarefa. E as tarefas não poderiam formar um ciclo, porque alguém teria que existir primeiro.

O compilador está certo em recusar. O que precisa mudar é a forma de apontar.

## Primeira tentativa: a posição

A saída que todo programador encontra é guardar a **posição** da outra tarefa na lista, que é só um número:

```c,grizzly
import std.io;
import std.list: List;

void!list.Error main() {
    List<Task, 16> tasks = {};
    try tasks.push({ .name = "ligar a fonte" });
    try tasks.push({ .name = "soldar o resistor" });
    try tasks.push({ .name = "medir a tensão" });
    try tasks.push({ .name = "anotar o resultado" });
    try tasks.push({ .name = "guardar as pontas" });

    try tasks[2].needs.push(0);
    try tasks[2].needs.push(1);
    try tasks[3].needs.push(2);

    run(&tasks);
}

struct Task {
    str name;
    List<usize, 4> needs;
    bool done;
}

void run(ref List<Task, 16> tasks) {
    usize left = tasks.len();
    while (next_ready(tasks) is some i) {
        io.println("{}", tasks[i].name);
        tasks[i].done = true;
        left -= 1;
    }
    if (left > 0) {
        io.println("{left} tarefas presas num ciclo");
    }
}

usize? next_ready(const Task[] tasks) {
    for (i in 0..tasks.len()) {
        if (!tasks[i].done && ready(tasks, i)) {
            return i;
        }
    }
    return none;
}

bool ready(const Task[] tasks, usize i) {
    for (need in tasks[i].needs) {
        if (!tasks[need].done) {
            return false;
        }
    }
    return true;
}
```

```console
$ grizzly run task-graph.grz
ligar a fonte
soldar o resistor
medir a tensão
anotar o resultado
guardar as pontas
```

Cada tarefa tem uma lista com as posições das tarefas de que depende. `ready` diz se todas as dependências de uma tarefa já foram feitas. `next_ready` procura a primeira tarefa pendente que está pronta. `run` repete a busca, mostra a tarefa e a marca como feita, até não achar mais nenhuma. Se sobrarem tarefas, é porque uma espera pela outra em círculo.

Repare que uma `Task` não poderia conter outra `Task`, que conteria outra, sem fim. Conter a posição de outra não tem problema: é um número de tamanho fixo.

O programa funciona. O defeito aparece quando a lista muda. O resistor já veio soldado na placa, e a tarefa de soldar saiu da lista. Acrescente esta linha antes de `run`:

```c,grizzly
    _ = tasks.remove(1);
```

```console
$ grizzly run task-graph.grz
ligar a fonte
guardar as pontas
2 tarefas presas num ciclo
```

Não houve erro de compilação nem trap, e a resposta está errada. Não existe ciclo nenhum. Ao remover a posição 1, a lista puxou as tarefas seguintes uma casa para trás, e os números guardados continuaram os mesmos. "Medir a tensão" foi para a posição 1 e continua dependendo das posições 0 e 1, ou seja, de si mesma. "Anotar o resultado" foi para a posição 2 e depende da posição 2.

Uma posição é um número como outro qualquer, e é esse o problema:

- nada impede somar 1 a ela, ou usá-la numa lista que não é a de tarefas;
- quando a lista muda, ela passa a indicar outro elemento, em silêncio;
- se a lista reaproveitasse a casa vazia em vez de puxar as outras, a posição antiga indicaria a tarefa nova que ocupou o lugar.

É o defeito do ponteiro solto do C, de volta com outro nome.

## Um pool e os seus handles

Grizzly tem uma construção feita para valores que apontam uns para os outros, o **pool**. Um pool é declarado fora das funções, com um nome, o tipo dos valores e a capacidade:

```c,grizzly
pool Tasks : Task[16];
```

`Tasks` guarda até 16 tarefas. Ele se parece com uma lista, com três diferenças. Um valor nunca muda de lugar enquanto está no pool. Ao guardar um valor, o pool entrega um **handle**, que é a única forma de chegar a ele. E o tipo do handle pertence ao pool: o de `Tasks` se chama `Tasks.Id`.

```c,grizzly
    Tasks.Id power = try Tasks.add({ .name = "ligar a fonte" });
```

Um `Tasks.Id` não é um número. Não aceita contas, não pode ser inventado, e só serve para o pool `Tasks`. Com ele, `Tasks[power]` é a tarefa, para ler e para alterar.

Na struct, a lista de dependências passa a guardar handles:

```c,grizzly
struct Task {
    str name;
    List<Tasks.Id, 4> needs;
    bool done;
}
```

As funções ficam mais curtas. Como o pool tem nome e existe uma vez só no programa, ele não precisa ser passado de função em função. Onde havia `usize`, entra `Tasks.Id`. Onde o laço percorria as posições, ele percorre `Tasks.ids()`, um iterador com os handles dos valores que estão no pool:

```c,grizzly
bool ready(Tasks.Id id) {
    for (need in Tasks[id].needs) {
        if (!Tasks[need].done) {
            return false;
        }
    }
    return true;
}

Tasks.Id? next_ready() {
    for (id in Tasks.ids()) {
        if (!Tasks[id].done && ready(id)) {
            return id;
        }
    }
    return none;
}

void run() {
    usize left = Tasks.len();
    while (next_ready() is some id) {
        io.println("{}", Tasks[id].name);
        Tasks[id].done = true;
        left -= 1;
    }
    if (left > 0) {
        io.println("{left} tarefas presas num ciclo");
    }
}

void!list.Error link(Tasks.Id task, Tasks.Id need) {
    try Tasks[task].needs.push(need);
}
```

A função `link` registra que uma tarefa depende de outra. Agora há dois tipos de erro em jogo, o do pool cheio e o da lista de dependências cheia, e a `main` junta os dois num enum, como no Capítulo 12:

```c,grizzly
enum Error {
    Pool(Tasks.Error cause),
    List(list.Error cause),
}
```

```c,grizzly
void!Error main() {
    Tasks.Id power = try Tasks.add({ .name = "ligar a fonte" });
    Tasks.Id solder = try Tasks.add({ .name = "soldar o resistor" });
    Tasks.Id measure = try Tasks.add({ .name = "medir a tensão" });
    Tasks.Id record = try Tasks.add({ .name = "anotar o resultado" });
    _ = try Tasks.add({ .name = "guardar as pontas" });

    try link(measure, power);
    try link(measure, solder);
    try link(record, measure);

    run();
}
```

A saída é a mesma do começo. Os handles têm nome, e `link(measure, solder)` diz o que faz sem que você precise lembrar qual tarefa está em qual posição.

## Cada pool com o seu handle

O handle pertencer ao pool é o que fecha a primeira porta da lista de problemas. Declare um segundo pool de tarefas, para as que ficam para depois, e tente usar nele um handle do primeiro:

**Não compila**

```c,grizzly
pool Later : Task[16];
```

```c,grizzly
    Later[power].done = true;
```

```console
error[E0205]: `Later` is indexed by a `Later.Id`, and this is a `Tasks.Id`
 --> task-graph.grz:65:11
   |
65 |     Later[power].done = true;
   |           ^^^^^ a handle of the pool `Tasks`
```

Os dois pools guardam o mesmo tipo de valor, e mesmo assim os handles não se misturam. `Tasks.Id` e `Later.Id` são tipos diferentes, e trocar um pelo outro é um erro de compilação, não uma tarefa errada alterada em silêncio.

## Removendo uma tarefa

Repita a experiência da primeira tentativa. Remova a tarefa de soldar antes de `run`:

```c,grizzly
    _ = Tasks.remove(solder);
```

**Gera trap**

```console
$ grizzly run task-graph.grz
ligar a fonte
trap: handle at task-graph.grz:19
```

O defeito é o mesmo, e desta vez o programa não respondeu errado. Ele parou ao ler `Tasks[need]`, e o tipo do trap, `handle`, diz o que houve: "medir a tensão" ainda guarda o handle de uma tarefa que saiu do pool.

Um handle guarda, além da casa, o número da ocupação daquela casa. Quando um valor é removido, a casa muda de ocupação, e todo handle antigo deixa de combinar. Isso vale mesmo que outra tarefa venha a ocupar o lugar: o handle antigo nunca indica a tarefa nova.

Agora que o defeito ficou visível, a decisão é sua. Aqui, uma dependência que foi removida não precisa mais ser esperada. O método `has` diz se um handle ainda vale:

```c,grizzly
        if (Tasks.has(need) && !Tasks[need].done) {
```

```console
$ grizzly run task-graph.grz
ligar a fonte
medir a tensão
anotar o resultado
guardar as pontas
```

## Um ciclo de verdade

Handles permitem o que as referências não permitiam: duas tarefas que se apontam. Basta registrar a ligação depois que as duas existem. Diga que ligar a fonte depende de anotar o resultado:

```c,grizzly
    try link(power, record);
```

```console
$ grizzly run task-graph.grz
guardar as pontas
3 tarefas presas num ciclo
```

Desta vez o ciclo existe: ligar espera anotar, que espera medir, que espera ligar. O programa o encontrou sem nenhum cuidado especial, porque um ciclo de handles é só um conjunto de valores que se indicam. Nada fica congelado, e nada precisa existir antes de todo o resto.

## O programa completo

```c,grizzly
import std.io;
import std.list: List;

pool Tasks : Task[16];

enum Error {
    Pool(Tasks.Error cause),
    List(list.Error cause),
}

struct Task {
    str name;
    List<Tasks.Id, 4> needs;
    bool done;
}

bool ready(Tasks.Id id) {
    for (need in Tasks[id].needs) {
        if (Tasks.has(need) && !Tasks[need].done) {
            return false;
        }
    }
    return true;
}

Tasks.Id? next_ready() {
    for (id in Tasks.ids()) {
        if (!Tasks[id].done && ready(id)) {
            return id;
        }
    }
    return none;
}

void run() {
    usize left = Tasks.len();
    while (next_ready() is some id) {
        io.println("{}", Tasks[id].name);
        Tasks[id].done = true;
        left -= 1;
    }
    if (left > 0) {
        io.println("{left} tarefas presas num ciclo");
    }
}

void!list.Error link(Tasks.Id task, Tasks.Id need) {
    try Tasks[task].needs.push(need);
}

void!Error main() {
    Tasks.Id power = try Tasks.add({ .name = "ligar a fonte" });
    Tasks.Id solder = try Tasks.add({ .name = "soldar o resistor" });
    Tasks.Id measure = try Tasks.add({ .name = "medir a tensão" });
    Tasks.Id record = try Tasks.add({ .name = "anotar o resultado" });
    _ = try Tasks.add({ .name = "guardar as pontas" });

    try link(measure, power);
    try link(measure, solder);
    try link(record, measure);

    _ = Tasks.remove(solder);

    run();
}
```

```console
$ grizzly run task-graph.grz
ligar a fonte
medir a tensão
anotar o resultado
guardar as pontas
```

## Para experimentar

- Tente escrever `Tasks[power + 1]`. O que o compilador diz?
- Depois de remover `solder`, acrescente uma tarefa nova e confira com `Tasks.has(solder)` que o handle antigo não passou a valer para ela.
- Em vez de ignorar a dependência removida, faça `ready` devolver `false` e veja o que `run` passa a dizer.
- Acrescente mais de quatro dependências à mesma tarefa. Qual erro chega à `main`, e o que o programa escreve ao terminar?
- Acrescente dezessete tarefas. Qual erro chega à `main`?
- Escreva `usize pending()`, que conta as tarefas não feitas, usando `Tasks.ids()` e o método `filter` do Capítulo 22.

## O que você fez

Neste capítulo você:

- guardou o plano de um teste de bancada, com tarefas que esperam por outras;
- viu por que uma referência não serve para valores que apontam uns para os outros;
- usou posições numa lista, e viu a resposta ficar errada em silêncio depois de uma remoção;
- declarou um `pool` e passou a chegar aos valores por handles;
- viu o compilador recusar o handle de um pool usado em outro;
- viu um handle vencido virar um trap, em vez de indicar o valor errado;
- conferiu um handle com `has` antes de usá-lo;
- montou um ciclo de valores, e o programa o encontrou.

O Capítulo 24 explica os pools por inteiro: como um handle é feito, quanto custa conferi-lo, que outras estruturas se constroem assim, e como um tipo diz o que precisa acontecer quando um valor seu deixa de existir.
