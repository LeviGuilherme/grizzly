# Generics, interfaces e a origem das referências

No Capítulo 17 você escreveu uma fila que serve para qualquer tipo e qualquer capacidade, e precisou de `T: Eq` para comparar elementos. Este capítulo explica as três ferramentas que permitem escrever código válido para muitos tipos: os **generics**, que são os moldes, as **interfaces**, que dizem o que um molde exige, e a anotação **`from`**, que diz de onde vem uma referência devolvida.

## Generics

Um **parâmetro** entre `<` e `>` transforma uma struct ou uma função num molde. Há dois tipos de parâmetro:

| Parâmetro | Escrita | O que representa |
| --- | --- | --- |
| De tipo | `T` | Um tipo qualquer |
| De valor | `usize N` | Um valor conhecido na compilação |

```c
struct Pair<T> {
    T first;
    T second;
}

T pick<T>(bool use_first, T a, T b) {
    if (use_first) {
        return a;
    }
    return b;
}
```

Numa struct, os parâmetros vêm depois do nome. Numa função também, antes dos parênteses. Por costume, um parâmetro de tipo tem uma letra maiúscula só, e um de valor, também.

### Dedução

Ao usar uma struct genérica, você escreve os argumentos: `Pair<u32>`, `Queue<u8, 4>`. Ao chamar uma função genérica, o compilador os deduz pelos argumentos da chamada:

```c
u32 smaller = pick(true, 10, 20);
```

Quando a dedução não tem de onde tirar a resposta, o compilador pede que você escreva, e a forma é a mesma da declaração: `pick<u32>(true, 10, 20)`.

### Uma versão para cada uso

Para cada combinação de argumentos que o programa usa, o compilador gera uma cópia do código com os tipos no lugar. `Queue<u8, 4>` e `Queue<Reading, 8>` viram duas structs e dois conjuntos de funções no C gerado, sem nada em comum.

A consequência boa é que um molde não custa nada ao rodar. O código gerado é o que você escreveria à mão para aquele tipo. A consequência a vigiar é o tamanho do programa: vinte usos diferentes são vinte cópias. Mais adiante neste capítulo você verá a alternativa, para quando o espaço importa mais.

### Funções dentro de uma struct genérica

As funções de uma struct genérica podem ser escritas dentro dela. Ali, os parâmetros da struct já são conhecidos, e `Self` é a struct com os parâmetros que tiver:

```c
struct Pair<T> {
    T first;
    T second;

    Pair<T> swapped(Self pair) {
        return { .first = pair.second, .second = pair.first };
    }
}
```

Fora da struct, a mesma função teria que declarar tudo de novo: `Pair<T> swapped<T>(Pair<T> pair)`. Numa struct com dois ou três parâmetros, e dez funções, a diferença é grande. As duas formas produzem a mesma função, chamada do mesmo jeito.

Uma função que exige do tipo mais do que a struct exige pode dizer isso com `where`, ou ser escrita fora, com os seus próprios parâmetros. Foi o caso de `contains` no Capítulo 17.

### Condições sobre valores

Uma `Queue<u8, 0>` não faz sentido, e o código do Capítulo 17 dividiria por zero ao usá-la. Uma cláusula `where` impõe uma condição aos parâmetros de valor:

```c
pub opaque struct Queue<T, usize N> where N > 0 {
    T[N] data;
    usize head;
    usize count;
}
```

**Não compila**

```c
Queue<u8, 0> empty = {};
```

```console
error[E0703]: `Queue<u8, 0>` does not meet `N > 0`
 --> main.grz:4:5
```

O defeito deixou de ser um trap ao rodar e passou a ser um erro de compilação, no lugar em que foi cometido.

### Generics e valores que não se copiam

Há uma linha do Capítulo 17 que merece explicação:

```c
    T value = take(queue.data[queue.head]);
```

Quando os elementos eram bytes, ler uma posição do array era copiar. Um `T` pode ser qualquer tipo, inclusive um recurso, como um arquivo aberto, que tem um dono só e não pode ser copiado. Dentro de um molde, o compilador trata um `T` como trataria o tipo mais restrito.

`take` retira o valor de um lugar e deixa ali o valor zerado do tipo. O dono passa a ser quem recebeu, e a posição do array continua válida. Para os tipos simples, é uma cópia e uma escrita de zeros. `take` faz parte da linguagem, como `wrap` e `checked`, e serve fora dos moldes também. O Capítulo 24 mostra o que é o valor zerado de um recurso.

Um molde que precisa mesmo copiar exige isso do tipo, com `T: Copy`, e passa a recusar recursos.

## Interfaces

Dentro de um molde, um `T` é um desconhecido. Você pode guardá-lo, entregá-lo e devolvê-lo, e mais nada. Para fazer qualquer outra coisa, o molde precisa dizer o que exige do tipo, e é isso que uma interface declara.

Uma **interface** é uma lista de funções que um tipo precisa ter:

```c
interface Sensor {
    str name(const ref Self sensor);
    i32 read(ref Self sensor);
}
```

`Self` representa o tipo que satisfaz a interface. Esta diz: um tipo é um `Sensor` se existir uma função `name` que o recebe para leitura e devolve um texto, e uma função `read` que o recebe para alteração e devolve um número.

### Satisfazer uma interface

Um tipo satisfaz uma interface quando declara isso, depois do nome, e traz dentro das chaves as funções pedidas:

```c
struct Thermometer : Sensor {
    u8 pin;
    i32 offset;

    str name(const ref Self t) {
        return "temperatura";
    }

    i32 read(ref Self t) {
        return adc_read(t.pin) + t.offset;
    }
}
```

A declaração e as funções ficam no mesmo lugar. Quem lê a struct vê o que ela promete ser e, logo abaixo dos campos, como cumpre a promessa. Dentro da struct, `Self` é a própria struct.

Uma função escrita dentro da struct é uma função como as outras: pode ser chamada como `probe.read()` ou como `read(&probe)`. Só o lugar muda. Numa struct sem parâmetros, só as funções das interfaces declaradas vão ali dentro. As demais continuam fora, como em todos os capítulos até aqui. A struct genérica é a exceção que você já viu, porque nela escrever dentro evita repetir os parâmetros.

`Thermometer` é um `Sensor`. Uma função genérica pode exigir a interface e usar o que ela promete:

```c
void log<S: Sensor>(ref S sensor) {
    io.println("{}: {}", sensor.name(), sensor.read());
}
```

```c
Thermometer probe = { .pin = 3 };
log(&probe);
```

A declaração é obrigatória, por dois motivos.

O primeiro é que ter funções com os mesmos nomes não quer dizer ter o mesmo significado. Num programa grande há muitas interfaces pequenas, e nomes como `read`, `name` e `reset` aparecem em todo lugar. Um tipo `Book` com uma função `read` não é um sensor, e sem a declaração ele seria aceito como um por coincidência.

O segundo é que a declaração é conferida no próprio tipo. Se uma função falta, ou tem a assinatura errada, o erro aparece ali, para quem escreveu o tipo, mesmo que ninguém o tenha usado ainda como sensor:

**Não compila**

```c
struct Barometer : Sensor {
    u8 pin;

    str name(const ref Self b) {
        return "pressão";
    }
}
```

```console
error[E0704]: `Barometer` declares `Sensor`, and `read(ref Self)` is missing from the struct
 --> exemplo.grz:1:20
```

Um tipo pode declarar várias interfaces, separadas por vírgula: `struct Thermometer : Sensor, Show`.

Quem lê a primeira linha de uma struct fica sabendo tudo o que ela se propõe a ser.

### Tipos que já existem

A declaração na struct resolve os tipos que são seus. Para dar uma interface sua a um tipo que você não escreveu, como `u32` ou um tipo de outro pacote, a declaração é feita no módulo da interface, com `extend`. A forma é a mesma, com as funções dentro das chaves:

```c
interface Sensor {
    str name(const ref Self sensor);
    i32 read(ref Self sensor);
}

extend u32 : Sensor {
    str name(const ref Self value) {
        return "constante";
    }

    i32 read(ref Self value) {
        return i32(value);
    }
}
```

Há, portanto, dois lugares em que se pode dizer que um tipo satisfaz uma interface: junto do tipo, ou junto da interface. Um terceiro módulo, que não é dono de nenhum dos dois, não pode. Assim, para saber se um tipo é um `Sensor`, basta olhar dois arquivos.

### Interfaces com condição

Um tipo genérico às vezes só pode cumprir uma interface quando o seu parâmetro também cumpre. Um par só pode ser escrito na tela se os seus dois valores puderem. A condição vai na declaração, com `if`:

```c
struct Pair<T> : Show if T: Show {
    T first;
    T second;

    void show(const ref Self pair, ref io.Writer out) {
        out.print("({}, {})", pair.first, pair.second);
    }
}
```

Um `Pair<u32>` é `Show`, e pode aparecer num `io.println`. Um `Pair<fs.File>` não é, e continua sendo um tipo válido para todo o resto.

### O erro aparece no lugar certo

Uma interface é um contrato com dois lados, e o compilador confere cada um no seu lugar.

Quem escreve o molde só pode usar o que a interface promete. Foi o erro `E0701` do Capítulo 17: comparar um `T` sem ter exigido `Eq`.

Quem usa o molde precisa entregar um tipo que cumpre a interface:

**Não compila**

```c
u32 counter = 0;
log(&counter);
```

```console
error[E0702]: `u32` is not a `Sensor`
 --> main.grz:9:5
  note: `u32` does not declare `Sensor`
```

A mensagem fala do seu código e diz o que falta. Ela não mostra nenhuma linha de dentro de `log`, porque `log` já foi conferida e está correta.

### Mais de uma exigência

Um parâmetro pode exigir várias interfaces, com `+`:

```c
void record<T: Eq + Show>(ref List<T, 16> seen, T value) {
```

### As interfaces da biblioteca

Estas interfaces vêm com a linguagem, e os operadores e as coleções se apoiam nelas:

| Interface | Função exigida | O que habilita |
| --- | --- | --- |
| `Eq` | `bool eq(const ref Self a, const ref Self b)` | `==` e `!=` |
| `Ord` | `bool less(const ref Self a, const ref Self b)` | `<`, `<=`, `>`, `>=`, ordenação |
| `Hash` | `u64 hash(const ref Self value)` | Servir de chave num `Map` |
| `Show` | `void show(const ref Self value, ref io.Writer out)` | Aparecer num `{}` de `io.println` |
| `Add`, `Sub`, `Mul` | `Self add(Self a, Self b)`, e assim por diante | `+`, `-`, `*` |
| `Copy` | Nenhuma | Ser copiado em vez de movido |

Os tipos primitivos satisfazem as que fazem sentido para eles. Três delas são a única exceção à declaração obrigatória, porque o compilador as deduz dos campos, pela regra que você viu no Capítulo 8 para o `==`: uma struct ou um enum é `Eq`, `Hash` ou `Copy` quando todos os seus campos são. Elas não dependem de função nenhuma escrita por você, e portanto não há coincidência possível. É por isso que uma struct só de números já serve de chave num `Map`.

As outras você declara e escreve, e com isso os operadores passam a valer para o seu tipo:

```c
struct Task : Ord {
    u32 wake_at;
    u8 priority;

    bool less(const ref Self a, const ref Self b) {
        return a.wake_at < b.wake_at;
    }
}
```

Agora `first < second` compila para duas tarefas, e uma lista de tarefas pode ser ordenada. Não há sintaxe especial para definir um operador: `a < b` é uma chamada a `less(a, b)`.

### Métodos para todos os tipos de uma interface

Uma função genérica pode ser chamada com ponto, como qualquer outra. Escrita sobre uma interface, ela vira um método de todos os tipos que a satisfazem, inclusive os que ainda não existem:

```c
i32 hottest<S: Sensor>(ref S sensor, u32 samples) {
    i32 best = sensor.read();
    for (i in 1..samples) {
        i32 value = sensor.read();
        if (value > best) {
            best = value;
        }
    }
    return best;
}
```

```c
i32 peak = probe.hottest(10);
```

### Quando há mais de uma implementação

Um tipo pode ter mais de um jeito razoável de ser ordenado. Tarefas podem ser comparadas pela hora ou pela prioridade. Para que a escolha nunca mude em silêncio, a regra é esta:

- A função que acompanha a declaração, dentro da struct ou do `extend`, é a **canônica**. Ela vale no programa todo, sem anotação.
- Outro módulo pode escrever uma alternativa, mas ela nunca é escolhida sozinha. Quem a quer precisa nomeá-la, com `with`:

```c
bool by_priority(const ref Task a, const ref Task b) {
    return a.priority > b.priority;
}

void reorder(ref List<Task, 16> tasks) {
    sort<Task with by_priority>(&tasks);
}
```

Acrescentar um `import` nunca troca a função que uma comparação chama. Quem vem do Rust reconhece o problema que a regra de coerência resolve lá, com uma saída a mais: a implementação alternativa é permitida, desde que apareça escrita no uso.

### Um alocador qualquer

No Capítulo 16, a função `squares` recebia uma `mem.Arena`, e só servia para arenas. Os alocadores da biblioteca satisfazem a interface `mem.Allocator`, e uma função escrita sobre ela aceita todos:

```c
List<u32>!mem.Error squares<A: mem.Allocator>(const ref A alloc, u32 count) {
    List<u32> result = list.new(alloc);
    try result.reserve(count);
    for (i in 0..count) {
        try result.push(i * i);
    }
    return result;
}
```

A mesma função roda com uma arena num microcontrolador e com `mem.heap` num computador. Um alocador escrito por você entra do mesmo jeito, bastando declarar a interface e escrever na struct as funções que ela pede.

### Uma versão só, com `dyn`

Um molde gera uma cópia por tipo. Num programa com trinta tipos de sensor, `log` aparece trinta vezes no executável. Quando o espaço importa mais que a velocidade, `dyn` pede uma versão só:

```c
void log(ref dyn Sensor sensor) {
    io.println("{}: {}", sensor.name(), sensor.read());
}
```

Um `ref dyn Sensor` é uma referência para um valor de qualquer tipo que seja um `Sensor`, acompanhada de uma tabela com as funções daquele tipo. A chamada `log(&probe)` é escrita do mesmo jeito. A diferença está no custo: cada chamada a `name` ou `read` passa pela tabela, o que custa uma leitura a mais e impede o compilador de embutir a função.

| | `<S: Sensor>` | `dyn Sensor` |
| --- | --- | --- |
| Cópias do código | Uma por tipo usado | Uma só |
| Custo da chamada | Nenhum | Uma leitura de tabela |
| Tipos diferentes na mesma coleção | Não | Sim |

Use o molde por padrão, e `dyn` quando medir que o tamanho virou problema, ou quando precisar tratar tipos diferentes numa mesma lista.

## A origem das referências

No Capítulo 6 você aprendeu que uma referência não pode viver mais que a sua origem, e que a origem fica congelada enquanto a referência é usada. Dentro de uma função, o compilador acompanha cada referência sozinho. Numa chamada, ele só enxerga a assinatura, e precisa saber de onde vem o que a função devolve.

A regra, que você usa desde o Capítulo 5 sem escrever nada, é a mais segura possível: **o que uma função devolve pode vir de qualquer referência que ela recebeu.**

```c
str longest(str a, str b) {
    if (a.len >= b.len) {
        return a;
    }
    return b;
}
```

Para quem chama, o resultado de `longest(x, y)` depende de `x` e de `y`. Os dois ficam congelados enquanto o resultado for usado. Aqui a regra acerta em cheio, porque o resultado pode mesmo ser qualquer um dos dois.

### Quando a regra é cautelosa demais

```c
str first_word(str text, const u8[] separators) {
    for (i in 0..text.len) {
        for (mark in separators) {
            if (text[i] == mark) {
                return text[0..i];
            }
        }
    }
    return text;
}
```

O resultado é sempre um pedaço de `text`. Só que a assinatura não diz isso, e quem chama paga pela cautela:

**Não compila**

```c
u8[4] marks = { ' ', ',', ';', 0 };
str word = first_word(line, marks);
marks[3] = '.';
io.println("{}", word);
```

```console
error[E0501]: `marks` is changed while a reference to it is still in use
 --> exemplo.grz:3:1
  note: `word` may be a reference to `marks` since line 2
  note: `word` is used again on line 4
```

O programa está correto, e o compilador não tem como saber. A anotação `from` dá a ele a informação que falta:

```c
str first_word(str text, const u8[] separators) from(text) {
```

`from(text)` declara que o resultado vem só de `text`. Com isso `marks` fica livre logo depois da chamada, e o trecho acima compila.

A anotação é conferida. Se o corpo da função devolver algo que não vem do parâmetro declarado, o erro é dela:

**Não compila**

```c
str first_word(str text, str separators) from(text) {
    return separators;
}
```

```console
error[E0506]: the result is declared to come from `text`, and this comes from `separators`
 --> exemplo.grz:2:12
```

Quem conhece Rust reconhece aqui o papel dos parâmetros de lifetime. A informação é a mesma. A diferença é que em Grizzly ela só é escrita quando a regra padrão é cautelosa demais, e é escrita com os nomes dos parâmetros, sem uma segunda família de nomes para aprender.

### Structs com mais de uma referência

Quando o resultado é uma struct com referências, cada campo pode ter a sua origem. O `from` aceita o nome do campo:

```c
struct Entry {
    str key;
    str value;
}

Entry split(str line, str fallback) from(.key: line, .value: line, fallback) {
```

O campo `key` vem de `line`, e o campo `value` pode vir de `line` ou de `fallback`.

### Guardar uma referência num parâmetro

Falta o caso que ficou em aberto no Capítulo 15: uma função que recebe uma coleção e guarda nela uma referência.

```c
struct Item {
    str name;
    u32 quantity;
}

void!mem.Error add(ref List<Item> items, const ref mem.Arena arena, str name, u32 quantity) {
    Item item = { .name = try arena.copy(name), .quantity = quantity };
    try items.push(item);
}
```

**Não compila**

```console
error[E0508]: a reference to `arena` is stored in `items`, and the signature does not say so
 --> exemplo.grz:8:20
  note: write `from(items: arena)` to declare it
```

Sem saber disso, quem chama poderia reiniciar a arena e continuar usando a lista, com os nomes apontando para memória devolvida. A assinatura precisa contar:

```c
void!mem.Error add(ref List<Item> items, const ref mem.Arena arena, str name, u32 quantity)
    from(items: arena) {
```

`from(items: arena)` declara que, depois da chamada, `items` pode guardar referências para `arena`. Quem chama passa a ser conferido: a arena fica congelada enquanto a lista for usada. Repare que `name` não aparece na anotação. O texto recebido é copiado, e não guardado, e o `buffer` de quem chamou fica livre.

A regra completa cabe em três linhas:

| Situação | O que escrever |
| --- | --- |
| O resultado pode vir de qualquer referência recebida | Nada |
| O resultado vem só de alguns parâmetros | `from(a)` ou `from(a, b)` |
| A função guarda num parâmetro uma referência a outro | `from(destino: origem)` |

### Generics e referências

Um molde usado com uma referência vira uma referência. Uma `Queue<str, 4>` guarda textos que moram em outro lugar, e por isso não pode viver mais que eles, nem ser devolvida para fora da função em que eles moram. Nada precisa ser escrito no molde para isso: a `Queue` do Capítulo 17 já funciona assim, e foi o que o primeiro exercício daquele capítulo mostrou.

## Resumo

- Um parâmetro de tipo, `T`, ou de valor, `usize N`, transforma uma struct ou uma função num molde. O compilador gera uma versão para cada uso, sem custo ao rodar.
- Os parâmetros de uma função são deduzidos pelos argumentos. `where` impõe condições aos parâmetros de valor.
- Dentro de um molde, um `T` só pode ser guardado e entregue. `take` retira um valor de um lugar e deixa o valor zerado.
- Uma interface é uma lista de funções. Um tipo a satisfaz quando a declara, em `struct Nome : Interface` ou com `extend` no módulo da interface, e traz as funções dentro das chaves. `T: Interface` exige isso num molde.
- O erro aparece do lado de quem descumpriu: no molde, se ele usa o que não exigiu, ou no uso, se o tipo não cumpre.
- Os operadores são chamadas a funções de interface: `==` é `eq`, `<` é `less`.
- A implementação do módulo do tipo vale sempre. Uma alternativa só vale quando nomeada com `with`.
- `dyn Interface` troca uma cópia por tipo por uma versão só, ao custo de uma leitura de tabela por chamada.
- O resultado de uma função pode vir de qualquer referência recebida. `from` restringe a origem, e declara quando uma referência é guardada num parâmetro.

A `generic-queue` está escrita, e o compilador garante muito sobre ela: nenhuma posição fora do array, nenhum tipo trocado, nenhuma referência solta. Ele não garante que a fila devolve os elementos na ordem em que entraram. No Capítulo 19 você vai escrever os testes que conferem isso.
