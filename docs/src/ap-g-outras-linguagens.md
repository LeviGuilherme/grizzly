# Apêndice G: vindo de outras linguagens

Este apêndice é para quem programa em C++, C#, Java, Go ou JavaScript. Cada parte fala de uma linguagem, e diz o que se escreve de outro jeito, o que não existe e o que fica no lugar, e por onde ler o livro. Leia a seção seguinte e depois só a parte da sua linguagem. Para quem vem do C, há o [Apêndice F](ap-f-vindo-do-c.md), que também mostra como levar um projeto para Grizzly.

## O que muda para todos {#para-todos}

O `if`, o `while`, o `return`, os operadores, as chaves e as chamadas de função são os que você conhece. Seis coisas são diferentes em relação às cinco linguagens:

| Assunto | Em Grizzly | Onde está explicado |
| --- | --- | --- |
| Um número inteiro que passa do limite | O programa para com um *trap*, a parada que mostra o arquivo e a linha. `wrap(...)` pede que o número dê a volta | [Capítulo 4](ch04-conceitos-comuns.md) |
| Um tipo inteiro que não guarda todos os valores do outro | A conversão é escrita: `u8(total)` | [Capítulo 4](ch04-conceitos-comuns.md) |
| Um valor que pode faltar | O tipo diz: `T?`. Sem conferir, o valor não pode ser usado | [Capítulo 10](ch10-enums.md) |
| Uma função que pode falhar | O tipo do resultado diz: `T!E`. Quem chama escreve o que fazer, e `try` passa o erro adiante | [Capítulo 12](ch12-erros.md) |
| Uma função que altera o que recebe | A chamada mostra: `sort(&items)`. Sem o `&`, a função só lê | [Capítulo 6](ch06-dono-unico.md) |
| A memória | Cada valor tem um dono, e acaba quando o dono acaba. O compilador recusa o uso de um valor que acabou | [Capítulo 6](ch06-dono-unico.md) |

Quem vem de uma linguagem com coletor de lixo vai sentir mais a última linha. O [Capítulo 6](ch06-dono-unico.md) é o que mais vale a pena ler devagar, seja qual for a sua linguagem.

## C++ {#cpp}

Você já pensa em donos, em destrutores e em referências. A diferença é que aqui o compilador confere o que em C++ é um costume da equipe.

| Em C++ | Em Grizzly | Onde está explicado |
| --- | --- | --- |
| `const T&` e `T&` como parâmetro | `const ref T` e `ref T`, com `&` na chamada para alterar | [Capítulo 6](ch06-dono-unico.md) |
| `std::move(x)` | Nada: um recurso passado por valor é movido, e usar `x` depois não compila | [Capítulo 6](ch06-dono-unico.md) |
| `~Connection()` | A interface `Drop` | [Capítulo 24](ch24-pools.md) |
| `std::span<T>`, `std::string_view` | `T[]` e `str`, que não podem viver mais do que os dados | [Capítulo 6](ch06-dono-unico.md) |
| `std::vector<T>`, `std::string`, `std::unordered_map<K, V>` | `List<T>`, `Text` e `Map<K, V>`, com um alocador ou com a capacidade no tipo | [Capítulo 16](ch16-colecoes.md) |
| `std::optional<T>`, `std::expected<T, E>` | `T?` e `T!E` | [Capítulo 10](ch10-enums.md) e [Capítulo 12](ch12-erros.md) |
| `std::variant` e `std::visit` | Um `enum` com dados e um `switch`, que não deixa esquecer um caso | [Capítulo 10](ch10-enums.md) |
| `template <typename T>` com `requires` | `<T: Interface>`. O molde é conferido uma vez, antes de ser usado | [Capítulo 18](ch18-generics.md) |
| `constexpr` | Toda função que pode rodar na compilação | [Capítulo 32](ch32-compilacao.md) |
| `virtual` | Uma interface e `ref dyn I` | [Capítulo 18](ch18-generics.md) |
| `std::thread`, `std::mutex` | Um grupo de tarefas, e `Mutex<T>` com os dados dentro | [Capítulo 26](ch26-concorrencia.md) |
| `#include` e `namespace` | `import`, e cada arquivo é um módulo | [Capítulo 14](ch14-modulos.md) |

O que não existe:

| Em C++ | O que fica no lugar |
| --- | --- |
| Herança | Um campo com o outro valor, e interfaces |
| Exceções | `T!E` |
| Construtores e sobrecarga de nomes | Funções com nomes diferentes, como `Queue.with_room(8)` |
| `std::shared_ptr` e ciclos de ponteiros | Um pool, com handles no lugar dos ponteiros: [Capítulo 24](ch24-pools.md) |
| Conversões implícitas definidas por um tipo | Uma função com nome |
| Comportamento indefinido fora de `unsafe` | Um erro do compilador ou um trap |

O destrutor roda nos mesmos lugares em que rodaria em C++. Aqui `second` foi movida para a função, e por isso acaba antes de `first`:

```c,grizzly
import std.io;

struct Connection : Drop {
    u32 id;

    void drop(ref Self connection) {
        io.println("fecha {connection.id}");
    }
}

void use_it(Connection connection) {
    io.println("usa {connection.id}");
}

void main() {
    Connection first = { .id = 1 };
    Connection second = { .id = 2 };
    use_it(second);
    io.println("fim da main");
}
```

```console
$ grizzly run exemplo.grz
usa 2
fecha 2
fim da main
fecha 1
```

Se a `main` usasse `second` depois da chamada, o programa não compilaria. Em C++ ele compilaria, e leria um objeto de onde o valor já saiu.

**Por onde ler.** Passe depressa pelos capítulos da [Parte I](parte-1.md). Leia com calma o [Capítulo 6](ch06-dono-unico.md), pelas duas regras das referências, e o [Capítulo 24](ch24-pools.md), pelos pools.

## C# {#csharp}

As structs de C# são o ponto de partida: em Grizzly todo tipo é um valor, como elas, e não há `class`.

| Em C# | Em Grizzly | Onde está explicado |
| --- | --- | --- |
| `struct` | `struct`, com métodos. O valor recebido é um parâmetro com nome | [Capítulo 8](ch08-structs.md) |
| `in T` e `ref T` | `const ref T` e `ref T` | [Capítulo 6](ch06-dono-unico.md) |
| `Span<T>`, `ReadOnlySpan<T>` | `T[]` e `const T[]` | [Capítulo 6](ch06-dono-unico.md) |
| `string` | `str` para ler, e `Text` para guardar. Os dois são UTF-8 | [Capítulo 16](ch16-colecoes.md) |
| `List<T>`, `Dictionary<K, V>` | `List<T>` e `Map<K, V>`, com um alocador | [Capítulo 16](ch16-colecoes.md) |
| `int?`, `string?`, `??` | `T?` e `else`, para qualquer tipo: `items.pop() else 0` | [Capítulo 10](ch10-enums.md) |
| `throw` e `catch` | `return` de um erro, e `try` com `else` | [Capítulo 12](ch12-erros.md) |
| `using var file = ...` | Nada: o arquivo fecha quando o dono acaba | [Capítulo 24](ch24-pools.md) |
| `switch` com padrões | `switch`, que não deixa esquecer um caso | [Capítulo 10](ch10-enums.md) |
| `Where`, `Select`, `Take` | `filter`, `map` e `limit` | [Capítulo 22](ch22-closures-iteradores.md) |
| `interface`, `where T : I` | `interface`, `<T: I>` | [Capítulo 18](ch18-generics.md) |
| `$"{name}: {total}"` | `"{name}: {total}"`, dentro de `io.println` ou `text.format` | [Capítulo 4](ch04-conceitos-comuns.md) |
| `lock (obj)` | `Mutex<T>`, com os dados dentro | [Capítulo 26](ch26-concorrencia.md) |

O que não existe:

| Em C# | O que fica no lugar |
| --- | --- |
| Coletor de lixo | O dono de cada valor |
| `class` e herança | Structs e interfaces |
| `async` e `await` | Tarefas: o código que espera se escreve como o outro |
| Propriedades | Um campo `pub`, ou um método |
| Reflexão | Os campos de um tipo, percorridos na compilação: [Capítulo 32](ch32-compilacao.md) |
| `null` | `T?` |

Uma consulta se escreve na mesma ordem. Nada é calculado antes de o `for` pedir, e nenhuma memória é reservada:

```c,grizzly
import std.io;

struct Order {
    str client;
    u32 total;
}

void main() {
    Order[4] orders = {
        { .client = "Ana", .total = 120 },
        { .client = "Rui", .total = 40 },
        { .client = "Ana", .total = 80 },
        { .client = "Eva", .total = 300 },
    };

    u32 sum = 0;
    for (order in orders.iter().filter(o => o.total >= 80).limit(2)) {
        io.println("{order.client}: {order.total}");
        sum += order.total;
    }
    io.println("{sum}");
}
```

```console
$ grizzly run exemplo.grz
Ana: 120
Ana: 80
200
```

**Por onde ler.** Passe depressa pelos capítulos da [Parte I](parte-1.md) e pelo [Capítulo 8](ch08-structs.md). Leia com calma o [Capítulo 6](ch06-dono-unico.md) e o [Capítulo 16](ch16-colecoes.md), porque a memória que o coletor escondia agora tem um lugar escrito.

## Java {#java}

A sintaxe é parecida, e a maior diferença está no que uma variável guarda: em Java ela guarda uma referência para um objeto, e em Grizzly guarda o próprio valor.

| Em Java | Em Grizzly | Onde está explicado |
| --- | --- | --- |
| `b = a`, com objetos | `b = a` copia o valor, ou o move se ele for um recurso | [Capítulo 6](ch06-dono-unico.md) |
| `record` | `struct`, e o `==` compara os campos | [Capítulo 8](ch08-structs.md) |
| `a.equals(b)` | `a == b`, também para textos | [Capítulo 8](ch08-structs.md) |
| `String`, `StringBuilder` | `str` para ler, e `Text` para montar | [Capítulo 16](ch16-colecoes.md) |
| `ArrayList<T>`, `HashMap<K, V>` | `List<T>` e `Map<K, V>`. Os elementos podem ser números, sem `Integer` | [Capítulo 16](ch16-colecoes.md) |
| `Optional<T>` e `null` | `T?` | [Capítulo 10](ch10-enums.md) |
| `throws` e `catch` | `T!E`, e `try` com `else` | [Capítulo 12](ch12-erros.md) |
| `sealed interface` com `record` | Um `enum` com dados | [Capítulo 10](ch10-enums.md) |
| `interface` com `default` | `interface`, com funções que têm corpo | [Capítulo 22](ch22-closures-iteradores.md) |
| `<T extends I>` | `<T: I>`, com uma versão do código para cada tipo | [Capítulo 18](ch18-generics.md) |
| `try (var in = ...)` | Nada: o arquivo fecha quando o dono acaba | [Capítulo 24](ch24-pools.md) |
| `stream().filter(...).map(...)` | `iter().filter(...).map(...)` | [Capítulo 22](ch22-closures-iteradores.md) |
| `synchronized` | `Mutex<T>`, com os dados dentro | [Capítulo 26](ch26-concorrencia.md) |
| `@Test` | `@test` | [Capítulo 20](ch20-testes.md) |

O que não existe:

| Em Java | O que fica no lugar |
| --- | --- |
| Coletor de lixo | O dono de cada valor |
| `class`, `extends` e métodos `static` | Structs, interfaces e funções soltas |
| Uma classe em cada arquivo | Um módulo em cada arquivo, com quantos tipos precisar |
| `>>>` | `>>` num tipo sem sinal, como `u32` |
| Exceções que não aparecem na assinatura | Um erro na assinatura, ou um trap para um defeito do programa |
| Reflexão | Os campos de um tipo, percorridos na compilação: [Capítulo 32](ch32-compilacao.md) |

Um `enum` com dados faz o papel da interface `sealed` e dos seus `record`. Se um caso faltasse no `switch`, o programa não compilaria:

```c,grizzly
import std.io;

enum Shape {
    Circle(f64 radius),
    Box(f64 width, f64 height),
}

f64 area(Shape shape) {
    switch (shape) {
        case Shape.Circle(r): return 3.0 * r * r;
        case Shape.Box(w, h): return w * h;
    }
}

void main() {
    Shape[2] shapes = { Shape.Circle(1.0), Shape.Box(3.0, 4.0) };
    for (shape in shapes) {
        io.println("{}", area(shape));
    }
}
```

```console
$ grizzly run exemplo.grz
3
12
```

**Por onde ler.** Passe depressa pelos capítulos da [Parte I](parte-1.md). Leia com calma o [Capítulo 4](ch04-conceitos-comuns.md), na parte dos tipos sem sinal, e o [Capítulo 6](ch06-dono-unico.md), que explica o que muda quando a variável é o próprio valor.

## Go {#go}

Go e Grizzly têm muito em comum: uma ferramenta só para tudo, um formato único de código, erros que são valores, e canais. O que muda é quem confere.

| Em Go | Em Grizzly | Onde está explicado |
| --- | --- | --- |
| `x := 5` | `auto x = 5;`, ou o tipo escrito: `u32 x = 5;` | [Capítulo 4](ch04-conceitos-comuns.md) |
| `if err != nil { return err }` | `try` antes da chamada | [Capítulo 12](ch12-erros.md) |
| `v, err := f()` | `T v = f() else ...`, ou `try` com `else`. Um erro que ninguém olha não compila | [Capítulo 12](ch12-erros.md) |
| `nil` | `none`, só num `T?` | [Capítulo 10](ch10-enums.md) |
| `[]T` | `T[]`, que olha para dados de outro dono. Para crescer, `List<T>` | [Capítulo 16](ch16-colecoes.md) |
| `append(xs, v)` | `try xs.push(v)` | [Capítulo 16](ch16-colecoes.md) |
| `map[K]V` | `Map<K, V>`, sempre percorrido na mesma ordem | [Capítulo 16](ch16-colecoes.md) |
| `func (q *Queue) Push(v T)` | Um método dentro da struct, com `ref Self queue` | [Capítulo 8](ch08-structs.md) |
| Uma interface que o tipo cumpre sem dizer | O tipo diz quais interfaces cumpre: `struct Led : Show` | [Capítulo 18](ch18-generics.md) |
| `defer f.Close()` | `defer`, que roda no fim do bloco, e não da função. Um arquivo fecha sozinho | [Capítulo 12](ch12-erros.md) |
| `go f()` e `sync.WaitGroup` | `workers.spawn(...)` e `workers.join()`. Uma tarefa não vive mais do que o seu grupo | [Capítulo 26](ch26-concorrencia.md) |
| `make(chan T, 4)` | `Channel<T, 4>`, com uma ponta de envio e uma de recebimento | [Capítulo 26](ch26-concorrencia.md) |
| `select` | `select` | [Capítulo 26](ch26-concorrencia.md) |
| `go test -fuzz` | `grizzly test --fuzz` | [Capítulo 20](ch20-testes.md) |
| Um nome com maiúscula | `pub` | [Capítulo 14](ch14-modulos.md) |

O que não existe:

| Em Go | O que fica no lugar |
| --- | --- |
| Coletor de lixo | O dono de cada valor |
| `close(ch)` | O canal se encerra quando a última ponta de envio acaba |
| `panic` com `recover` | Um grupo supervisionado, que sabe qual tarefa parou: [Capítulo 26](ch26-concorrencia.md) |
| `any` | Um molde, `<T>`, ou um `enum` com dados |
| Um canal sem espaço, `make(chan T)` | Um canal de 1 lugar |
| Duas goroutines que alteram a mesma variável | Não compila |

Quatro tarefas mandam um resultado cada uma. Os nomes entre colchetes vão para dentro da tarefa, e com a última ponta de envio o canal se encerra:

```c,grizzly
import std.io;
import std.sync: Channel, Receiver, Sender;
import std.task;

void main() {
    Channel<u32, 4> sums = {};
    Receiver<u32> input = sums.receiver();
    task.Group workers = task.group();
    for (n in 1..u32(5)) {
        Sender<u32> output = sums.sender();
        workers.spawn([output, n] () => {
            _ = output.send(n * n);
        });
    }
    workers.join();

    u32 total = 0;
    while (input.receive() is some sum) {
        total += sum;
    }
    io.println("{total}");
}
```

```console
$ grizzly run exemplo.grz
30
```

**Por onde ler.** Passe depressa pelos capítulos da [Parte I](parte-1.md) e pelo [Capítulo 20](ch20-testes.md). Leia com calma o [Capítulo 6](ch06-dono-unico.md), pelas referências, e o [Capítulo 26](ch26-concorrencia.md), porque o compilador recusa a corrida de dados que `go run -race` só encontra quando ela acontece.

## JavaScript {#javascript}

Serve também para quem escreve TypeScript. A sintaxe das chaves é a mesma. O que é novo é que cada variável tem um tipo fixo, e que os números têm tamanho.

| Em JavaScript | Em Grizzly | Onde está explicado |
| --- | --- | --- |
| `let x = 5` | `u32 x = 5;`, ou `auto x = 5;` | [Capítulo 4](ch04-conceitos-comuns.md) |
| `const MAX = 10` | `const u32 MAX = 10;` | [Capítulo 4](ch04-conceitos-comuns.md) |
| `number` | `f64` para números com vírgula. Para contar, um inteiro: `u32`, `i64`, `usize` | [Capítulo 4](ch04-conceitos-comuns.md) |
| `7 / 2` dá 3.5 | Entre dois inteiros a fração é descartada, e dá 3 | [Capítulo 4](ch04-conceitos-comuns.md) |
| `===` | `==`, e os dois lados precisam ter o mesmo tipo | [Capítulo 4](ch04-conceitos-comuns.md) |
| `if (name)` | `if (name.len() > 0)`. Uma condição é sempre um `bool` | [Capítulo 4](ch04-conceitos-comuns.md) |
| `` `${name}: ${total}` `` | `"{name}: {total}"`, dentro de `io.println` ou `text.format` | [Capítulo 4](ch04-conceitos-comuns.md) |
| `null`, `undefined` e `??` | `T?`, `none` e `else` | [Capítulo 10](ch10-enums.md) |
| `{ x: 1, y: 2 }` | Uma `struct`, com os campos declarados: `{ .x = 1, .y = 2 }` | [Capítulo 8](ch08-structs.md) |
| `[1, 2, 3]` | `u32[3]`, de tamanho fixo, ou uma `List<u32>` | [Capítulo 16](ch16-colecoes.md) |
| `new Map()` | `Map<K, V>` | [Capítulo 16](ch16-colecoes.md) |
| `for (const x of xs)` | `for (x in xs)` | [Capítulo 4](ch04-conceitos-comuns.md) |
| `xs.filter(x => x > 1)` | `xs.iter().filter(x => x > 1)` | [Capítulo 22](ch22-closures-iteradores.md) |
| `throw` e `catch` | `return` de um erro, e `try` com `else` | [Capítulo 12](ch12-erros.md) |
| `export` e `import` | `pub` e `import` | [Capítulo 14](ch14-modulos.md) |
| `package.json` e `npm` | `grizzly.toml` e o próprio comando `grizzly` | [Capítulo 14](ch14-modulos.md) |

O que não existe:

| Em JavaScript | O que fica no lugar |
| --- | --- |
| Coletor de lixo | O dono de cada valor |
| Um campo criado depois | Os campos da struct, ou um `Map` |
| `async`, `await` e `Promise` | Tarefas: o código que espera se escreve como o outro |
| Uma variável que muda de tipo | Um `enum` com dados |
| `class` com `extends` | Structs e interfaces |
| `"a" + "b"` | `text.append("b")`, ou um texto com `{}` |
| O ponto e vírgula opcional | Ele é obrigatório. `grizzly fix` põe o que falta |

Contar quantas vezes cada nome aparece usa as mesmas peças. O `else` de `get` é o `??`, e o `try` existe porque o mapa tem 8 lugares e pode encher:

```c,grizzly
import std.io;
import std.map: Map;

void main() {
    Map<str, u32, 8> orders = {};
    str[4] clients = { "Ana", "Rui", "Ana", "Eva" };

    for (name in clients) {
        u32 before = orders.get(name) else 0;
        try orders.put(name, before + 1) else {
            io.println("o mapa está cheio");
            return;
        }
    }
    for (entry in orders) {
        io.println("{entry.key}: {entry.value}");
    }
}
```

```console
$ grizzly run exemplo.grz
Ana: 2
Rui: 1
Eva: 1
```

**Por onde ler.** Leia a [Parte I](parte-1.md) inteira, porque os números com tamanho são a primeira novidade. Depois leia com calma o [Capítulo 6](ch06-dono-unico.md): uma variável que recebe outra guarda uma cópia, e não uma segunda referência para o mesmo objeto.
