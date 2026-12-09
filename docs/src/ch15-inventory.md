# Um controle de estoque

Todos os programas até aqui sabiam, na compilação, quantos valores iam guardar: a fila do Capítulo 7 tinha sempre 8 posições. Muitos programas não têm esse luxo. Um controle de estoque não sabe quantos itens a pessoa vai cadastrar, nem o tamanho do nome de cada um.

Nesta prática você vai escrever o `inventory`, que lê itens e quantidades até a pessoa cansar e depois mostra o estoque. Para isso vai usar duas peças da biblioteca padrão: uma **lista**, que guarda uma quantidade variável de valores, e uma **arena**, que guarda dados de tamanho variável. O Capítulo 16 explica as duas em detalhe.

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

## Uma lista

Um array tem sempre o mesmo número de elementos. Uma `List` começa vazia e recebe elementos um a um, até um limite que você escolhe:

```c
import std.list;

struct Item {
    str name;
    u32 quantity;
}
```

```c
    list.List<Item, 32> items = {};
```

Entre `<` e `>` vão o tipo dos elementos e a capacidade: esta lista guarda até 32 valores do tipo `Item`. Ela é declarada e zerada como um array, e é usada quase como um:

| Escrita | O que faz |
| --- | --- |
| `items.push(item)` | Acrescenta um valor no fim |
| `items.len` | Quantos valores há no momento |
| `items[i]` | O valor da posição `i`, conferida contra `items.len` |
| `for (item in items)` | Percorre os valores que há |

Por dentro, uma `List<Item, 32>` é um array de 32 itens e um contador, como a `Ring` que você escreveu no Capítulo 7. Ela mora onde foi declarada, sem nenhuma memória escondida, e por isso funciona igual num computador e num microcontrolador.

## A primeira versão

Com isso dá para escrever o programa inteiro:

```c
import std.io;
import std.list;

struct Item {
    str name;
    u32 quantity;
}

void main() {
    list.List<Item, 32> items = {};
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
error[E0604]: this call can fail with `list.Error`, and the error is not handled
 --> inventory.grz:21:9
  note: use `try` to pass the error on, or handle it with `try ... else`, `is` or `switch`
error[E0501]: `buffer` is changed while a reference to it is still in use
 --> inventory.grz:14:41
  note: `items` has held a reference to `buffer` since line 21
  note: `items` is used again on line 21
```

São dois erros, e os dois apontam defeitos de verdade.

## A lista pode encher

O primeiro erro é o do Capítulo 11. A lista tem 32 lugares, e o que acontece com o item de número 33 precisa ser decidido por alguém. Por isso `push` devolve um `void!list.Error`.

Em C, o código equivalente escreve o item 33 depois do fim do array, por cima do que estiver ali. É o defeito mais explorado da história da linguagem. Aqui, a posição fora do limite não existe, e esquecer do caso em que a lista está cheia não compila. Para o `inventory`, a melhor saída é avisar e parar de ler:

```c
        try items.push(item) else {
            io.println("estoque cheio, {} ficou de fora", name);
            break;
        }
```

## O nome precisa de um lugar

O segundo erro é mais sutil, e é o mesmo que o compilador barrou no Capítulo 5.

`name` não é um texto. É uma referência para os bytes que estão em `buffer`. O `Item` da linha 20 guarda essa referência, e a lista guarda o item. Na volta seguinte do laço, `io.ask_str` escreve o novo nome por cima do antigo, no mesmo `buffer`. Se o programa compilasse, todos os itens da lista apontariam para o mesmo lugar, e todos teriam o nome do último item digitado.

Em C, este programa compila, roda, e mostra um estoque em que tudo se chama igual. Aqui o compilador acompanhou a referência de `name` até dentro da lista e recusou.

A solução é dar a cada nome um lugar que seja dele. Os nomes têm tamanhos diferentes, e reservar o tamanho máximo para cada um desperdiçaria espaço. Para dados assim existe a **arena**: ela recebe um bloco de memória e o distribui em pedaços do tamanho pedido, um depois do outro.

```c
import std.mem;
```

```c
    u8[1024] space = {};
    mem.Arena arena = mem.arena(&space);
```

`space` é um array comum de 1024 bytes. `mem.arena(&space)` cria uma arena sobre ele: a partir daqui, é a arena que administra esses bytes. O `&` você já conhece, e diz que a arena vai escrever em `space`. De novo não há memória escondida: tudo o que a arena distribui está nesse array, com um tamanho que você escolheu.

Para guardar um nome, `arena.copy(name)` reserva um pedaço do tamanho do texto, copia os bytes para lá e devolve uma referência para a cópia:

```c
        str kept = try arena.copy(name) else {
            io.println("sem memória para o nome {}", name);
            break;
        }
        Item item = { .name = kept, .quantity = quantity };
```

Agora `kept` é uma referência para bytes da arena, e não de `buffer`. O `buffer` pode ser reescrito à vontade, e o nome guardado fica onde está enquanto a arena existir. A arena também pode encher, e por isso `copy` devolve um `str!mem.Error`.

Um detalhe: `arena.copy(name)` não leva `&`. Uma arena é feita para ser compartilhada por tudo o que tira memória dela, e pedir um pedaço não muda nada que outro usuário da arena possa ver. O Capítulo 16 volta a esse ponto.

## Somar o que já existe

Falta um comportamento: quando a pessoa digita um item que já está no estoque, a quantidade deve ser somada, em vez de aparecer uma segunda linha. Para isso o programa precisa procurar o nome na lista:

```c
usize? find(const Item[] items, str name) {
    for (i in 0..items.len) {
        if (items[i].name == name) {
            return i;
        }
    }
    return none;
}
```

A função devolve a posição do item, ou `none`. Repare no tipo do parâmetro: um slice, `const Item[]`, e não uma lista. Uma lista, como um array, pode ser entregue onde se espera um slice, e o slice cobre os elementos que ela tem no momento. Escrita assim, `find` serve para uma lista de qualquer capacidade, e também para um array.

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

usize? find(const Item[] items, str name) {
    for (i in 0..items.len) {
        if (items[i].name == name) {
            return i;
        }
    }
    return none;
}

void report(const Item[] items) {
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
    list.List<Item, 32> items = {};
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
            io.println("sem memória para o nome {}", name);
            break;
        }
        Item item = { .name = kept, .quantity = quantity };
        try items.push(item) else {
            io.println("estoque cheio, {} ficou de fora", name);
            break;
        }
    }

    items.report();
}
```

Faça o teste do começo do capítulo. Depois troque a capacidade da lista para 4 e cadastre cinco itens:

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
estoque cheio, prego ficou de fora
parafuso: 100
porca: 250
arruela: 30
rebite: 12
4 itens, 392 unidades
```

A lista encheu, e nada de ruim aconteceu. O programa avisou, parou de ler e mostrou o que já tinha. Os quatro itens guardados continuam íntegros.

## Onde a memória é devolvida

Procure no programa a linha que libera a memória dos nomes. Não há. E mesmo assim nada vaza.

Toda a memória que o programa usou está em três variáveis locais da `main`: a lista, o `buffer` e o array `space`. No fim da função elas acabam, como qualquer variável local.

Essa é a graça de uma arena. Ninguém libera pedaço por pedaço, e portanto ninguém esquece de liberar, libera duas vezes ou usa um pedaço já liberado. Tudo o que saiu da arena acaba junto com ela.

## Uma lista sem capacidade fixa

Há casos em que nenhum limite escolhido de antemão serve. Para eles, a lista pode ser criada sem a capacidade no tipo, a partir de uma arena:

```c
    list.List<Item> items = list.new(arena);
```

Essa lista cresce enquanto houver memória na arena, e se usa exatamente como a outra: `push`, `len`, colchetes e `for`. Como ela tira memória da arena, ela guarda uma referência para a arena, e passa a seguir a regra das referências do Capítulo 6: não pode viver mais que a origem.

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

Quando a função termina, `space` deixa de existir, e o compilador não deixa nada que dependa dele escapar. Uma `List<u32, 32>`, que carrega os próprios elementos, pode ser devolvida sem problema.

Comece sempre pela lista com capacidade. Ela é mais simples, não depende de nada e deixa o uso de memória do programa visível na declaração. O Capítulo 16 mostra quando a outra vale a pena.

## Para experimentar

- Tire o `try ... else` de `arena.copy(name)` e guarde o resultado direto em `kept`. O que o compilador diz?
- Escreva `u32 highest(const Item[] items)`, que devolve a maior quantidade do estoque.
- Depois do laço, peça um nome e mostre a quantidade daquele item, ou um aviso se ele não existir.
- Diminua `space` para 16 bytes e cadastre itens. Qual das duas mensagens aparece primeiro?
- Declare `arena` antes de `space`. O programa compila? Por quê?
- Troque a lista por `list.List<Item> items = list.new(arena);`. O que mais precisa mudar no programa?

## O que você fez

Neste capítulo você:

- usou uma `List<T, N>`, declarada como um array, que recebe valores com `push` até a capacidade;
- tratou a lista cheia como um erro comum, com `try ... else`;
- viu o compilador recusar um texto guardado numa lista enquanto o `buffer` de origem era reescrito;
- criou uma arena sobre um array e copiou cada texto para ela, para que durasse tanto quanto a lista;
- escreveu funções que recebem um slice e servem para qualquer lista;
- conheceu a lista sem capacidade fixa, que tira memória de uma arena e não pode viver mais que ela.

O Capítulo 16 explica o que há por trás: como as duas listas são feitas, o que é um alocador, que outros alocadores e coleções existem, e como escolher entre eles.
