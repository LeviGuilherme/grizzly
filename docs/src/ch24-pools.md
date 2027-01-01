# Pools, handles e recursos

> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 24 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 23](ch23-task-graph.md) você guardou tarefas num pool e chegou a elas por handles.
>
> **Você precisa de:** as referências do [Capítulo 6](ch06-dono-unico.md) e as coleções e os alocadores do [Capítulo 16](ch16-colecoes.md).
>
> **Neste capítulo.** Os pools, os handles, as estruturas ligadas, e o que acontece quando um valor deixa de existir, com `Drop` e `Linear`.
>
> **Depois.** O [Capítulo 25](ch25-sensor-pipeline.md) cria as primeiras tarefas que rodam ao mesmo tempo, com um grupo que declara `Linear`.
>
> **Termos.** Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Um *modelo de linguagem* é um programa que lê um texto e escreve a continuação dele. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte III](parte-3.md).

No Capítulo 23 você declarou um pool, guardou tarefas nele e chegou a elas por handles. Este capítulo explica o que é cada peça, quanto custa, e que estruturas se constroem com elas. A segunda metade trata de um assunto vizinho: o que acontece quando um valor deixa de existir, e como um tipo participa disso.

## Pools

Um **pool** é um conjunto de valores do mesmo tipo, em que cada valor tem um lugar que não muda. A forma mais comum tem capacidade fixa e é declarada fora das funções:

```c,grizzly
pool Tasks : Task[16];
```

A declaração cria três coisas de uma vez: o pool `Tasks`, o tipo de handle `Tasks.Id` e o tipo de erro `Tasks.Error`. O pool existe uma vez só, do começo ao fim do programa, e começa vazio. A capacidade é uma constante, de 1 a 65.536. A memória dele é reservada na compilação, fora da pilha, e nunca é pedida a um alocador.

| Operação | O que faz |
| --- | --- |
| `Tasks.add(value)` | Guarda o valor e devolve o handle, ou `Tasks.Error.Full` |
| `Tasks[id]` | O valor, para ler ou alterar. Um handle vencido é um trap |
| `Tasks.has(id)` | Diz se o handle ainda vale |
| `Tasks.find(id)` e `Tasks.edit(id)` | Uma referência ao valor, `const ref? Task` ou `ref? Task`, que é `none` se o handle venceu, em vez de um trap |
| `Tasks.remove(id)` | Retira o valor e o devolve, ou `none` se o handle já venceu |
| `Tasks.ids()` | Um iterador com os handles dos valores presentes |
| `Tasks.len()` e `Tasks.cap()` | Quantos valores há, e quantos cabem |
| `Tasks.clear()` | Retira todos os valores |

Um pool segue as regras de visibilidade dos módulos. Com `pub pool`, outros módulos o importam pelo nome, como um tipo: `import scheduler: Tasks;`.

### Por que o pool tem nome

Uma lista é um valor: você cria quantas quiser, passa para funções, guarda em structs. Um pool é diferente de propósito. Ele existe uma vez, e é o nome dele que dá o tipo aos handles.

Essa é a garantia central. Um `Tasks.Id` só pode ter saído de `Tasks`, porque não há outro pool com esse tipo de handle. Dois pools que guardam o mesmo tipo de valor têm handles incompatíveis, e trocar um pelo outro é um erro de compilação, como você viu no Capítulo 23. Se o pool fosse um valor comum, dois pools do mesmo tipo aceitariam os handles um do outro, e o engano só apareceria como um dado errado.

A consequência prática é agradável: as funções não recebem o pool como parâmetro. Quem tem um `Tasks.Id` já sabe onde procurar.

Um pool declarado assim existe uma vez no programa e tem um tamanho escolhido na compilação. Isso serve à maior parte dos programas, e a todos os de microcontrolador. As duas seções seguintes tratam dos casos em que não serve: quando não há um limite razoável, e quando cada valor de um tipo precisa do seu próprio pool.

### Pools que crescem

A árvore de um documento, o grafo lido de um arquivo, os nós que um compilador cria: nesses casos o tamanho só se conhece com o programa rodando. Um pool sem número entre os colchetes cresce conforme a necessidade, e diz de onde vem a memória:

```c,grizzly
pool Nodes : Node[] in mem.heap;
```

Tudo o mais é igual: `Nodes.add`, `Nodes[id]`, `Nodes.remove`. O `add` só falha quando a memória acaba, com `Nodes.Error.OutOfMemory`.

Aqui aparece uma vantagem dos handles sobre os ponteiros. Quando o pool cresce, os valores mudam de lugar na memória, e os handles continuam valendo, porque guardam a casa e não o endereço. Em C e em C++, crescer um vetor invalida todo ponteiro para dentro dele, e esse é um defeito clássico. Uma referência obtida com `Nodes[id]` não sobrevive a um `add`, e isso o compilador já recusa, pela regra do Capítulo 6.

Num pool que cresce, o handle continua com oito bytes, divididos de outro modo: 32 bits para a casa e 32 para a ocupação. Cabem mais de quatro bilhões de valores.

O alocador de um pool de módulo precisa durar o programa inteiro, e por isso é o `mem.heap`. Num alvo sem sistema operacional, só os pools de capacidade fixa existem.

### Um pool por valor

Às vezes um pool só não basta. Um editor com vários documentos abertos quer liberar os nós de um documento de uma vez, quando ele fecha. Um servidor quer que cada conexão tenha os seus dados, para que duas tarefas não disputem o mesmo pool. Nesses casos, o pool é declarado dentro de uma struct:

```c,grizzly
struct Document {
    pool Nodes : Node[] in mem.heap;
    Nodes.Id? root;

    void!Nodes.Error add_child(ref Document doc, Nodes.Id parent, Node child) {
        Nodes.Id id = try doc.Nodes.add(child);
        doc.Nodes[parent].last_child = id;
    }
}
```

Cada `Document` tem o seu pool, que nasce e acaba com ele. O acesso passa pelo valor, `doc.Nodes[id]`, e as funções que mexem nos nós recebem o documento. Fora da struct, o tipo do handle se escreve `Document.Nodes.Id`.

O alocador depois do `in` é uma constante, como o `mem.heap`, ou um campo da própria struct. Com um campo, quem cria o valor escolhe de onde vem a memória:

```c,grizzly
struct Session {
    const ref dyn mem.Allocator memory;
    pool Messages : Message[] in memory;
    pool Files : File[8];
}
```

Ao criar uma `Session`, dê o alocador e deixe os pools de fora: `{ .memory = arena }`. Um pool sempre nasce vazio. O pool de struct também pode ter capacidade fixa, como `Files`, e então os valores moram dentro da struct. Só uma struct com parâmetros de tipo, do Capítulo 17, não pode ter um pool.

A garantia dos handles muda de natureza, e convém saber como. Dois documentos têm handles do mesmo tipo, e o compilador não distingue um do outro. Por isso o handle de um pool de struct carrega também o número do pool de onde saiu, e ocupa dezesseis bytes. Usar num documento o handle de outro é um trap `handle`: o engano não passa, mas é pego ao rodar, e não na compilação.

| | Pool de módulo | Pool de struct |
| --- | --- | --- |
| Quantos existem | Um | Um por valor da struct |
| Quem recebe o pool | Ninguém, o nome basta | As funções recebem o valor |
| Handle de outro pool | Erro de compilação | Trap `handle` |
| Tamanho do handle | 8 bytes | 16 bytes |
| Entre tarefas | Uma tarefa altera por vez | Cada tarefa pode ser dona do seu |

Uma struct com um pool não é copiada, só movida, como as que têm `Drop`. Comece pelo pool de módulo, que é mais simples e pega mais na compilação, e passe para o de struct quando precisar de vários.

### Um exemplo pronto: JSON de formato livre

O Capítulo 32 mostra como `std.json` lê e escreve uma struct cujos campos você conhece. Há casos em que o formato só se conhece com o programa rodando: a configuração de um plugin, a resposta de um serviço, os argumentos que um modelo de linguagem escolheu para uma ferramenta. Para esses, o módulo entrega o texto como uma árvore, e a árvore é um `json.Document`, uma struct com um pool por dentro:

```c,grizzly
import std.io;
import std.json;
import std.mem;

void!json.Error describe(str text) {
    json.Document doc = try json.parse(text, mem.heap);
    json.Id root = doc.root();

    if (doc.get(root, "tool") is some tool) {
        if (doc.text(tool) is some name) {
            io.println("ferramenta: {name}");
        }
    }
    if (doc.get(root, "args") is some args) {
        for (key in doc.keys(args)) {
            io.println("argumento: {key}");
        }
    }
}
```

Com o texto `{"tool": "search", "args": {"query": "urso", "limit": 5}}`, a função escreve:

```console
ferramenta: search
argumento: query
argumento: limit
```

| Operação | O que devolve |
| --- | --- |
| `json.parse(text, alloc)` | O documento, ou um `json.Error` com a linha e a coluna do defeito |
| `doc.root()` | O handle do valor de fora |
| `doc.kind(id)` | O que há ali: `Null`, `Bool`, `Number`, `Text`, `List` ou `Object` |
| `doc.get(id, key)` e `doc.at(id, i)` | O handle de um campo ou de uma posição, ou `none` |
| `doc.keys(id)` e `doc.items(id)` | Iteradores sobre os nomes de um objeto e os valores de uma lista |
| `doc.text(id)`, `doc.number(id)`, `doc.bool(id)` | O valor, ou `none` se ali há outra coisa |
| `json.write(&out, doc, id)` | O texto de volta |

Um `json.Id` é um handle, com tudo o que este capítulo disse sobre handles. Os nós são liberados juntos quando o documento sai de escopo, e nenhum fica para trás.

Texto que vem de fora pode ser hostil, e o módulo foi desenhado para isso. A memória do documento vem do alocador que você passou: com uma arena de tamanho fixo, um texto enorme termina em `json.Error.Full`, e não num programa sem memória. E os valores aninhados têm um limite de profundidade, de 64 níveis se você não disser outro, para que mil colchetes abertos sejam um erro, e não um estouro de pilha.

## Handles

Um handle é um valor pequeno, de oito bytes, que se copia como um número. Por dentro ele tem duas partes:

| Parte | Tamanho | O que guarda |
| --- | --- | --- |
| Casa | 16 bits | A posição do valor no pool |
| Ocupação | 48 bits | Um número que sobe cada vez que a casa é ocupada e cada vez que é esvaziada |

O pool guarda, para cada casa, o número da ocupação atual. `Tasks[id]` compara os dois números. Se forem iguais, o handle indica o valor que está lá. Se forem diferentes, o valor que o handle indicava já saiu, e o acesso é um trap do tipo `handle`.

Quando um valor é removido, o número da casa sobe. Todos os handles antigos param de combinar no mesmo instante, sem que o pool precise saber quantos são ou onde estão. Uma casa que chegasse à última ocupação possível seria aposentada, para que um handle antigo nunca voltasse a valer. Com 48 bits isso não acontece na prática: uma casa reusada um milhão de vezes por segundo levaria quatro anos e meio para se esgotar. Um equipamento que fica ligado por anos não perde lugares do pool com o tempo.

O que um handle não faz é tão importante quanto o que faz:

- Não aceita contas. `id + 1` não compila.
- Não é criado a partir de um número. Um handle só nasce em `add`.
- Não tem valor zerado:

**Não compila**

```c,grizzly
Tasks.Id first = {};
```

```console
error[E0212]: `Tasks.Id` has no zero value
 --> exemplo.grz:1:18
  |
1 | Tasks.Id first = {};
  |                  ^^ a handle only comes from `Tasks.add`
  help: for a handle that may be missing, use `Tasks.Id?` and `none`
```

- Não congela o pool. Um handle é um valor, e não uma referência. Guardá-lo não impede ninguém de alterar, acrescentar ou remover.

Esse último ponto é o que separa um handle de uma referência, e o que permite os ciclos. O preço é que a validade deixa de ser provada na compilação e passa a ser conferida ao rodar.

O zero que nenhum handle usa tem uma serventia: ele é o `none`. `Tasks.Id?` ocupa os mesmos oito bytes de `Tasks.Id`, e um nó que aponta para dois vizinhos gasta dezesseis bytes com eles, haja vizinho ou não. Quando um `take` deixa um handle zerado, ele também é o `none`, se virar um `Tasks.Id?`.

### Quanto custa conferir

Uma comparação entre dois números, a cada acesso. Em três situações nem isso:

| Situação | Conferência |
| --- | --- |
| O programa nunca remove valores daquele pool | Nenhuma: todo handle vale para sempre |
| O handle veio de `Tasks.ids()`, dentro do laço | Nenhuma: o iterador só entrega handles válidos |
| O handle acabou de ser conferido com `has`, e o pool não mudou desde então | Nenhuma |

A primeira linha merece atenção. Tarefas, temporizadores e conexões de um equipamento costumam ser criados na partida e durar para sempre. Para um pool assim, o compilador vê que não existe nenhum `remove` nem `clear`, e `Tasks[id]` vira um acesso direto a um array.

### Pools e referências

`Tasks[id]` é um lugar, como `items[i]`. Dá para ler, alterar e emprestar com `&`. Valem as duas regras de sempre, e o pool conta como uma variável: enquanto houver uma referência para dentro dele, ele não pode mudar por outro caminho.

**Não compila**

```c,grizzly
void clear_done() {
    for (id in Tasks.ids()) {
        if (Tasks[id].done) {
            _ = Tasks.remove(id);
        }
    }
}
```

```console
error[E0501]: `Tasks` is changed while a reference to it is still in use
 --> exemplo.grz:4:17
  |
4 |             _ = Tasks.remove(id);
  |                 ^^^^^ `Tasks` is changed here
  note: the `for` on line 2 uses `Tasks` until line 6
```

O iterador está percorrendo o pool, e a remoção o alteraria no meio do caminho. A correção é a de qualquer coleção: juntar primeiro, alterar depois.

```c,grizzly
void!list.Error clear_done() {
    List<Tasks.Id, 16> done = {};
    try done.add_all(Tasks.ids().filter(id => Tasks[id].done));
    for (id in done) {
        _ = Tasks.remove(id);
    }
}
```

O que o laço não deixa mudar é **quais** valores existem. Alterar um valor que continua no lugar não atrapalha o iterador, e por isso é permitido:

```c,grizzly
void finish_all() {
    for (id in Tasks.ids()) {
        Tasks[id].done = true;
    }
}
```

O pool não é passado como argumento, e mesmo assim a regra vale de uma função para outra. Na assinatura de cada função, o compilador anota os pools que ela altera. Você não escreve essa anotação, e nem por isso ela fica escondida. `grizzly doc` a mostra na página de cada função, e o editor a mostra quando você para sobre o nome:

```text
void!list.Error clear_done()
  changes Tasks
```

Quando existe uma referência em uso para dentro de um pool, chamar uma função que altera esse pool é o erro `E0501`. Dentro de um laço sobre `ids()`, só é erro chamar uma função que acrescenta ou remove valores, e a anotação distingue as duas coisas: `changes Tasks` para quem acrescenta ou remove, e `edits Tasks` para quem só altera os valores que já estão lá.

Há um caso em que o compilador não sabe qual função vai rodar: a chamada de um `fn` guardado num campo, ou de um `dyn`. Ele supõe então que qualquer pool pode mudar. Quem declara o campo pode prometer menos, com um atributo:

```c,grizzly
struct Rule {
    str name;
    @pure bool fn(Tasks.Id) test;
    @changes(Later) void fn(Tasks.Id) act;
}
```

`@pure` promete que a função não altera pool nenhum, e `@changes(Later)` que ela só altera os pools da lista. Os dois servem também numa função de interface. O compilador confere a promessa em cada função guardada ali.

`Tasks[id]` para o programa com um trap quando o handle venceu. Quando um handle vencido é um caso esperado, e não um defeito, `find` e `edit` devolvem uma referência opcional, como a busca de um `Map` no Capítulo 16. Valem as mesmas regras: enquanto a referência está em uso, o pool não muda por outro caminho.

```c,grizzly
if (Tasks.edit(id) is some task) {
    task.done = true;
}
```

Há uma restrição no outro sentido. Um pool vive o programa inteiro, e por isso um valor guardado nele não pode conter uma referência para algo que dura menos:

**Não compila**

```c,grizzly
void!Tasks.Error add_typed() {
    u8[32] buffer = {};
    str name = io.ask_str("tarefa: ", &buffer);
    _ = try Tasks.add({ .name = name });
}
```

```console
error[E0504]: a value stored in the pool `Tasks` holds a reference to `buffer`, which ends with the function
 --> exemplo.grz:4:23
  |
4 |     _ = try Tasks.add({ .name = name });
  |                       ^^^^^^^^^^^^^^^^ `name` refers to `buffer`
  help: keep the text itself in the value, in a `Text<16>` field
```

Um `str` que vem de um texto escrito no programa pode ser guardado, porque esse texto existe do começo ao fim. Era o caso dos nomes das tarefas do Capítulo 23.

## Estruturas ligadas

Com handles se constrói tudo o que em C se faz com ponteiros entre nós.

Uma lista ligada tem, em cada valor, o handle do seguinte. O handle é opcional, porque o último não tem seguinte:

```c,grizzly
pool Timers : Timer[16];

struct Timer {
    u32 wake_at;
    Timers.Id? next;
}

void insert_sorted(ref Timers.Id? head, Timers.Id timer) {
    Timers.Id? prev = none;
    Timers.Id? cur = head;
    while (cur is some c && Timers[c].wake_at <= Timers[timer].wake_at) {
        prev = c;
        cur = Timers[c].next;
    }
    Timers[timer].next = cur;
    if (prev is some p) {
        Timers[p].next = timer;
    } else {
        head = timer;
    }
}
```

A função põe um temporizador na lista, mantendo a ordem de despertar. Ela tem a forma da versão em C, com `none` no lugar do ponteiro nulo. A diferença é que o compilador exige o `is some` antes de cada passo, e um handle de um temporizador já removido é um trap, não uma leitura de memória alheia.

As outras formas seguem o mesmo desenho:

| Estrutura | Campos de ligação |
| --- | --- |
| Lista duplamente ligada | `Nodes.Id? prev` e `Nodes.Id? next` |
| Árvore | `Nodes.Id? parent` e os handles dos filhos |
| Grafo | Uma lista de handles, como as dependências do Capítulo 23 |

Uma árvore em que o filho conhece o pai é um ciclo de dois valores. Com referências ela não pode ser escrita. Com handles não há nada de especial nela.

### Quando usar o quê

| Você tem | Use |
| --- | --- |
| Valores lado a lado, percorridos em ordem | Array, `List` |
| Valores encontrados por uma chave | `Map` |
| Muitos valores de vida curta, descartados juntos | Arena |
| Valores que se indicam, ou que entram e saem enquanto outros os citam | `pool` |

## Quando um valor deixa de existir

No Capítulo 6 você viu que todo valor tem um dono, e que o valor acaba quando o dono acaba. Para um número, acabar é não fazer nada. Para um arquivo aberto, é fechar. Falta ver como um tipo diz o que precisa acontecer.

### `Drop`

Um tipo que declara a interface `Drop` tem um método chamado pelo compilador no momento em que um valor seu deixa de existir:

```c,grizzly
void main() {
    Guard first = { .name = "a" };
    Guard second = { .name = "b" };
    io.println("trabalhando");
}

struct Guard : Drop {
    str name;

    void drop(ref Self guard) {
        io.println("fim de {guard.name}");
    }
}
```

```console
$ grizzly run exemplo.grz
trabalhando
fim de b
fim de a
```

Ninguém chamou `drop`. O compilador pôs as chamadas no fim da `main`, na ordem inversa das declarações, como faz com o `defer`. É assim que `fs.File` fecha o arquivo, e é por isso que você nunca escreveu um `close`.

O `drop` roda em todo lugar em que um valor acaba:

- no fim do bloco em que a variável foi declarada, inclusive quando a função sai antes, com `return` ou `try`;
- quando a variável recebe outro valor, para o valor antigo;
- quando o valor é removido de uma lista ou de um pool e ninguém fica com ele, ou quando a coleção inteira acaba;
- para cada campo de uma struct, depois do `drop` da própria struct, do último para o primeiro;
- para cada elemento de um array ou de uma coleção, do primeiro para o último;
- quando a `main` termina, para os valores que ainda estão nos pools de módulo.

Um valor que mudou de dono não acaba ali. Quem o recebeu é que passa a responder por ele, e o `drop` roda uma vez só, no fim do último dono.

Um tipo com `Drop` é um **recurso**. Ele é movido, e nunca copiado, pela razão do Capítulo 6: duas cópias seriam dois `drop` para a mesma coisa. Também não dá para tirar um campo de dentro dele, porque o `drop` ainda vai precisar do valor inteiro. Quem chama o `drop` é só o compilador.

Como o `drop` pode ler tudo o que o valor alcança, uma referência guardada num valor com `Drop` conta como em uso até ele acabar. O que ela indica não pode mudar nem acabar antes, e por isso é declarado antes do valor.

Um valor sem nome, como o `make()` de `show(make())`, acaba com o bloco em que foi criado, depois das variáveis.

Um trap não roda nenhum `drop`, como não roda nenhum `defer`. O programa para onde está. A exceção são as tarefas dos grupos supervisionados, do Capítulo 26.

### `Drop` ou `defer`

Os dois servem para o mesmo fim, e a escolha depende de quem deve lembrar. O `defer` é escrito por quem usa, a cada uso. O `Drop` é escrito uma vez, por quem fez o tipo, e não pode ser esquecido. Use `defer` para um cuidado que só aquele trecho tem. Quando o cuidado pertence ao tipo, ponha-o no tipo.

### O lugar vazio

No Capítulo 18 você viu `take`, que retira um valor de um lugar e deixa o lugar zerado. Com recursos aparece uma pergunta: o que é um arquivo zerado, e o que acontece quando o array que o guardava acabar?

Cada valor de um tipo com `Drop` carrega um byte a mais, que diz se ele está vivo. `take` o desliga no lugar de onde o valor saiu, e um lugar em que ninguém ainda pôs um valor, como os de um `Guard[4]` criado com `{}`, já nasce com ele desligado. Num lugar vazio:

- o `drop` não roda para um lugar vazio, e portanto nada é liberado duas vezes;
- usar o lugar é um trap do tipo `empty`;
- pôr um valor nele, com `=`, faz dele um lugar comum outra vez.

A conferência antes de cada uso só existe nos programas que deixam algum lugar vazio. Nos outros, o compilador sabe que todo lugar tem um valor, e não gera nada.

Um handle não precisa do byte: zerado, ele nunca combina com casa nenhuma, e usá-lo é o trap `handle`. Já um valor `fn` nunca é nulo, como você viu no Capítulo 22, e por isso o `take` de um deles não compila. Com qualquer outro tipo o `take` serve, e a `Queue<T, N>` do Capítulo 17 pode guardar valores com `Drop`.

### Um handle com dono

As duas metades deste capítulo se encontram aqui. Um handle é um valor comum, e pode ser copiado e esquecido. Quando uma tarefa deve sair do pool junto com quem a criou, um tipo com `Drop` cuida disso:

```c,grizzly
struct Job : Drop {
    Tasks.Id id;

    void drop(ref Self job) {
        _ = Tasks.remove(job.id);
    }
}
```

Um `Job` é o dono da tarefa. Ele não é copiado, e quando acaba, a tarefa sai do pool. Os outros handles para a mesma tarefa vencem nesse instante, e quem tentar usá-los recebe o trap.

### `Linear`

O `Drop` garante que algo acontece quando um valor é esquecido. Há casos em que esquecer é o defeito. Uma transferência de dinheiro que foi iniciada precisa ser confirmada ou cancelada, e não existe uma escolha certa para fazer em silêncio.

Um tipo que declara a interface `Linear` tem valores que não podem ser simplesmente abandonados. Cada um precisa ser entregue a um método do próprio tipo que o receba por valor:

```c,grizzly
struct Transfer : Linear {
    u32 amount;

    Transfer begin(u32 amount) {
        return { .amount = amount };
    }

    void commit(Transfer transfer) {
        io.println("enviado: {transfer.amount}");
    }

    void cancel(Transfer transfer) {
        io.println("cancelado");
    }
}
```

`commit` e `cancel` recebem a `Transfer` por valor, e é dentro deles que ela acaba. Em qualquer outro lugar, deixar uma `Transfer` para trás é um erro de compilação, inclusive num caminho que você talvez não tenha visto:

**Não compila**

```c,grizzly
void!Error pay(u32 amount) {
    Transfer transfer = Transfer.begin(amount);
    try check_balance(amount);
    transfer.commit();
}
```

```console
error[E0510]: `transfer` must be consumed, and this `try` can leave the function before that
 --> exemplo.grz:3:5
  |
3 |     try check_balance(amount);
  |     ^^^ the function may return here
  note: `Transfer` declares `Linear`
  help: handle the error and call `transfer.cancel()` before leaving
```

O `try` de `check_balance` pode sair da função com a transferência aberta. O compilador exige uma decisão para esse caminho:

```c,grizzly
    try check_balance(amount) else {
        transfer.cancel();
        return Error.NoFunds;
    }
    transfer.commit();
```

| | Tipo comum | Com `Drop` | Com `Linear` |
| --- | --- | --- | --- |
| Pode ser copiado | Sim, se os campos puderem | Não | Não |
| Ao ser esquecido | Nada acontece | O `drop` roda | Erro de compilação |
| Serve para | Dados | Recursos com uma limpeza óbvia | Operações que exigem uma decisão |

`Linear` não exige função nenhuma, como `Zero` e `Copy`: é uma promessa que o compilador confere. Um tipo não pode declarar `Linear` e `Drop` juntos, porque as duas coisas se contradizem.

Para conferir a promessa, o compilador precisa saber sempre onde o valor está. Por isso um valor `Linear` fica numa variável, num parâmetro, no resultado de uma função ou num campo de outro tipo `Linear`. Ele não entra em arrays, listas, mapas, pools nem opcionais, e não é o `T` de um molde. Entregá-lo a outra função, ou devolvê-lo, passa a obrigação adiante.

## No C gerado

Um pool vira dois arrays estáticos, um com os valores e outro com os números de ocupação. Um handle vira um número de 64 bits, com a casa nos 16 bits de baixo e a ocupação nos outros 48:

```c
typedef struct {
    uint64_t bits;
} app_Tasks_Id;

static app_Task app_Tasks_items[16];
static uint64_t app_Tasks_uses[16];

static inline app_Task *app_Tasks_at(app_Tasks_Id id) {
    uint16_t slot = (uint16_t)id.bits;
    if (app_Tasks_uses[slot] != id.bits >> 16) {
        grz_trap(GRZ_TRAP_HANDLE);
    }
    return &app_Tasks_items[slot];
}
```

Os números de ocupação começam em 0. Um número ímpar é uma casa com um valor, e um número par, uma casa vazia. É por isso que um handle zerado nunca combina. Uma chamada a `drop` é uma chamada de função comum, posta pelo compilador no fim do bloco. Não há coletor de lixo, contador de referências nem tabela de objetos vivos.

## Resumo

- `pool Nome : Tipo[N];` declara um pool, que existe uma vez no programa, com capacidade fixa e memória reservada na compilação.
- `pool Nome : Tipo[] in mem.heap;` declara um pool que cresce. Os handles continuam valendo quando ele cresce.
- Um pool declarado dentro de uma struct existe uma vez por valor. O handle de outro valor é um trap `handle`. O `json.Document`, que guarda um JSON de formato livre, é uma struct assim.
- O handle `Nome.Id` pertence ao pool. Ele não aceita contas, não tem valor zerado e não serve em outro pool.
- Um handle tem a casa e o número da ocupação. Um handle vencido é o trap `handle`, e `has` confere antes.
- A conferência é uma comparação, dispensada quando o pool nunca perde valores ou quando o handle vem do iterador.
- Um pool segue as regras das referências como uma variável, e os seus valores só guardam referências que duram o programa inteiro.
- Estruturas ligadas e com ciclos usam handles opcionais no lugar de ponteiros.
- Dentro de um laço sobre `ids()`, os valores podem mudar, e só acrescentar e remover é recusado.
- `Drop` dá a um tipo um método chamado quando o valor acaba. O tipo passa a ser um recurso, que é movido. O que ainda está nos pools acaba com a `main`.
- Um lugar esvaziado com `take` não roda `drop`, e usá-lo é o trap `empty`.
- Um tipo que declara `Linear` não pode ser esquecido: precisa ser entregue a um método do tipo que o receba por valor.

Você tem agora todas as peças para um programa de uma tarefa só. No Capítulo 25 você vai escrever o `sensor-pipeline`, em que um trecho do programa produz leituras e outro as consome ao mesmo tempo, em threads diferentes.
