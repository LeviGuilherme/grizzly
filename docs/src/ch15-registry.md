# O registro de ferramentas

> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 15 de 35 · prática
>
> **O projeto até aqui.** O aparelho atende a cinco comandos, e está dividido em módulos ([Capítulo 13](ch13-modulos-pratica.md)). Do condutor só existe um estudo, o leitor de configuração ([Capítulo 11](ch11-config-reader.md)).
>
> **Neste capítulo.** Você escreve o `registry.grz`, o registro das ferramentas que o modelo de linguagem pode pedir ao condutor, com o limite de chamadas de cada uma. O programa também é um estudo: o código dele não segue para os outros capítulos.
>
> **Depois.** O [Capítulo 16](ch16-colecoes.md) explica as listas, os textos e a arena que aparecem aqui. O condutor é escrito no [Capítulo 27](ch27-counter-server.md), com as ferramentas dele.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. Um *pino* é um contato de metal da placa, onde se liga um fio do circuito. A *placa* é a placa de desenvolvimento em que o aparelho vai rodar. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Um *alocador* é um valor que entrega memória a quem pede, e a *arena* é o mais simples deles. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte III](parte-3.md).

Todos os programas até aqui sabiam, na compilação, quantos valores iam guardar: a fila do Capítulo 7 tinha sempre 8 posições. Muitos programas não têm esse luxo, e o condutor é um deles. Ele oferece ao modelo de linguagem uma lista de **ferramentas**, que são as ações que o modelo pode pedir: ler um pino, escrever num pino, medir uma tensão. Quem decide quais ferramentas existem, e quantas vezes cada uma pode ser chamada numa conversa, é a pessoa que opera o sistema. O programa não sabe de antemão quantas serão, nem o tamanho do nome de cada uma.

Nesta prática você vai escrever o `registry`, o registro de ferramentas do condutor. Ele lê nomes de ferramentas e o número de chamadas permitido a cada uma, até a pessoa terminar, e depois mostra o registro. O limite de chamadas é a primeira proteção de um condutor: um modelo que se perde e repete o mesmo pedido sem parar esbarra nele. Para isso vai usar duas peças da biblioteca padrão: uma **lista**, que guarda uma quantidade variável de valores, e um **texto**, que guarda uma quantidade variável de letras. As duas são declaradas com a simplicidade de um array. O Capítulo 16 explica o que há por trás delas.

```console
$ grizzly run registry.grz
ferramenta: read
chamadas: 100
ferramenta: write
chamadas: 250
ferramenta: read
chamadas: 50
ferramenta: 
read: 150
write: 250
2 ferramentas, 400 chamadas
```

## Uma lista

Um array tem sempre o mesmo número de elementos. Uma `List` começa vazia e recebe elementos um a um, até um limite que você escolhe:

```c,grizzly
import std.list: List;

struct Entry {
    str name;
    u32 calls;
}
```

```c,grizzly
    List<Entry, 32> tools = {};
```

O `import` traz o tipo `List` pelo nome, na forma que você usou no Capítulo 13 com `import wave: Wave;`. Entre `<` e `>` vão o tipo dos elementos e a capacidade: esta lista guarda até 32 valores do tipo `Entry`. Ela é declarada e zerada como um array, e é usada quase como um:

| Escrita | O que faz |
| --- | --- |
| `tools.push(tool)` | Acrescenta um valor no fim |
| `tools.len()` | Quantos valores há no momento |
| `tools[i]` | O valor da posição `i`, conferida contra `tools.len()` |
| `for (tool in tools)` | Percorre os valores que há |

Por dentro, uma `List<Entry, 32>` é um array de 32 itens e um contador, como a `Ring` que você escreveu no Capítulo 7. Ela mora onde foi declarada, sem nenhuma memória escondida, e por isso funciona igual num computador e num microcontrolador.

## A primeira versão

Com isso dá para escrever o programa inteiro:

```c,grizzly
import std.io;
import std.list: List;

void main() {
    List<Entry, 32> tools = {};
    u8[32] buffer = {};

    while (true) {
        str name = io.ask_str("ferramenta: ", &buffer);
        if (name.len() == 0) {
            break;
        }
        u32 calls = io.ask_u32("chamadas: ");

        Entry tool = { .name = name, .calls = calls };
        tools.push(tool);
    }

    for (tool in tools) {
        io.println("{tool.name}: {tool.calls}");
    }
}

struct Entry {
    str name;
    u32 calls;
}
```

**Não compila**

```console
$ grizzly run registry.grz
error[E0501]: `buffer` is changed while a reference to it is still in use
 --> registry.grz:9:47
  |
9 |         str name = io.ask_str("ferramenta: ", &buffer);
  |                                               ^^^^^^^ `buffer` is changed here
  note: `tools` has been a reference to `buffer` since line 16
  note: `tools` is used again on line 16

error[E0210]: the result of `push` is not used
 --> registry.grz:16:9
   |
16 |         tools.push(tool);
   |         ^^^^^^^^^^^^^^^^ returns a `void!list.Error`
  help: use `try` to pass the error on, or handle it with `try ... else`, `is` or `switch`
```

São dois erros, e os dois apontam defeitos de verdade.

## A lista pode encher

O segundo erro, o do `push`, é o do Capítulo 11. A lista tem 32 lugares, e o que acontece com o item de número 33 precisa ser decidido por alguém. Por isso `push` devolve um `void!list.Error`.

Em C, o código equivalente escreve o item 33 depois do fim do array, por cima do que estiver ali. É o defeito mais explorado da história da linguagem. Aqui, a posição fora do limite não existe, e esquecer do caso em que a lista está cheia não compila. Para o `registry`, a melhor saída é avisar e parar de ler:

```c,grizzly
        try tools.push(tool) else {
            io.println("registro cheio, {name} ficou de fora");
            break;
        }
```

## O nome precisa de um lugar

O primeiro erro, o do `buffer`, é mais sutil, e é o mesmo que o compilador barrou no Capítulo 5.

`name` não é um texto. É uma referência para os bytes que estão em `buffer`. O `Entry` criado com `.name = name` guarda essa referência, e a lista guarda o item. Na volta seguinte do laço, `io.ask_str` escreve o novo nome por cima do antigo, no mesmo `buffer`. Se o programa compilasse, todos os itens da lista apontariam para o mesmo lugar, e todos teriam o nome do último item digitado.

Em C, este programa compila, roda, e mostra um registro em que todas as ferramentas têm o mesmo nome. Aqui o compilador acompanhou a referência de `name` até dentro da lista e recusou.

A solução é cada item guardar as letras do próprio nome, e não uma referência para letras de outro lugar. No Capítulo 5 você fez isso à mão, com um array `last`, um contador `last_len` e a função `keep`. A biblioteca padrão tem esse conjunto pronto, no tipo `Text`:

```c,grizzly
import std.text: Text;

struct Entry {
    Text<16> name;
    u32 calls;
}
```

Um `Text<16>` é um texto de até 16 bytes, que carrega as próprias letras. Está para o `str` como a `List` está para o slice: o `str` olha para um texto que mora em outro lugar, e o `Text` é o lugar. Ele começa vazio e recebe um conteúdo com `set`:

```c,grizzly
        Entry tool = { .calls = calls };
        try tool.name.set(name) else {
            io.println("nome longo demais: {name}");
            continue;
        }
```

`set` copia as letras de `name` para dentro do item. A partir daí o item não depende mais do `buffer`, que pode ser reescrito à vontade. Se o texto não cabe nos 16 bytes, `set` devolve um erro, e aqui o programa avisa e pede o próximo item.

Um `Text` pode ser entregue onde se espera um `str`. É por isso que as linhas que escrevem o nome na tela não precisam mudar.

## Somar o que já existe

Falta um comportamento: quando a pessoa digita uma ferramenta que já está no registro, as chamadas devem ser somadas, em vez de aparecer uma segunda linha. Para isso o programa precisa procurar o nome na lista:

```c,grizzly
usize? find(const Entry[] tools, str name) {
    for (i in 0..tools.len()) {
        if (tools[i].name == name) {
            return i;
        }
    }
    return none;
}
```

A função devolve a posição do item, ou `none`. Repare no tipo do parâmetro: um slice, `const Entry[]`, e não uma lista. Uma lista, como um array, pode ser entregue onde se espera um slice, e o slice cobre os elementos que ela tem no momento. Escrita assim, `find` serve para uma lista de qualquer capacidade, e também para um array.

O `==` entre dois textos compara as letras, byte por byte, e não os endereços. Dois textos iguais guardados em lugares diferentes são iguais.

No laço, a busca vem antes de montar o item:

```c,grizzly
        if (find(tools, name) is some i) {
            tools[i].calls += calls;
            continue;
        }
```

## O programa completo

```c,grizzly
import std.io;
import std.list: List;
import std.text: Text;

void main() {
    List<Entry, 32> tools = {};
    u8[32] buffer = {};

    while (true) {
        str name = io.ask_str("ferramenta: ", &buffer);
        if (name.len() == 0) {
            break;
        }
        u32 calls = io.ask_u32("chamadas: ");

        if (find(tools, name) is some i) {
            tools[i].calls += calls;
            continue;
        }

        Entry tool = { .calls = calls };
        try tool.name.set(name) else {
            io.println("nome longo demais: {name}");
            continue;
        }
        try tools.push(tool) else {
            io.println("registro cheio, {name} ficou de fora");
            break;
        }
    }

    report(tools);
}

struct Entry {
    Text<16> name;
    u32 calls;
}

usize? find(const Entry[] tools, str name) {
    for (i in 0..tools.len()) {
        if (tools[i].name == name) {
            return i;
        }
    }
    return none;
}

void report(const Entry[] tools) {
    u32 total = 0;
    for (tool in tools) {
        io.println("{tool.name}: {tool.calls}");
        total += tool.calls;
    }
    io.println("{} ferramentas, {total} chamadas", tools.len());
}
```

Faça o teste do começo do capítulo. Depois troque a capacidade da lista para 4 e registre cinco ferramentas:

```console
$ grizzly run registry.grz
ferramenta: read
chamadas: 100
ferramenta: write
chamadas: 250
ferramenta: measure
chamadas: 30
ferramenta: count
chamadas: 12
ferramenta: pulse
chamadas: 500
registro cheio, pulse ficou de fora
read: 100
write: 250
measure: 30
count: 12
4 ferramentas, 392 chamadas
```

A lista encheu, e nada de ruim aconteceu. O programa avisou, parou de ler e mostrou o que já tinha. Os quatro itens guardados continuam íntegros.

## Onde está a memória

Procure no programa a linha que reserva memória para o registro, e a que a libera. Não há nenhuma das duas.

O registro inteiro mora dentro da variável `tools`: 32 itens, cada um com as 16 letras do nome e o número de chamadas. O tamanho é conhecido na compilação, como o de um array. No fim da `main` a variável acaba, como qualquer variável local. Não há o que esquecer de liberar, liberar duas vezes ou usar depois de liberado.

Como não guarda referência nenhuma, uma `List<Entry, 32>` é um valor comum. Pode ser devolvida por uma função, guardada num campo de struct e copiada.

## Quando a capacidade fixa não serve

O preço dessa simplicidade é o espaço reservado. Cada item ocupa 16 bytes de nome, mesmo que se chame `read`, e a lista ocupa 32 lugares mesmo com dois itens. Para a maioria dos programas é um bom negócio. Para os outros, a biblioteca tem a **arena**: um bloco de memória que é distribuído em pedaços do tamanho pedido, um depois do outro.

```c,grizzly
import std.mem;
```

```c,grizzly
    u8[1024] space = {};
    mem.Arena arena = mem.arena(&space);
```

`mem.arena(&space)` cria uma arena sobre um array comum. De novo não há memória escondida: tudo o que a arena distribui está em `space`, com um tamanho que você escolheu.

Uma arena fornece um lugar para um texto de qualquer tamanho, e para uma lista que cresce enquanto houver espaço. A função que cria essa lista é `list.new`. O módulo `list` já está disponível, porque veio com o `import std.list: List;` do começo:

```c,grizzly
    str kept = try arena.copy(name);
    List<Entry> tools = list.new(arena);
```

A lista sem a capacidade no tipo se usa exatamente como a outra. A diferença está em quanto tempo ela pode viver. Como tira memória da arena, ela guarda uma referência para a arena, e segue a regra das referências do Capítulo 6: não pode viver mais que a origem.

**Não compila**

```c,grizzly
List<u32> make() {
    u8[256] space = {};
    mem.Arena arena = mem.arena(&space);
    List<u32> numbers = list.new(arena);
    return numbers;
}
```

```console
error[E0504]: the returned value holds a reference to `arena`
 --> exemplo.grz:5:12
  |
5 |     return numbers;
  |            ^^^^^^^ `arena` ends with the function
```

Quando a função termina, `space` deixa de existir, e o compilador não deixa nada que dependa dele escapar.

Comece sempre pelos tipos com capacidade. Eles são mais simples, não dependem de nada e deixam o uso de memória do programa visível na declaração. O Capítulo 16 explica a arena e mostra quando ela vale a pena.

## Para experimentar

- Tire o `try ... else` de `tool.name.set(name)`. O que o compilador diz?
- Registre uma ferramenta com um nome de 20 letras. O que acontece com ele? E com os seguintes?
- Escreva `u32 highest(const Entry[] tools)`, que devolve o maior número de chamadas do registro.
- Depois do laço, peça um nome e mostre quantas chamadas aquela ferramenta tem, ou um aviso se ela não existir.
- Escreva uma função que devolve uma `List<u32, 8>` com os oito primeiros números pares. Por que ela compila, e `make` não?
- Troque o campo `name` de volta para `str` e guarde os nomes numa arena, com `arena.copy`. O que mais precisa mudar?

## O que você fez

Neste capítulo você:

- montou o registro de ferramentas do condutor, com o limite de chamadas de cada uma;
- usou uma `List<T, N>`, declarada como um array, que recebe valores com `push` até a capacidade;
- tratou a lista cheia como um erro comum, com `try ... else`;
- viu o compilador recusar um texto guardado numa lista enquanto o `buffer` de origem era reescrito;
- usou um `Text<N>`, que carrega as próprias letras, para cada item guardar o seu nome;
- escreveu funções que recebem um slice e servem para qualquer lista;
- conheceu a arena, para textos e listas sem capacidade fixa, que não podem viver mais que ela.

O Capítulo 16 explica o que há por trás: como a lista e o texto são feitos, o que é um alocador, que outras coleções existem, e como escolher entre a capacidade fixa e a arena.
