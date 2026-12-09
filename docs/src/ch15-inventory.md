# Um controle de estoque

Todos os programas até aqui sabiam, na compilação, quanto espaço iam usar: a fila do Capítulo 7 tinha 8 posições, e o `buffer` de leitura, 64 bytes. Muitos programas não têm esse luxo. Um controle de estoque não sabe quantos itens a pessoa vai cadastrar.

Nesta prática você vai escrever o `inventory`, que lê itens e quantidades até a pessoa cansar e depois mostra o estoque. Para isso vai usar duas peças da biblioteca padrão: uma **lista**, que cresce conforme recebe valores, e uma **arena**, que é de onde a lista tira a memória. O Capítulo 16 explica as duas em detalhe.

```console
$ grizzly run inventory.grz
item: parafuso
quantidade: 100
item: porca
quantidade: 250
item: parafuso
quantidade: 50
item: 
parafuso: 150
porca: 250
2 itens, 400 unidades
```

## De onde vem a memória

Uma lista que cresce precisa de memória para crescer. Em C, essa memória vem de `malloc`, que a busca em algum lugar que o programa não vê, e a devolução fica por conta de quem programa. Em Grizzly nenhuma memória aparece sem que o programa diga de onde ela vem. Quem fornece memória é um **alocador**, e toda coleção é criada a partir de um.

O alocador mais simples é a **arena**. Ela recebe um bloco de memória e o distribui em pedaços, um depois do outro. Crie `inventory.grz` e comece assim:

```c
import std.io;
import std.list;
import std.mem;

void main() {
    u8[1024] space = {};
    mem.Arena arena = mem.arena(&space);
}
```

`space` é um array comum de 1024 bytes. `mem.arena(&space)` cria uma arena sobre ele: a partir daqui, é a arena que administra esses bytes. O `&` você já conhece, e diz que a arena vai escrever em `space`.

Repare no que não existe neste programa. Não há uma área de memória escondida, nem um pedido ao sistema operacional. Toda a memória que o `inventory` vai usar está nesse array, à vista, com um tamanho que você escolheu. O mesmo programa roda num microcontrolador que não tem sistema operacional nenhum.

## Uma lista

Uma `List<T>` é uma sequência de valores do tipo `T` que cresce quando recebe mais um. O tipo dos elementos vai entre `<` e `>`: uma `List<u32>` guarda números, e uma `List<Item>` guarda itens.

```c
struct Item {
    str name;
    u32 quantity;
}
```

```c
    list.List<Item> items = list.new(arena);
```

`list.new(arena)` cria uma lista vazia que vai buscar memória em `arena`. Ela é usada quase como um array:

| Escrita | O que faz |
| --- | --- |
| `items.push(item)` | Acrescenta um valor no fim |
| `items.len` | Quantos valores há |
| `items[i]` | O valor da posição `i`, com a mesma verificação de limites dos arrays |
| `for (item in items)` | Percorre os valores |

## A primeira versão

Com isso dá para escrever o programa inteiro:

```c
import std.io;
import std.list;
import std.mem;

struct Item {
    str name;
    u32 quantity;
}

void main() {
    u8[1024] space = {};
    mem.Arena arena = mem.arena(&space);
    list.List<Item> items = list.new(arena);
    u8[32] buffer = {};

    while (true) {
        str name = io.ask_str("item: ", &buffer);
        if (name.len == 0) {
            break;
        }
        u32 quantity = io.ask_u32("quantidade: ");

        Item item = { .name = name, .quantity = quantity };
        items.push(item);
    }

    for (item in items) {
        io.println("{}: {}", item.name, item.quantity);
    }
}
```

**Não compila**

```console
$ grizzly run inventory.grz
error[E0604]: this call can fail with `mem.Error`, and the error is not handled
 --> inventory.grz:24:9
  note: use `try` to pass the error on, or handle it with `try ... else`, `is` or `switch`
error[E0501]: `buffer` is changed while a reference to it is still in use
 --> inventory.grz:17:41
  note: `items` has held a reference to `buffer` since line 24
  note: `items` is used again on line 24
```

São dois erros, e os dois apontam defeitos de verdade.

## A memória pode acabar

O primeiro erro é o do Capítulo 11. Acrescentar um item pode exigir mais memória, e a arena tem 1024 bytes. Quando eles acabam, `push` não tem o que fazer, e devolve um erro: o tipo dela é `void!mem.Error`.

Em C, `malloc` devolve um ponteiro nulo quando a memória acaba, e esquecer de testá-lo é um dos defeitos mais comuns da linguagem. Aqui o esquecimento não compila. Como você viu no Capítulo 12, há mais de uma saída. Para o `inventory`, a melhor é avisar e parar de ler:

```c
        try items.push(item) else {
            io.println("sem memória para {}", name);
            break;
        }
```

## O nome precisa de um lugar

O segundo erro é mais sutil, e é o mesmo que o compilador barrou no Capítulo 5.

`name` não é um texto. É uma referência para os bytes que estão em `buffer`. O `Item` da linha 23 guarda essa referência, e a lista guarda o item. Na volta seguinte do laço, `io.ask_str` escreve o novo nome por cima do antigo, no mesmo `buffer`. Se o programa compilasse, todos os itens da lista apontariam para o mesmo lugar, e todos teriam o nome do último item digitado.

Em C, este programa compila, roda, e mostra um estoque em que tudo se chama igual. Aqui o compilador acompanhou a referência de `name` até dentro da lista e recusou.

A solução é dar a cada nome um lugar que seja dele. A própria arena serve: `arena.copy(name)` reserva um pedaço do tamanho do texto, copia os bytes para lá e devolve uma referência para a cópia.

```c
        str kept = try arena.copy(name) else {
            io.println("sem memória para {}", name);
            break;
        }
        Item item = { .name = kept, .quantity = quantity };
```

Agora `kept` é uma referência para bytes da arena, e não de `buffer`. O `buffer` pode ser reescrito à vontade, e o nome guardado fica onde está enquanto a arena existir. Como a cópia também consome memória, ela também pode falhar, e também exige um `try`.

Um detalhe: nem `list.new(arena)` nem `arena.copy(name)` levam `&`. Uma arena é feita para ser compartilhada por tudo o que tira memória dela, e pedir um pedaço não muda nada que outro usuário da arena possa ver. O Capítulo 16 volta a esse ponto.

## Somar o que já existe

Falta um comportamento: quando a pessoa digita um item que já está no estoque, a quantidade deve ser somada, em vez de aparecer uma segunda linha. Para isso o programa precisa procurar o nome na lista:

```c
usize? find(const ref list.List<Item> items, str name) {
    for (i in 0..items.len) {
        if (items[i].name == name) {
            return i;
        }
    }
    return none;
}
```

A função devolve a posição do item, ou `none`. Uma lista é passada a uma função como qualquer outro valor: com `const ref` para ler, com `ref` para alterar.

O `==` entre dois `str` compara os textos, byte por byte, e não os endereços. Dois textos iguais guardados em lugares diferentes são iguais.

No laço, a busca vem antes da cópia. Assim um nome repetido não gasta memória:

```c
        if (items.find(name) is some i) {
            items[i].quantity += quantity;
            continue;
        }
```

## O programa completo

```c
import std.io;
import std.list;
import std.mem;

struct Item {
    str name;
    u32 quantity;
}

usize? find(const ref list.List<Item> items, str name) {
    for (i in 0..items.len) {
        if (items[i].name == name) {
            return i;
        }
    }
    return none;
}

void report(const ref list.List<Item> items) {
    u32 total = 0;
    for (item in items) {
        io.println("{}: {}", item.name, item.quantity);
        total += item.quantity;
    }
    io.println("{} itens, {} unidades", items.len, total);
}

void main() {
    u8[1024] space = {};
    mem.Arena arena = mem.arena(&space);
    list.List<Item> items = list.new(arena);
    u8[32] buffer = {};

    while (true) {
        str name = io.ask_str("item: ", &buffer);
        if (name.len == 0) {
            break;
        }
        u32 quantity = io.ask_u32("quantidade: ");

        if (items.find(name) is some i) {
            items[i].quantity += quantity;
            continue;
        }

        str kept = try arena.copy(name) else {
            io.println("sem memória para {}", name);
            break;
        }
        Item item = { .name = kept, .quantity = quantity };
        try items.push(item) else {
            io.println("sem memória para {}", name);
            break;
        }
    }

    items.report();
}
```

Faça o teste do começo do capítulo. Depois troque o tamanho de `space` para 128 e cadastre vários itens:

```console
$ grizzly run inventory.grz
item: parafuso
quantidade: 100
item: porca
quantidade: 250
item: arruela
quantidade: 30
item: rebite
quantidade: 12
item: prego
quantidade: 500
sem memória para prego
parafuso: 100
porca: 250
arruela: 30
rebite: 12
4 itens, 392 unidades
```

A memória acabou, e nada de ruim aconteceu. O programa avisou, parou de ler e mostrou o que já tinha. Os quatro itens guardados continuam íntegros.

## Onde a memória é devolvida

Procure no programa a linha que libera a memória da lista. Não há. E mesmo assim nada vaza.

No fim da `main`, as variáveis acabam na ordem inversa em que foram criadas: a lista, depois a arena, depois `space`. A lista e a arena não têm nada a devolver, porque toda a memória que usaram era o array `space`, que é uma variável local como qualquer outra.

Essa é a graça de uma arena. Ninguém libera pedaço por pedaço, e portanto ninguém esquece de liberar, libera duas vezes ou usa um pedaço já liberado. Tudo o que saiu da arena acaba junto com ela.

## A lista não vive mais que a arena

Falta fechar uma porta. O que impede uma lista de continuar sendo usada depois que a arena dela acabou?

**Não compila**

```c
list.List<u32> make() {
    u8[256] space = {};
    mem.Arena arena = mem.arena(&space);
    list.List<u32> numbers = list.new(arena);
    return numbers;
}
```

```console
error[E0504]: the returned value holds a reference to `arena`
 --> exemplo.grz:5:12
```

É a regra das referências do Capítulo 6, sem nenhum acréscimo. Uma lista guarda uma referência para a arena de onde tira memória, e portanto se comporta como uma referência: não pode viver mais que a origem. A arena, por sua vez, guarda uma referência para `space`. Quando a função termina, `space` deixa de existir, e o compilador não deixa nada que dependa dele escapar.

Para uma lista sair de uma função, a arena precisa vir de fora, como parâmetro. Quem chama decide onde a memória mora e por quanto tempo.

## Para experimentar

- Tire o `try ... else` de `arena.copy(name)` e guarde o resultado direto em `kept`. O que o compilador diz?
- Mude `find` para receber `ref` no lugar de `const ref`. O que precisa mudar na chamada?
- Escreva `u32 highest(const ref list.List<Item> items)`, que devolve a maior quantidade do estoque.
- Depois do laço, peça um nome e mostre a quantidade daquele item, ou um aviso se ele não existir.
- Declare `arena` antes de `space`. O programa compila? Por quê?
- Cada nome repetido não gasta memória, mas cada nome novo gasta. Quantos bytes da arena o item `parafuso` consome ao todo? O Capítulo 16 dá a resposta.

## O que você fez

Neste capítulo você:

- criou uma arena sobre um array, sem nenhuma memória escondida;
- usou uma `List<T>`, que cresce com `push` e é lida como um array;
- tratou a falta de memória como um erro comum, com `try ... else`;
- viu o compilador recusar um texto guardado numa lista enquanto o `buffer` de origem era reescrito;
- copiou o texto para a arena, para que ele durasse tanto quanto a lista;
- viu que a lista não pode sair da função em que a arena dela foi criada.

O Capítulo 16 explica o que há por trás: como uma lista cresce, o que é um alocador, que outros alocadores e coleções existem, e como escolher entre eles.
