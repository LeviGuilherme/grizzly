# Coleções e alocadores

> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 16 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 15](ch15-registry.md) você guardou o registro de ferramentas numa `List`, e o nome de cada uma num `Text`.
>
> **Você precisa de:** as referências do [Capítulo 6](ch06-dono-unico.md) e os erros do [Capítulo 12](ch12-erros.md).
>
> **Neste capítulo.** As coleções `List`, `Text` e `Map`, a capacidade fixa, os alocadores e a arena, e como escolher entre eles.
>
> **Depois.** O [Capítulo 17](ch17-generic-queue.md) escreve uma coleção nova, a fila do protocolo, e o [Capítulo 24](ch24-pools.md) apresenta os pools, para valores que apontam uns para os outros.
>
> **Termos.** O *protocolo* é a biblioteca `wire`, com o código que o aparelho e o condutor têm em comum. O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. A *placa* é a placa de desenvolvimento em que o aparelho vai rodar. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Um *pool* é um conjunto de valores do mesmo tipo em que cada um tem um lugar que não muda. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte III](parte-3.md).

No Capítulo 15 você guardou o registro de ferramentas numa `List` e o nome de cada uma num `Text`, e os dois foram declarados como um array. Este capítulo apresenta as coleções da biblioteca padrão, mostra o que há dentro delas, e explica de onde vem a memória quando a capacidade fixa não serve.

Uma **coleção** é um tipo que guarda uma quantidade variável de valores. As três mais usadas são:

| Coleção | Guarda | Módulo |
| --- | --- | --- |
| `List` | Valores em sequência | `std.list` |
| `Text` | Letras | `std.text` |
| `Map` | Valores encontrados por uma chave | `std.map` |

## Duas formas de cada coleção

Toda coleção existe em duas formas, que se usam do mesmo jeito e diferem em onde os elementos moram.

| | Com capacidade no tipo | Com alocador |
| --- | --- | --- |
| Declaração | `List<u32, 32> xs = {};` | `List<u32> xs = list.new(arena);` |
| Onde moram os elementos | Dentro da própria variável | Em memória fornecida por um alocador |
| Limite | A capacidade escrita no tipo | A memória do alocador |
| É uma referência? | Não: é um valor comum | Sim: não vive mais que o alocador |
| Memória usada | Sempre a capacidade inteira | Só o necessário |

A regra prática é a do Capítulo 15: comece pela capacidade no tipo. Ela não depende de nada, o tamanho aparece na declaração, e o valor pode ser devolvido, copiado e guardado em structs sem restrição. Passe para o alocador quando o limite for difícil de escolher ou quando o espaço reservado e não usado pesar.

Como as duas formas têm as mesmas operações, este capítulo as apresenta com a primeira. A segunda aparece na seção sobre alocadores.

Os exemplos importam cada tipo pelo nome, como em `import std.list: List;`, e escrevem só `List`. O mesmo `import` traz o módulo, `list`, que aparece quando se usa uma função dele, como `list.new`, ou um erro, como `list.Error`.

## `List`

Uma `List<T, N>` é um array de `N` elementos e um contador:

```text
List<u32, 4> xs      depois de push(7) e push(9)

        +-----+-----+-----+-----+
 data   |  7  |  9  |  -  |  -  |
        +-----+-----+-----+-----+
 len       2
```

As posições além de `len` existem na memória, mas não existem para o programa: `xs[2]` é um trap `bounds`, embora o array tenha quatro lugares.

| Operação | O que faz | Devolve |
| --- | --- | --- |
| `xs.push(v)` | Acrescenta no fim | `void!list.Error` |
| `xs.pop()` | Retira do fim | `T?` |
| `xs.insert(i, v)` | Põe na posição `i` e empurra os seguintes | `void!list.Error` |
| `xs.remove(i)` | Tira da posição `i` e puxa os seguintes | `T` |
| `xs.clear()` | Esvazia | |
| `xs.len()` | Quantos elementos há | `usize` |
| `xs.cap()` | Quantos cabem | `usize` |
| `xs[i]` | O elemento da posição `i` | `T` |
| `xs[a..b]` | Um slice de parte da lista | `const T[]` |
| `xs.sort()` | Põe os elementos em ordem crescente | |

Os tipos de retorno contam o que pode acontecer. `push` pode não ter lugar, e devolve um erro. `pop` pode não ter o que retirar, e devolve um opcional. `remove` de uma posição que não existe é um defeito do programa, e é um trap.

`sort` existe nas listas cujo tipo de elemento pode ser ordenado: números e tipos com a interface `Ord`, que o Capítulo 18 apresenta. Ela não usa memória além da própria lista e leva um tempo proporcional a `n log n` em qualquer entrada. Em troca, não é estável: dois elementos que nenhum é menor que o outro podem trocar de lugar entre si.

Uma lista é aceita onde se espera um slice, como você viu com `find`. É a forma recomendada de escrever funções que só leem: elas servem para arrays, para listas de qualquer capacidade e para as duas formas de lista.

### Alterar enquanto se olha

Um slice de uma lista, ou um `for` sobre ela, é uma referência para os elementos. Enquanto a referência está em uso, a lista fica congelada:

**Não compila**

```c,grizzly
for (x in xs) {
    if (x > 100) {
        try xs.push(x / 2);
    }
}
```

```console
error[E0501]: `xs` is changed while a reference to it is still in use
 --> exemplo.grz:3:13
  |
3 |         try xs.push(x / 2);
  |             ^^ `xs` is changed here
  note: the `for` on line 1 uses `xs` until line 5
```

Em outras linguagens, alterar uma coleção enquanto ela é percorrida é uma fonte clássica de defeitos: o laço pula elementos, repete, ou lê memória que a coleção já abandonou. Aqui é só mais um caso da regra das referências do Capítulo 6. Para alterar durante o percurso, use as posições, que não são referências:

```c,grizzly
for (i in rev 0..xs.len()) {
    if (xs[i] == 0) {
        _ = xs.remove(i);
    }
}
```

O percurso vai do fim para o começo, para que a retirada de um elemento não desloque os que ainda serão visitados.

## `Text`

Um `Text<N>` é um texto de até `N` bytes, que carrega as próprias letras. É uma lista de bytes com uma promessa a mais, a mesma do `str`: o conteúdo é sempre UTF-8 válido.

```c,grizzly
import std.text: Text;

Text<16> unit = "caixa";
```

Um literal pode dar o valor inicial. O compilador conhece o tamanho dos dois lados, e um literal que não cabe é um erro de compilação:

**Não compila**

```c,grizzly
Text<8> unit = "embalagem";
```

```console
error[E0211]: the text has 9 bytes, and a `Text<8>` holds 8
 --> exemplo.grz:1:16
  |
1 | Text<8> unit = "embalagem";
  |                ^^^^^^^^^^^ 9 bytes
  help: use a `Text<9>` or larger
```

| Operação | O que faz | Devolve |
| --- | --- | --- |
| `t.set(s)` | Troca o conteúdo por `s` | `void!text.Error` |
| `t.append(s)` | Acrescenta `s` no fim | `void!text.Error` |
| `t.push(r)` | Acrescenta uma letra, uma `rune`, que o Capítulo 22 apresenta | `void!text.Error` |
| `t.set_lossy(bytes)` | Troca o conteúdo por bytes que podem não ser texto, com `�` no lugar do que não for | `void!text.Error` |
| `t.format("{a}-{b}")` | Troca o conteúdo por um texto montado, como em `io.println` | `void!text.Error` |
| `t.clear()` | Esvazia | |
| `t.len()` | Quantos bytes há | `usize` |
| `t.cap()` | Quantos cabem | `usize` |

A capacidade é contada em bytes, e não em letras. Em UTF-8, as letras sem acento ocupam um byte e as acentuadas ocupam dois: `"porca"` tem 5 bytes, e `"ação"` tem 6.

### Capacidade calculada

Quando a coleção nasce com o seu conteúdo e não vai crescer, o compilador pode contar por você. `auto` no lugar da capacidade pede o tamanho exato do valor inicial:

```c,grizzly
Text<auto> unit = "embalagem";
List<u32, auto> primes = { 2, 3, 5, 7, 11 };
```

`unit` é um `Text<9>`, e `primes` é uma `List<u32, 5>`. As duas nascem cheias. Para uma coleção que ainda vai receber valores, escreva a capacidade, porque ela é uma decisão sua. Como você verá no Capítulo 22, o `auto` não vale em campos de struct nem em itens `pub`.

### `Text` e `str`

Os dois tipos de texto têm papéis diferentes, e a escolha é sempre a mesma:

| | `str` | `Text<N>` |
| --- | --- | --- |
| O que é | Uma referência para letras que moram em outro lugar | O lugar onde as letras moram |
| Use para | Parâmetros, e textos que só passam pela função | Campos de struct, e textos que precisam durar |
| Copiar custa | Nada: são um endereço e um tamanho | A cópia dos bytes |

Um `Text` é aceito onde se espera um `str`. Por isso as funções recebem `str`, e servem para literais, para pedaços de um `buffer` e para um `Text` de qualquer capacidade.

O caminho inverso é sempre explícito, com `set`. Guardar um `str` copia as letras, e a cópia aparece escrita no programa.

### Cortar um texto pelo tamanho

Todo limite de tamanho corta textos: o campo de um banco de dados, a linha de uma tela, o pedaço que cabe num pedido a um serviço. Contar bytes e cortar ali pode partir uma letra, e isso é um trap. `s.fit(n)` devolve o maior começo de `s` que cabe em `n` bytes sem partir nenhuma:

```c,grizzly
import std.io;

void main() {
    str rest = "Olá, 世界! Até amanhã.";
    while (rest.len() > 0) {
        str piece = rest.fit(8);
        io.println("[{piece}] {}", piece.len());
        rest = rest[piece.len()..rest.len()];
    }
}
```

```console
$ grizzly run exemplo.grz
[Olá, ] 6
[世界! ] 8
[Até am] 7
[anhã.] 6
```

`fit` nunca para o programa. Quando nem a primeira letra cabe, o pedaço é vazio, e por isso um laço como este precisa de um limite de 4 bytes ou mais, o tamanho da maior letra.

### Texto que chega de fora

Os bytes que vêm de um arquivo, da rede ou de outro programa não prometem ser texto. O Capítulo 6 mostrou `str.from_utf8` e `str.utf8_prefix`, e um `Text` tem uma terceira saída:

| Função | O que faz com bytes que não são texto | Devolve |
| --- | --- | --- |
| `str.from_utf8(bytes)` | Recusa tudo | `str!text.ParseError` |
| `str.utf8_prefix(bytes)` | Para antes do primeiro problema | `str` |
| `t.set_lossy(bytes)` | Põe `�` no lugar de cada um, e guarda o resto | O mesmo erro de `t.set` |

`utf8_prefix` serve a um texto que chega em blocos, porque o fim de um bloco pode cair no meio de uma letra. O que sobra é guardado e juntado ao bloco seguinte:

```c,grizzly
import std.io;

void main() {
    // "Olá, ação!", em blocos de tamanho 4.
    u8[14] data = { 'O', 'l', 0xc3, 0xa1, ',', ' ', 'a', 0xc3, 0xa7, 0xc3, 0xa3, 'o', '!', '\n' };
    u8[8] held = {};
    usize kept = 0;

    for (i in 0..data.len()) {
        held[kept] = data[i];
        kept += 1;
        if (i % 4 != 3 && i != data.len() - 1) {
            continue;
        }
        // O fim do bloco: escreve o que já é texto, e guarda o resto.
        str ready = str.utf8_prefix(held[0..kept]);
        usize n = ready.len();
        io.print("{ready}");
        for (j in n..kept) {
            held[j - n] = held[j];
        }
        kept -= n;
    }
}
```

```console
$ grizzly run exemplo.grz
Olá, ação!
```

O segundo bloco termina no meio do `ç`, e o terceiro, depois do `ã`. Nenhuma letra aparece partida. Sobram no máximo 3 bytes a cada bloco; se `utf8_prefix` deixar mais do que isso, os dados não são texto, e esperar pelo bloco seguinte não vai consertá-los.

### Comparar textos

`==` e `!=` comparam dois textos pelos bytes, e aceitam qualquer par: dois `str`, dois `Text` de capacidades diferentes, ou um de cada. `<`, `<=`, `>` e `>=` aceitam os mesmos pares e dão a ordem:

```c,grizzly
import std.io;
import std.text: Text;

void main() {
    Text<16> name = "Ana";
    str other = "Anabela";
    io.println("{} {}", name == "Ana", name == other);
    io.println("{} {}", name < other, "zebra" < "água");
}
```

```console
$ grizzly run exemplo.grz
true false
true true
```

Um texto vem antes de outro que começa por ele. Entre letras diferentes, vale o número delas no Unicode, e por isso `"água"` fica depois de `"zebra"`: a letra `á` tem um número maior que o de qualquer letra sem acento. É a mesma ordem do C e do Rust, e serve para guardar e encontrar. A ordem do dicionário muda de um idioma para outro, e a biblioteca não a traz.

### Procurar num texto

As funções de busca servem para um `str`, para um literal e para um `Text`, e nenhuma copia nada:

| Função | O que faz | Devolve |
| --- | --- | --- |
| `s.contains(x)` | Diz se `x` aparece em `s` | `bool` |
| `s.starts_with(x)` | Diz se `s` começa com `x` | `bool` |
| `s.ends_with(x)` | Diz se `s` termina com `x` | `bool` |
| `s.find(x)` | A posição do primeiro `x`, ou `none` | `usize?` |
| `s.find_last(x)` | A posição do último `x`, ou `none` | `usize?` |
| `s.strip_prefix(x)` | O que vem depois de `x`, ou `none` se `s` não começa com ele | `str?` |
| `s.strip_suffix(x)` | O que vem antes de `x`, ou `none` se `s` não termina com ele | `str?` |

A posição é contada em bytes, e é sempre o começo de uma letra. Cortar o texto ali nunca é um trap:

```c,grizzly
import std.io;

void main() {
    str path = "fotos/verão/praia.jpg";
    if (path.find_last("/") is some at) {
        io.println("{}", path[at + 1..path.len()]);
    }
    if (path.strip_suffix(".jpg") is some name) {
        io.println("{name}");
    }
}
```

```console
$ grizzly run exemplo.grz
praia.jpg
fotos/verão/praia
```

O texto vazio está no começo e no fim de qualquer texto. `s.find("")` é 0, e nenhuma dessas funções para o programa, seja qual for o texto procurado. O tempo de uma busca cresce com o tamanho do texto, mesmo quando alguém escolhe os dois textos para que ela demore.

### Espaços, maiúsculas e trocas

`trim` devolve um pedaço do texto, sem os espaços das pontas. As outras funções da tabela alteram um `Text` ou criam um novo:

| Função | O que faz | Devolve |
| --- | --- | --- |
| `s.trim()` | O texto sem os espaços das duas pontas | `str` |
| `s.trim_start()`, `s.trim_end()` | O mesmo, só no começo ou só no fim | `str` |
| `s.eq_nocase_ascii(x)` | Compara sem distinguir `A` de `a` | `bool` |
| `t.lower_ascii()`, `t.upper_ascii()` | Troca maiúsculas por minúsculas, ou o contrário, no próprio texto | |
| `t.to_lower_ascii()`, `t.to_upper_ascii()` | O mesmo numa cópia, e `t` fica como está | `Text<N>` |
| `t.replace(from, to)` | Troca cada `from` por `to` | `void!text.Error` |
| `t.replace_first(from, to)` | Troca só o primeiro | `void!text.Error` |

O nome diz o que cada uma faz. `to_` no começo é uma cópia, e sem ele a função altera o próprio texto. `_ascii` no fim quer dizer que só as letras de `A` a `Z` contam, e que `Ã` fica como está. Uma função sem essa marca conhece todos os idiomas: para `trim`, a tabulação, a quebra de linha e o espaço largo do japonês são espaços.

```c,grizzly
import std.io;
import std.text: Text;

void main() {
    str line = "  Nome =  José da Silva \n";
    if (line.find("=") is some at) {
        str key = line[0..at].trim();
        str value = line[at + 1..line.len()].trim();
        io.println("[{key}] [{value}]");
        io.println("{}", key.eq_nocase_ascii("NOME"));
    }

    Text<32> text = "um dois um";
    try text.replace("um", "três") else {
        io.println("não coube");
        return;
    }
    io.println("{} {}", text, text.to_upper_ascii());
}
```

```console
$ grizzly run exemplo.grz
[Nome] [José da Silva]
true
três dois três TRêS DOIS TRêS
```

`replace` anda da esquerda para a direita e não olha de novo o que escreveu. Quando o resultado não cabe, ele devolve o erro antes de mudar qualquer coisa, e o texto fica como estava. Num `Text` com alocador, a memória que faltar é pedida uma vez só, e as cópias podem falhar: lá, `to_lower_ascii()` devolve `Text!mem.Error`.

### Texto que vira número

No Capítulo 11 você escreveu `parse_number` à mão, para ver como os erros funcionam. Num programa de verdade, use o que a biblioteca traz. Todo tipo numérico tem a função `parse`, chamada no tipo:

```c,grizzly
u32 baud = try u32.parse("115200");
i16 offset = try i16.parse("-40");
f64 ratio = try f64.parse("0.75");
u8 mask = try u8.parse_base("ff", 16);
```

| Função | O que aceita | Devolve |
| --- | --- | --- |
| `T.parse(text)` | Um número em decimal, com sinal nos tipos que têm sinal | `T!text.ParseError` |
| `T.parse_base(text, base)` | Um inteiro numa base de 2 a 36 | `T!text.ParseError` |
| `bool.parse(text)` | `"true"` ou `"false"` | `bool!text.ParseError` |

O erro diz o que houve, e é o `switch` de sempre que o examina:

| Variante | Quando |
| --- | --- |
| `ParseError.Empty` | O texto está vazio |
| `ParseError.Invalid` | Há um caractere que não faz parte de um número |
| `ParseError.Range` | O número é válido, mas não cabe no tipo |

A função recusa o que uma conversão descuidada deixaria passar: espaços nas pontas, um sinal de mais, texto sobrando depois do número. Em C, `atoi("12abc")` devolve 12 e `atoi("abc")` devolve 0, sem avisar em nenhum dos dois casos. Aqui os dois são `ParseError.Invalid`.

O caminho de volta, de número para texto, é o `format` da tabela acima.

## `Map`

Um `Map<K, V, N>` guarda até `N` pares de chave e valor, e encontra o valor a partir da chave sem percorrer os pares um a um. O registro do Capítulo 15 é um caso típico: dado o nome de uma ferramenta, quantas chamadas ela tem?

```c,grizzly
import std.io;
import std.map: Map;
import std.text: Text;

void main() {
    Map<Text<16>, u32, 32> limits = {};

    try limits.put("read", 100) else { return; }
    try limits.put("write", 250) else { return; }

    if (limits.get("write") is some calls) {
        io.println("write: {calls}");
    }

    u32 left = limits.get("measure") else 0;
    io.println("measure: {left}");

    for (entry in limits) {
        io.println("{entry.key}: {entry.value}");
    }
}
```

```console
write: 250
measure: 0
read: 100
write: 250
```

| Operação | O que faz | Devolve |
| --- | --- | --- |
| `m.put(k, v)` | Guarda `v` na chave `k`, e substitui o valor se a chave já existe | `void!map.Error` |
| `m.get(k)` | Procura a chave e copia o valor | `V?` |
| `m.find(k)` | Procura a chave, para ler o valor no lugar | `const ref? V` |
| `m.edit(k)` | Procura a chave, para alterar o valor no lugar | `ref? V` |
| `m.has(k)` | Diz se a chave existe | `bool` |
| `m.remove(k)` | Tira a chave | `V?` |
| `m.len()` | Quantos pares há | `usize` |
| `for (entry in m)` | Percorre os pares, com `entry.key` e `entry.value` | |

`get` devolve um opcional, porque a chave pode não existir. Não há como ler um valor que não está lá: o `else` e o `is some` do Capítulo 10 são as únicas portas.

`get` devolve uma cópia do valor, e por isso só existe quando o valor se copia, como os números. Para chegar a um valor sem copiá-lo, há `find` e `edit`. Eles devolvem uma referência opcional, como as do Capítulo 10, que aponta para o valor dentro do mapa:

```c,grizzly
import std.io;
import std.list: List;
import std.map: Map;
import std.text: Text;

struct Stats {
    u32 calls;
    List<u32, 8> times;
}

void main() {
    Map<Text<16>, Stats, 8> tools = {};
    try tools.put("read", {}) else { return; }

    if (tools.edit("read") is some stats) {
        stats.calls += 1;
        try stats.times.push(12) else { return; }
    }

    if (tools.find("read") is some stats) {
        io.println("read: {} chamadas, {} tempos", stats.calls, stats.times.len());
    }
}
```

```console
$ grizzly run exemplo.grz
read: 1 chamadas, 1 tempos
```

Enquanto a referência de `find` ou de `edit` ainda vai ser usada, o mapa fica congelado ou travado, como qualquer origem do Capítulo 6. É isso que impede o defeito clássico de guardar um ponteiro para dentro de uma tabela e depois acrescentar um par, que em C pode mudar a tabela de lugar:

**Não compila**

```c,grizzly
import std.io;
import std.map: Map;
import std.text: Text;

void main() {
    Map<Text<16>, u32, 8> limits = {};
    try limits.put("read", 100) else { return; }
    const ref? u32 read = limits.find("read");
    try limits.put("write", 250) else { return; }
    if (read is some n) {
        io.println("{n}");
    }
}
```

```console
$ grizzly run exemplo.grz
error[E0501]: `limits` is changed while a reference to it is still in use
 --> exemplo.grz:9:9
  |
9 |     try limits.put("write", 250) else { return; }
  |         ^^^^^^ `limits` is changed here
  note: `read` has been a reference to `limits` since line 8
  note: `read` is used again on line 10
```

O `for` percorre os pares na ordem em que foram guardados. O resultado é o mesmo em toda execução, o que facilita testar o programa.

Os números, `bool`, `Text` e os enums simples servem de chave. O Capítulo 18 mostra o que um tipo seu precisa oferecer para servir também.

As chaves podem vir de fora do programa, como os nomes dos campos de um pedido que chega pela rede. Quem as escolhe não consegue deixar o mapa lento: o lugar de cada chave depende de um número secreto, que o programa sorteia ao começar. A ordem do `for` não depende dele. Numa placa sem uma fonte de números aleatórios, o número é sempre o mesmo, e essa proteção não existe.

## Alocadores

As coleções com capacidade no tipo resolvem a maior parte dos programas. Elas têm dois limites. O primeiro é o desperdício: um `Text<64>` ocupa 64 bytes para guardar `"pá"`. O segundo é que a capacidade precisa ser escolhida na compilação, e há dados cujo tamanho só se conhece quando o programa roda, como o conteúdo de um arquivo.

Para esses casos, a memória vem de um **alocador**: um valor que administra um bloco de memória e entrega pedaços dele a quem pede. Em Grizzly um alocador nunca é usado às escondidas. Ele é um valor como os outros, entregue como argumento a quem precisa de memória. Lendo uma função, você sabe se ela aloca: basta ver se ela recebe um alocador.

### A arena

O alocador mais simples, e o mais usado, é a **arena**. Ela entrega os pedaços um depois do outro, avançando uma marca:

```text
u8[1024] space

+----------+-------+--------------+---------------------------+
| parafuso | porca | lista, 4 un. |           livre           |
+----------+-------+--------------+---------------------------+
                                  ^
                                  marca
```

```c,grizzly
import std.mem;

u8[1024] space = {};
mem.Arena arena = mem.arena(&space);
```

Uma arena não libera pedaços individualmente. Toda a memória volta de uma vez, quando a arena acaba ou é reiniciada. Parece uma limitação, e é a sua maior qualidade:

- **É rápida.** Alocar é somar um número à marca.
- **Não fragmenta.** Não há buracos entre pedaços liberados, e o programa que rodou uma hora se comporta como o que rodou um minuto.
- **Não tem como errar.** Sem liberação individual, não existe liberar duas vezes, esquecer de liberar ou usar depois de liberar.

O que se pede a uma arena:

| Escrita | O que entrega | Devolve |
| --- | --- | --- |
| `arena.copy(s)` | Uma cópia do texto `s` | `str!mem.Error` |
| `list.new(arena)` | Uma lista vazia que cresce | `List<T>` |
| `text.new(arena)` | Um texto vazio que cresce | `Text` |
| `map.new(arena)` | Um mapa vazio que cresce | `Map<K, V>` |
| `arena.used` | Quantos bytes já foram entregues | `usize` |
| `arena.reset()` | Devolve tudo, e a arena recomeça vazia | |

Toda operação que pode precisar de memória devolve um erro. Numa lista com alocador, `push` devolve `void!mem.Error`.

### Por que não há `&` ao pedir memória

`list.new(arena)` e `arena.copy(s)` recebem a arena sem `&`, e mesmo assim a marca dela avança. Parece contrariar a regra de que só se altera o que foi entregue com `&`.

A regra existe para proteger quem está olhando para um dado. Se duas partes do programa têm acesso a uma lista e uma delas a altera, a outra é surpreendida. Com uma arena isso não acontece: pedir um pedaço novo não muda nenhum pedaço já entregue. Quem está usando a arena não tem como perceber que outro também pediu memória.

Por isso pedir memória conta como leitura, e uma arena pode servir a várias coleções ao mesmo tempo:

```c,grizzly
List<u32> ids = list.new(arena);
List<str> names = list.new(arena);
```

`arena.reset()` é diferente. Ela invalida tudo o que a arena entregou, e exige acesso exclusivo.

### Reiniciar uma arena

Um uso muito comum da arena é o trabalho em rodadas: a cada linha lida, a cada mensagem recebida, a cada quadro desenhado, o programa precisa de memória temporária, e ao fim da rodada nada daquilo interessa mais.

```c,grizzly
u8[4096] space = {};
mem.Arena arena = mem.arena(&space);
u8[128] buffer = {};

while (true) {
    str line = io.ask_str("> ", &buffer);
    if (line.len() == 0) {
        break;
    }

    List<str> words = list.new(arena);
    try split(&words, line) else {
        io.println("linha longa demais");
    }
    io.println("{} palavras", words.len());

    arena.reset();
}
```

A cada volta a arena é reiniciada, e o programa pode rodar para sempre com os mesmos 4096 bytes. O que impede o uso de `words` depois do `reset`?

**Não compila**

```c,grizzly
    arena.reset();
    io.println("{} palavras", words.len());
```

```console
error[E0501]: `arena` is changed while a reference to it is still in use
 --> exemplo.grz:17:5
   |
17 |     arena.reset();
   |     ^^^^^ `arena` is changed here
  note: `words` has held a reference to `arena` since line 11
  note: `words` is used again on line 18
```

É a regra de sempre. `words` é uma referência para a arena. `reset` exige a arena travada, e ela não pode ser travada enquanto uma referência a ela ainda vai ser usada. Em C, usar memória de uma arena depois de reiniciá-la é um defeito silencioso e muito difícil de achar.

### Como uma lista cresce

Uma lista com alocador começa sem memória nenhuma. No primeiro `push` ela pede um bloco pequeno. Quando o bloco enche, pede outro com o dobro do tamanho, copia os elementos para lá e passa a usar o novo.

Numa arena, o bloco antigo não é reaproveitado até o próximo `reset`. Uma lista que cresceu de 4 para 64 elementos deixou para trás os blocos de 4, 8, 16 e 32. Quando você tem ideia do tamanho final, peça o espaço de uma vez:

```c,grizzly
List<u32> ids = list.new(arena);
try ids.reserve(64);
```

Depois do `reserve`, os próximos 64 `push` não pedem memória.

### Funções que alocam

Uma função que precisa de memória recebe o alocador como parâmetro:

```c,grizzly
List<u32>!mem.Error squares(const ref mem.Arena arena, u32 count) {
    List<u32> result = list.new(arena);
    try result.reserve(count);
    for (i in 0..count) {
        try result.push(i * i);
    }
    return result;
}
```

A lista pode ser devolvida, porque a arena veio de fora e continua existindo depois que a função termina. Pela regra do Capítulo 6, o compilador trata o resultado como uma referência para a arena recebida, e quem chama fica impedido de reiniciar a arena enquanto usar a lista.

A assinatura conta tudo: a função aloca, a memória vem de onde quem chama decidir, e pode faltar.

### A memória do sistema

Num computador, com sistema operacional, existe um segundo alocador pronto: `mem.heap`, que pede memória ao sistema conforme a necessidade.

```c,grizzly
List<u32> ids = list.new(mem.heap);
```

Diferente da arena, o `heap` devolve cada bloco individualmente. Uma coleção criada a partir dele devolve a sua memória quando o dono dela acaba, pela regra do dono único. O limite é a memória da máquina, e a coleção pode viver o programa inteiro, porque o `heap` vive o programa inteiro.

O `heap` é a escolha natural para ferramentas de linha de comando e programas de computador em geral. Num microcontrolador ele simplesmente não existe, e um programa que o usa não compila para esse alvo.

Uma função escrita para `mem.Arena` só aceita arenas. O Capítulo 18 mostra como escrever uma função que aceita qualquer alocador.

## Como escolher

| Situação | Escolha |
| --- | --- |
| Há um limite razoável, conhecido na compilação | Capacidade no tipo: `List<T, N>`, `Text<N>`, `Map<K, V, N>` |
| O dado vai num campo de struct, ou é devolvido por uma função | Capacidade no tipo |
| Memória temporária, usada numa rodada e descartada | Arena, com `reset` a cada rodada |
| Muitos dados de tamanhos muito diferentes, com um total limitado | Arena sobre um array |
| Programa de computador, sem limite prático de memória | `mem.heap` |
| Estruturas com ligações entre os elementos, como grafos e árvores | Pools, no Capítulo 24 |

## O que isso custa

Uma `List<T, N>` no C gerado é uma struct com um array e um inteiro, e `push` é uma comparação, uma escrita e uma soma. Não há ponteiro nem chamada escondida, e o compilador C a trata como trataria o código escrito à mão.

Uma arena é um ponteiro para o bloco, o tamanho e a marca. Alocar é uma comparação e uma soma.

A verificação de que uma coleção não vive mais que o seu alocador, e de que ninguém a altera enquanto ela é percorrida, é feita na compilação e não deixa rastro no programa.

## Resumo

- As coleções mais usadas são `List`, `Text` e `Map`.
- Cada uma tem duas formas: com a capacidade no tipo, que é um valor comum, e com alocador, que é uma referência para o alocador.
- Toda operação que pode não ter espaço devolve um erro, e toda busca que pode não achar devolve um opcional.
- Uma coleção fica congelada enquanto é percorrida ou enquanto um slice ou uma referência para dentro dela está em uso.
- `Map.get` copia o valor. `find` e `edit` devolvem uma referência para ele, que trava o mapa enquanto está em uso.
- `str` é uma referência para um texto, e `Text` é o lugar onde o texto mora. Funções recebem `str`.
- `find`, `trim`, `strip_prefix` e as outras funções de busca devolvem uma posição ou um pedaço do texto, sem copiar. `to_` no nome é uma cópia, e `_ascii` limita a função às letras de `A` a `Z`.
- `T.parse(text)` converte um texto em número, e devolve um erro quando o texto não é um número ou não cabe no tipo.
- Um alocador é um valor entregue como argumento. Nenhuma memória é alocada às escondidas.
- A arena entrega pedaços em sequência e devolve tudo de uma vez. Pedir memória não exige `&`, e reiniciar exige.
- `mem.heap` é a memória do sistema, disponível só onde há um sistema operacional.

A `List` aceita qualquer tipo de elemento, e você a usou sem saber como isso é possível. No Capítulo 17 você vai escrever a sua própria coleção genérica, a fila do `wire`: a fila circular do Capítulo 7, agora para qualquer tipo e qualquer capacidade.
