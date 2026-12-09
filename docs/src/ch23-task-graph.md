# Tarefas que dependem de tarefas

Até aqui, as estruturas de dados do livro foram filas e tabelas: valores lado a lado, cada um independente dos outros. Muitos problemas não têm essa forma. Numa lista de tarefas, uma tarefa espera por outras. Numa árvore, cada nó conhece os filhos. Num mapa de rede, cada equipamento conhece os vizinhos. São valores que **apontam uns para os outros**.

Nesta prática você vai escrever o `task-graph`, que recebe tarefas com dependências e diz em que ordem fazê-las. O programa em si é pequeno. O assunto é como um valor se refere a outro, e por que a resposta de Grizzly não é um ponteiro nem uma referência. O Capítulo 24 explica as regras.

Crie o arquivo `task-graph.grz` na sua pasta de práticas.

## Por que não uma referência

Em C, cada tarefa teria um ponteiro para as tarefas de que depende. Funciona até o dia em que uma tarefa é apagada, ou o array que as guarda muda de lugar, e os ponteiros das outras continuam apontando para onde ela estava.

As referências de Grizzly não deixam isso acontecer, e é justamente por isso que não servem aqui. Uma referência para dentro de uma lista congela a lista enquanto existir, pela regra do Capítulo 6. Se cada tarefa guardasse referências para outras tarefas da mesma lista, a lista nunca mais poderia receber, perder ou alterar uma tarefa. E as tarefas não poderiam formar um ciclo, porque alguém teria que existir primeiro.

O compilador está certo em recusar. O que precisa mudar é a forma de apontar.

## Primeira tentativa: a posição

A saída que todo programador encontra é guardar a **posição** da outra tarefa na lista, que é só um número:

```c
import std.io;
import std.list: List;

struct Task {
    str name;
    List<usize, 4> needs;
    bool done;
}

bool ready(const Task[] tasks, usize i) {
    for (need in tasks[i].needs) {
        if (!tasks[need].done) {
            return false;
        }
    }
    return true;
}

usize? next_ready(const Task[] tasks) {
    for (i in 0..tasks.len) {
        if (!tasks[i].done && ready(tasks, i)) {
            return i;
        }
    }
    return none;
}

void run(ref List<Task, 16> tasks) {
    usize left = tasks.len;
    while (next_ready(tasks) is some i) {
        io.println("{}", tasks[i].name);
        tasks[i].done = true;
        left -= 1;
    }
    if (left > 0) {
        io.println("{left} tarefas presas num ciclo");
    }
}

void!list.Error main() {
    List<Task, 16> tasks = {};
    try tasks.push({ .name = "ferver água" });
    try tasks.push({ .name = "moer café" });
    try tasks.push({ .name = "passar café" });
    try tasks.push({ .name = "servir" });
    try tasks.push({ .name = "lavar a xícara" });

    try tasks[2].needs.push(0);
    try tasks[2].needs.push(1);
    try tasks[3].needs.push(2);

    run(&tasks);
}
```

```console
$ grizzly run task-graph.grz
ferver água
moer café
passar café
servir
lavar a xícara
```

Cada tarefa tem uma lista com as posições das tarefas de que depende. `ready` diz se todas as dependências de uma tarefa já foram feitas. `next_ready` procura a primeira tarefa pendente que está pronta. `run` repete a busca, mostra a tarefa e a marca como feita, até não achar mais nenhuma. Se sobrarem tarefas, é porque uma espera pela outra em círculo.

Repare que uma `Task` não poderia conter outra `Task`, que conteria outra, sem fim. Conter a posição de outra não tem problema: é um número de tamanho fixo.

O programa funciona. O defeito aparece quando a lista muda. Você comprou café já moído, e a tarefa de moer saiu da lista. Acrescente esta linha antes de `run`:

```c
    _ = tasks.remove(1);
```

```console
$ grizzly run task-graph.grz
ferver água
lavar a xícara
2 tarefas presas num ciclo
```

Não houve erro de compilação nem trap, e a resposta está errada. Não existe ciclo nenhum. Ao remover a posição 1, a lista puxou as tarefas seguintes uma casa para trás, e os números guardados continuaram os mesmos. "Passar café" foi para a posição 1 e continua dependendo das posições 0 e 1, ou seja, de si mesma. "Servir" foi para a posição 2 e depende da posição 2.

Uma posição é um número como outro qualquer, e é esse o problema:

- nada impede somar 1 a ela, ou usá-la numa lista que não é a de tarefas;
- quando a lista muda, ela passa a indicar outro elemento, em silêncio;
- se a lista reaproveitasse a casa vazia em vez de puxar as outras, a posição antiga indicaria a tarefa nova que ocupou o lugar.

É o defeito do ponteiro solto do C, de volta com outro nome.

## Um pool e os seus handles

A biblioteca padrão tem um tipo feito para valores que apontam uns para os outros, o `Pool`. Ele guarda valores como uma lista, com duas diferenças. Um valor nunca muda de lugar enquanto está no pool. E, ao guardar um valor, o pool entrega um **handle**, do tipo `Id`, que é a única forma de chegar a ele.

```c
import std.pool: Id, Pool;
```

```c
    Pool<Task, 16> tasks = {};
    Id<Task> boil = try tasks.add({ .name = "ferver água" });
```

Um `Id<Task>` não é um número. Não aceita contas, não pode ser inventado, e só serve para um pool de `Task`. Com ele, `tasks[boil]` é a tarefa, para ler e para alterar.

Na struct, a lista de dependências passa a guardar handles:

```c
struct Task {
    str name;
    List<Id<Task>, 4> needs;
    bool done;
}
```

As funções mudam pouco. Onde havia `usize`, entra `Id<Task>`. Onde o laço percorria as posições, ele percorre `tasks.ids()`, um iterador com os handles dos valores que estão no pool:

```c
bool ready(const ref Pool<Task, 16> tasks, Id<Task> id) {
    for (need in tasks[id].needs) {
        if (!tasks[need].done) {
            return false;
        }
    }
    return true;
}

Id<Task>? next_ready(const ref Pool<Task, 16> tasks) {
    for (id in tasks.ids()) {
        if (!tasks[id].done && ready(tasks, id)) {
            return id;
        }
    }
    return none;
}

void run(ref Pool<Task, 16> tasks) {
    usize left = tasks.len;
    while (next_ready(tasks) is some id) {
        io.println("{}", tasks[id].name);
        tasks[id].done = true;
        left -= 1;
    }
    if (left > 0) {
        io.println("{left} tarefas presas num ciclo");
    }
}

void!list.Error link(ref Pool<Task, 16> tasks, Id<Task> task, Id<Task> need) {
    try tasks[task].needs.push(need);
}
```

A função `link` registra que uma tarefa depende de outra. Ela existe porque agora há dois tipos de erro em jogo, o do pool cheio e o da lista de dependências cheia, e a `main` junta os dois num enum, como no Capítulo 12:

```c
enum Error {
    Pool(pool.Error cause),
    List(list.Error cause),
}
```

```c
void!Error main() {
    Pool<Task, 16> tasks = {};
    Id<Task> boil = try tasks.add({ .name = "ferver água" });
    Id<Task> grind = try tasks.add({ .name = "moer café" });
    Id<Task> brew = try tasks.add({ .name = "passar café" });
    Id<Task> serve = try tasks.add({ .name = "servir" });
    _ = try tasks.add({ .name = "lavar a xícara" });

    try link(&tasks, brew, boil);
    try link(&tasks, brew, grind);
    try link(&tasks, serve, brew);

    run(&tasks);
}
```

A saída é a mesma do começo. Os handles têm nome, e `link(&tasks, brew, grind)` diz o que faz sem que você precise lembrar qual tarefa está em qual posição.

## Removendo uma tarefa

Repita a experiência. Remova a tarefa de moer antes de `run`:

```c
    _ = tasks.remove(grind);
```

**Gera trap**

```console
$ grizzly run task-graph.grz
ferver água
trap: handle at task-graph.grz:18
```

O defeito é o mesmo, e desta vez o programa não respondeu errado. Ele parou na linha 18, a que lê `tasks[need]`, e o tipo do trap, `handle`, diz o que houve: "passar café" ainda guarda o handle de uma tarefa que saiu do pool.

Um handle guarda, além da casa, o número da ocupação daquela casa. Quando um valor é removido, a casa muda de ocupação, e todo handle antigo deixa de combinar. Isso vale mesmo que outra tarefa venha a ocupar o lugar: o handle antigo nunca indica a tarefa nova.

Agora que o defeito ficou visível, a decisão é sua. Aqui, uma dependência que foi removida não precisa mais ser esperada. O método `has` diz se um handle ainda vale:

```c
        if (tasks.has(need) && !tasks[need].done) {
```

```console
$ grizzly run task-graph.grz
ferver água
passar café
servir
lavar a xícara
```

## Um ciclo de verdade

Handles permitem o que as referências não permitiam: duas tarefas que se apontam. Basta registrar a ligação depois que as duas existem. Diga que ferver a água depende de servir:

```c
    try link(&tasks, boil, serve);
```

```console
$ grizzly run task-graph.grz
lavar a xícara
3 tarefas presas num ciclo
```

Desta vez o ciclo existe: ferver espera servir, que espera passar, que espera ferver. O programa o encontrou sem nenhum cuidado especial, porque um ciclo de handles é só um conjunto de valores com números que se indicam. Nada fica congelado, e nada precisa existir antes de todo o resto.

## O programa completo

```c
import std.io;
import std.list: List;
import std.pool: Id, Pool;

enum Error {
    Pool(pool.Error cause),
    List(list.Error cause),
}

struct Task {
    str name;
    List<Id<Task>, 4> needs;
    bool done;
}

bool ready(const ref Pool<Task, 16> tasks, Id<Task> id) {
    for (need in tasks[id].needs) {
        if (tasks.has(need) && !tasks[need].done) {
            return false;
        }
    }
    return true;
}

Id<Task>? next_ready(const ref Pool<Task, 16> tasks) {
    for (id in tasks.ids()) {
        if (!tasks[id].done && ready(tasks, id)) {
            return id;
        }
    }
    return none;
}

void run(ref Pool<Task, 16> tasks) {
    usize left = tasks.len;
    while (next_ready(tasks) is some id) {
        io.println("{}", tasks[id].name);
        tasks[id].done = true;
        left -= 1;
    }
    if (left > 0) {
        io.println("{left} tarefas presas num ciclo");
    }
}

void!list.Error link(ref Pool<Task, 16> tasks, Id<Task> task, Id<Task> need) {
    try tasks[task].needs.push(need);
}

void!Error main() {
    Pool<Task, 16> tasks = {};
    Id<Task> boil = try tasks.add({ .name = "ferver água" });
    Id<Task> grind = try tasks.add({ .name = "moer café" });
    Id<Task> brew = try tasks.add({ .name = "passar café" });
    Id<Task> serve = try tasks.add({ .name = "servir" });
    _ = try tasks.add({ .name = "lavar a xícara" });

    try link(&tasks, brew, boil);
    try link(&tasks, brew, grind);
    try link(&tasks, serve, brew);

    _ = tasks.remove(grind);

    run(&tasks);
}
```

```console
$ grizzly run task-graph.grz
ferver água
passar café
servir
lavar a xícara
```

## Para experimentar

- Tente escrever `tasks[boil + 1]`. O que o compilador diz?
- Crie um segundo pool, `Pool<u32, 4> numbers`, e tente usar `boil` nele.
- Depois de remover `grind`, acrescente uma tarefa nova e confira com `tasks.has(grind)` que o handle antigo não passou a valer para ela.
- Em vez de ignorar a dependência removida, faça `ready` devolver `false` e veja o que `run` passa a dizer.
- Acrescente mais de quatro dependências à mesma tarefa. Qual erro chega à `main`, e o que o programa escreve ao terminar?
- Escreva `usize pending(const ref Pool<Task, 16> tasks)`, que conta as tarefas não feitas, usando `tasks.ids()` e o método `filter` do Capítulo 22.

## O que você fez

Neste capítulo você:

- viu por que uma referência não serve para valores que apontam uns para os outros;
- usou posições numa lista, e viu a resposta ficar errada em silêncio depois de uma remoção;
- guardou os valores num `Pool` e passou a chegar a eles por handles;
- viu um handle vencido virar um trap, em vez de indicar o valor errado;
- conferiu um handle com `has` antes de usá-lo;
- montou um ciclo de valores, e o programa o encontrou.

O Capítulo 24 explica os pools por inteiro: como um handle é feito, quanto custa conferi-lo, que outras estruturas se constroem assim, e como um tipo diz o que precisa acontecer quando um valor seu deixa de existir.
