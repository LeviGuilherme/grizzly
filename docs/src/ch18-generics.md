# Generics, interfaces e a origem das referências

> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 18 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 17](ch17-generic-queue.md) você escreveu a fila do protocolo, que serve para qualquer tipo e qualquer capacidade.
>
> **Você precisa de:** as structs e os métodos do [Capítulo 8](ch08-structs.md) e as referências do [Capítulo 6](ch06-dono-unico.md).
>
> **Neste capítulo.** Os generics, que são os moldes, as interfaces, que dizem o que um molde exige, e a anotação `from`, que diz de onde vem uma referência devolvida.
>
> **Depois.** O [Capítulo 19](ch19-testes-pratica.md) escreve os testes da fila, e o [Capítulo 22](ch22-closures-iteradores.md) mostra a interface dos iteradores.
>
> **Termos.** O *protocolo* é a biblioteca `wire`, com o código que o aparelho e o condutor têm em comum. O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Um *iterador* é um valor que entrega outros, um de cada vez. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte III](parte-3.md).

No Capítulo 17 você escreveu uma fila que serve para qualquer tipo e qualquer capacidade, e precisou de `T: Eq` para comparar elementos. Este capítulo explica as três ferramentas que permitem escrever código válido para muitos tipos: os **generics**, que são os moldes, as **interfaces**, que dizem o que um molde exige, e a anotação **`from`**, que diz de onde vem uma referência devolvida.

## Generics

Um **parâmetro** entre `<` e `>` transforma uma struct ou uma função num molde. Há dois tipos de parâmetro:

| Parâmetro | Escrita | O que representa |
| --- | --- | --- |
| De tipo | `T` | Um tipo qualquer |
| De valor | `usize N` | Um valor conhecido na compilação |

```c,grizzly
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

O argumento de um parâmetro de valor segue a regra do tamanho de um array, do Capítulo 4: um número, um parâmetro de valor ou uma constante inteira, também de outro módulo. Com `const usize SLOTS = 8;`, `Queue<u8, SLOTS>` e `Queue<u8, 8>` são o mesmo tipo, e `Queue<u8, limits.SLOTS>` usa a constante `pub` do módulo `limits`.

### Dedução

Ao usar uma struct genérica, você escreve os argumentos: `Pair<u32>`, `Queue<u8, 4>`. Ao chamar uma função genérica, o compilador os deduz pelos argumentos da chamada:

```c,grizzly
u32 smaller = pick(true, 10, 20);
```

Quando a dedução não tem de onde tirar a resposta, o compilador pede que você escreva, e a forma é a mesma da declaração: `pick<u32>(true, 10, 20)`.

### Uma versão para cada uso

Para cada combinação de argumentos que o programa usa, o compilador gera uma cópia do código com os tipos no lugar. `Queue<u8, 4>` e `Queue<Reading, 8>` viram duas structs e dois conjuntos de funções no C gerado, sem nada em comum.

A consequência boa é que um molde não custa nada ao rodar. O código gerado é o que você escreveria à mão para aquele tipo. A consequência a vigiar é o tamanho do programa: vinte usos diferentes são vinte cópias. Mais adiante neste capítulo você verá a alternativa, para quando o espaço importa mais.

Uma função genérica pode chamar a si mesma com outro tipo, como uma `grow<T>` que embrulha o valor numa `Node<T>` e chama `grow` de novo com ela. Cada chamada pede uma versão nova, `grow<Node<T>>`, depois `grow<Node<Node<T>>>`, e a cadeia nunca terminaria. Por isso o compilador para em 64 níveis e aponta o uso que passou do limite com `E0707`.

### Métodos de uma struct genérica

Os métodos de uma struct genérica não declaram os parâmetros de novo. Dentro da struct eles já são conhecidos, e `Self` é a struct com os parâmetros que tiver:

```c,grizzly
struct Pair<T> {
    T first;
    T second;

    Pair<T> swapped(Self pair) {
        return { .first = pair.second, .second = pair.first };
    }
}
```

Uma função que não recebe a struct é chamada pelo nome do tipo, com os argumentos dele. Se `Pair` tivesse uma `of(T value)`, a chamada seria `Pair<u32>.of(7)`.

Um método que exige do tipo mais do que a struct exige diz isso com `where`. Foi o caso de `contains` no Capítulo 17, que só existe nas filas cujo `T` pode ser comparado:

```c,grizzly
    pub bool contains(const ref Self queue, T value) where T: Eq {
```

### Condições sobre valores

Uma `Queue<u8, 0>` não faz sentido, e o código do Capítulo 17 dividiria por zero ao usá-la. Uma cláusula `where` impõe uma condição aos parâmetros de valor:

```c,grizzly
pub struct Queue<T, usize N> : Zero where N > 0 {
    T[N] data;
    usize head;
    usize count;
}
```

**Não compila**

```c,grizzly
Queue<u8, 0> empty = {};
```

```console
error[E0703]: `Queue<u8, 0>` does not meet `N > 0`
 --> main.grz:4:5
  |
4 |     Queue<u8, 0> empty = {};
  |     ^^^^^^^^^^^^ `N` is 0
```

O defeito deixou de ser um trap ao rodar e passou a ser um erro de compilação, no lugar em que foi cometido.

### Generics e valores que não se copiam

Há uma linha do Capítulo 17 que merece explicação:

```c,grizzly
    T value = take(queue.data[queue.head]);
```

Quando os elementos eram bytes, ler uma posição do array era copiar. Um `T` pode ser qualquer tipo, inclusive um recurso, como um arquivo aberto, que tem um dono só e não pode ser copiado. Dentro de um molde, o compilador trata um `T` como trataria o tipo mais restrito.

`take` retira o valor de um lugar e deixa ali o valor zerado do tipo. O dono passa a ser quem recebeu, e a posição do array continua válida. Para os tipos simples, é uma cópia e uma escrita de zeros. `take` faz parte da linguagem, como `wrap` e `checked`, e serve fora dos moldes também. O Capítulo 24 mostra o que é o valor zerado de um recurso.

Um molde que precisa mesmo copiar exige isso do tipo, com `T: Copy`, e passa a recusar recursos.

## Interfaces

Dentro de um molde, um `T` é um desconhecido. Você pode guardá-lo, entregá-lo e devolvê-lo, e mais nada. Para fazer qualquer outra coisa, o molde precisa dizer o que exige do tipo, e é isso que uma interface declara.

Uma **interface** é uma lista de funções que um tipo precisa ter:

```c,grizzly
interface Sensor {
    str name(const ref Self sensor);
    i32 read(ref Self sensor);
}
```

`Self` representa o tipo que satisfaz a interface. Esta diz: um tipo é um `Sensor` se existir uma função `name` que o recebe para leitura e devolve um texto, e uma função `read` que o recebe para alteração e devolve um número.

### Satisfazer uma interface

Um tipo satisfaz uma interface quando declara isso, depois do nome, e traz entre os seus métodos as funções pedidas:

```c,grizzly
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

A declaração e os métodos ficam no mesmo lugar. Quem lê a struct vê o que ela promete ser e, logo abaixo dos campos, como cumpre a promessa.

`Thermometer` é um `Sensor`. Uma função genérica pode exigir a interface e usar o que ela promete:

```c,grizzly
void log<S: Sensor>(ref S sensor) {
    i32 value = sensor.read();
    io.println("{}: {value}", sensor.name());
}
```

```c,grizzly
Thermometer probe = { .pin = 3 };
log(&probe);
```

A leitura tem uma linha só dela. O texto que `name` devolve pode ser uma parte do próprio sensor, e `read` altera o sensor. Com as duas chamadas no mesmo `println`, o texto ainda estaria esperando para ser escrito quando o sensor mudasse, e o compilador recusa isso (Capítulo 6).

A declaração é obrigatória, por dois motivos.

O primeiro é que ter funções com os mesmos nomes não quer dizer ter o mesmo significado. Num programa grande há muitas interfaces pequenas, e nomes como `read`, `name` e `reset` aparecem em todo lugar. Um tipo `Book` com uma função `read` não é um sensor, e sem a declaração ele seria aceito como um por coincidência.

O segundo é que a declaração é conferida no próprio tipo. Se uma função falta, ou tem a assinatura errada, o erro aparece ali, para quem escreveu o tipo, mesmo que ninguém o tenha usado ainda como sensor:

**Não compila**

```c,grizzly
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
  |
1 | struct Barometer : Sensor {
  |                    ^^^^^^ `Sensor` requires `read`
```

Um tipo pode declarar várias interfaces, separadas por vírgula: `struct Thermometer : Sensor, Show`.

Duas interfaces declaradas no mesmo tipo não podem pedir uma função com o mesmo nome. Uma função só responderia pelas duas, e nada garante que elas queiram dizer a mesma coisa com esse nome:

**Não compila**

```c,grizzly
struct Probe : Sensor, Reader {
    u8 pin;
}
```

```console
error[E0705]: `Sensor` and `Reader` both require a function named `read`
 --> exemplo.grz:1:24
  |
1 | struct Probe : Sensor, Reader {
  |                        ^^^^^^ the second interface with `read`
  help: declare one of them on a struct that holds a `Probe`
```

A saída é a do fim deste capítulo para as ordens alternativas: uma das interfaces é declarada num tipo próprio, que embrulha o primeiro.

Quem lê a primeira linha de uma struct fica sabendo tudo o que ela se propõe a ser.

### Tipos que já existem

A declaração na struct resolve os tipos que são seus. Para dar uma interface sua a um tipo que você não escreveu, como `u32` ou um tipo de outro pacote, a declaração é feita no módulo da interface, com `extend`. A forma é a mesma, com as funções dentro das chaves:

```c,grizzly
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

Há, portanto, dois lugares em que se pode dizer que um tipo satisfaz uma interface: junto do tipo, ou junto da interface. Um terceiro módulo, que não é dono de nenhum dos dois, não pode: o compilador recusa o `extend` com `E0706`. Assim, para saber se um tipo é um `Sensor`, basta olhar dois arquivos.

### Interfaces com condição

Um tipo genérico às vezes só pode cumprir uma interface quando o seu parâmetro também cumpre. Um par só pode ser escrito na tela se os seus dois valores puderem. A condição vai na declaração, com `if`:

```c,grizzly
struct Pair<T> : Show if T: Show {
    T first;
    T second;

    void show(const ref Self pair, ref io.Writer out) {
        out.print("({pair.first}, {pair.second})");
    }
}
```

Um `Pair<u32>` é `Show`, e pode aparecer num `io.println`. Um `Pair<fs.File>` não é, e continua sendo um tipo válido para todo o resto.

### O erro aparece no lugar certo

Uma interface é um contrato com dois lados, e o compilador confere cada um no seu lugar.

Quem escreve o molde só pode usar o que a interface promete. Foi o erro `E0701` do Capítulo 17: comparar um `T` sem ter exigido `Eq`.

Quem usa o molde precisa entregar um tipo que cumpre a interface:

**Não compila**

```c,grizzly
u32 counter = 0;
log(&counter);
```

```console
error[E0702]: `u32` is not a `Sensor`
 --> main.grz:9:9
  |
9 |     log(&counter);
  |         ^^^^^^^^ this is a `u32`
  note: `u32` does not declare `Sensor`
```

A mensagem fala do seu código e diz o que falta. Ela não mostra nenhuma linha de dentro de `log`, porque `log` já foi conferida e está correta.

### Mais de uma exigência

Um parâmetro pode exigir várias interfaces, com `+`:

```c,grizzly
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
| `Zero` | Nenhuma | Ser criado com `{}` fora do seu módulo, mesmo com campos privados |
| `Linear` | Nenhuma | Não poder ser abandonado, como você verá no Capítulo 24 |

Os tipos primitivos satisfazem as que fazem sentido para eles. Três delas são a única exceção à declaração obrigatória, porque o compilador as deduz dos campos, pela regra que você viu no Capítulo 8 para o `==`: uma struct ou um enum é `Eq`, `Hash` ou `Copy` quando todos os seus campos são. Elas não dependem de função nenhuma escrita por você, e portanto não há coincidência possível. É por isso que uma struct só de números já serve de chave num `Map`.

Durante uma execução, dois valores iguais dão sempre o mesmo `hash()`. De uma execução para outra o número muda, porque depende do número secreto do Capítulo 16. Por isso, não guarde um `hash()` num arquivo nem o mande para outro programa.

As outras você declara e escreve, e com isso os operadores passam a valer para o seu tipo:

```c,grizzly
struct Task : Ord {
    u32 wake_at;
    u8 priority;

    bool less(const ref Self a, const ref Self b) {
        return a.wake_at < b.wake_at;
    }
}
```

Agora `first < second` compila para duas tarefas, e uma lista de tarefas pode ser ordenada com `sort`, do Capítulo 16. Não há sintaxe especial para definir um operador: `a < b` é uma chamada a `a.less(b)`.

Com `Add`, `Sub` e `Mul` também valem `+=`, `-=` e `*=`: `a += b` é `a = a + b`.

### Funções para todos os tipos de uma interface

Uma função genérica escrita sobre uma interface serve a todos os tipos que a satisfazem, inclusive os que ainda não existem:

```c,grizzly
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

```c,grizzly
i32 peak = hottest(&probe, 10);
```

Uma interface também pode trazer métodos prontos, escritos dentro dela com corpo, que todo tipo que a satisfaz recebe. O Capítulo 22 mostra essa forma com os iteradores.

### Uma implementação por tipo

Um tipo cumpre cada interface de um jeito só, o que foi escrito junto da declaração. Não há como outro módulo trocar a comparação de `Task` às escondidas, e acrescentar um `import` nunca muda a função que um `<` chama.

Às vezes um tipo tem mais de um jeito razoável de ser ordenado. Tarefas podem ser comparadas pela hora ou pela prioridade. A segunda ordem ganha um tipo próprio, que embrulha o primeiro:

```c,grizzly
struct ByPriority : Ord {
    Task task;

    bool less(const ref Self a, const ref Self b) {
        return a.task.priority > b.task.priority;
    }
}
```

Uma lista de `ByPriority` é ordenada pela prioridade, e o nome do tipo diz isso a quem lê. A struct com um campo só não custa nada: na memória, ela é o próprio `Task`.

### Um alocador qualquer

No Capítulo 16, a função `squares` recebia uma `mem.Arena`, e só servia para arenas. Os alocadores da biblioteca satisfazem a interface `mem.Allocator`, e uma função escrita sobre ela aceita todos:

```c,grizzly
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

```c,grizzly
void log(ref dyn Sensor sensor) {
    i32 value = sensor.read();
    io.println("{}: {value}", sensor.name());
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

```c,grizzly
str longest(str a, str b) {
    if (a.len() >= b.len()) {
        return a;
    }
    return b;
}
```

Para quem chama, o resultado de `longest(x, y)` depende de `x` e de `y`. Os dois ficam congelados enquanto o resultado for usado. Aqui a regra acerta em cheio, porque o resultado pode mesmo ser qualquer um dos dois.

### Quando a regra é cautelosa demais

```c,grizzly
str first_word(str text, const u8[] separators) {
    for (i in 0..text.len()) {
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

```c,grizzly
u8[4] marks = { ' ', ',', ';', 0 };
str word = first_word(line, marks);
marks[3] = '.';
io.println("{word}");
```

```console
error[E0501]: `marks` is changed while a reference to it is still in use
 --> exemplo.grz:3:1
  |
3 | marks[3] = '.';
  | ^^^^^ `marks` is changed here
  note: `word` may be a reference to `marks` since line 2
  note: `word` is used again on line 4
```

O programa está correto, e o compilador não tem como saber. A anotação `from` dá a ele a informação que falta:

```c,grizzly
str first_word(str text, const u8[] separators) from(text) {
```

`from(text)` declara que o resultado vem só de `text`. Com isso `marks` fica livre logo depois da chamada, e o trecho acima compila.

A anotação é conferida. Se o corpo da função devolver algo que não vem do parâmetro declarado, o erro é dela:

**Não compila**

```c,grizzly
str first_word(str text, str separators) from(text) {
    return separators;
}
```

```console
error[E0506]: the result is declared to come from `text`, and this comes from `separators`
 --> exemplo.grz:2:12
  |
2 |     return separators;
  |            ^^^^^^^^^^ this comes from `separators`
```

Quem conhece Rust reconhece aqui o papel dos parâmetros de lifetime. A informação é a mesma. A diferença é que em Grizzly ela só é escrita quando a regra padrão é cautelosa demais, e é escrita com os nomes dos parâmetros, sem uma segunda família de nomes para aprender.

### Guardar uma referência num parâmetro

Falta o caso que ficou em aberto no Capítulo 15: uma função que recebe uma coleção e guarda nela uma referência.

```c,grizzly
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
  |
8 |     try items.push(item);
  |                    ^^^^ `item.name` refers to `arena`
  help: write `from(items: arena)` to declare it
```

Sem saber disso, quem chama poderia reiniciar a arena e continuar usando a lista, com os nomes apontando para memória devolvida. A assinatura precisa contar:

```c,grizzly
void!mem.Error add(ref List<Item> items, const ref mem.Arena arena, str name, u32 quantity)
    from(items: arena) {
```

`from(items: arena)` declara que, depois da chamada, `items` pode guardar referências para `arena`. Quem chama passa a ser conferido: a arena fica congelada enquanto a lista for usada. Repare que `name` não aparece na anotação. O texto recebido é copiado, e não guardado, e o `buffer` de quem chamou fica livre.

A regra completa cabe em quatro linhas:

| Situação | O que escrever |
| --- | --- |
| O resultado pode vir de qualquer referência recebida | Nada |
| O resultado vem só de alguns parâmetros | `from(a)` ou `from(a, b)` |
| O resultado vem do lugar para onde aponta um campo de um parâmetro | `from(it.rest)` |
| A função guarda num parâmetro uma referência a outro | `from(destino: origem)` |

A forma com o campo aparece no Capítulo 22, com os iteradores.

As mesmas anotações valem para qualquer slice só para leitura que uma função devolve, seja um `str` ou um `const T[]` de qualquer tipo de elemento: `const u32[] first(const u32[] values, str label) from(values)` declara que o resultado vem só de `values`.

### Generics e referências

Um molde usado com uma referência vira uma referência. Uma `Queue<str, 4>` guarda textos que moram em outro lugar, e por isso não pode viver mais que eles, nem ser devolvida para fora da função em que eles moram. Nada precisa ser escrito no molde para isso: a `Queue` do Capítulo 17 já funciona assim, e foi o que o primeiro exercício daquele capítulo mostrou.

## Resumo

- Um parâmetro de tipo, `T`, ou de valor, `usize N`, transforma uma struct ou uma função num molde. O compilador gera uma versão para cada uso, sem custo ao rodar.
- Os parâmetros de uma função são deduzidos pelos argumentos. `where` impõe condições aos parâmetros de valor.
- Dentro de um molde, um `T` só pode ser guardado e entregue. `take` retira um valor de um lugar e deixa o valor zerado.
- Uma interface é uma lista de funções. Um tipo a satisfaz quando a declara, em `struct Nome : Interface` ou com `extend` no módulo da interface, e traz as funções dentro das chaves. `T: Interface` exige isso num molde.
- O erro aparece do lado de quem descumpriu: no molde, se ele usa o que não exigiu, ou no uso, se o tipo não cumpre.
- Os operadores são chamadas a funções de interface: `==` é `eq`, `<` é `less`.
- Um tipo cumpre cada interface de um jeito só. Uma segunda ordem ou comparação ganha um tipo próprio, que embrulha o primeiro.
- `dyn Interface` troca uma cópia por tipo por uma versão só, ao custo de uma leitura de tabela por chamada.
- O resultado de uma função pode vir de qualquer referência recebida. `from` restringe a origem, e declara quando uma referência é guardada num parâmetro.

A fila do `wire` está escrita, e o compilador garante muito sobre ela: nenhuma posição fora do array, nenhum tipo trocado, nenhuma referência solta. Ele não garante que a fila devolve os elementos na ordem em que entraram. No Capítulo 19 você vai escrever os testes que conferem isso.
