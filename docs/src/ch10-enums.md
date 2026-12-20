# Enums, `switch` e opcionais

No Capítulo 9 você usou três ferramentas novas: o `enum`, para um valor que é uma coisa ou outra, o `switch`, para decidir o que fazer com ele, e o opcional `T?`, para um valor que pode não existir. Este capítulo explica cada uma, e mostra que as três se apoiam numa ideia só: um dado só fica ao seu alcance no lugar em que ele com certeza existe.

## Enums

Uma struct junta valores que existem todos ao mesmo tempo. Um `enum` descreve um valor que é exatamente uma entre várias possibilidades.

```c,grizzly
enum Mode {
    Off,
    Heat,
    Cool,
}
```

`Mode` é um tipo, e uma variável desse tipo vale `Mode.Off`, `Mode.Heat` ou `Mode.Cool`. Cada possibilidade se chama **variante**. Como o nome de um tipo, o nome de uma variante começa com maiúscula.

```c,grizzly
Mode mode = Mode.Heat;
if (mode == Mode.Heat) {
    io.println("aquecendo");
}
```

Um `enum` não é um número. Você não pode somar duas variantes nem guardar um 7 numa variável do tipo `Mode`, e isso é o que garante que um `Mode` é sempre um dos três valores da lista. Em C, um `enum` é um inteiro com apelidos, e nada impede que ele carregue um valor que não está na lista.

Uma variável de um tipo `enum` precisa de um valor inicial, como todas. As chaves vazias, `{}`, dão a ela a primeira variante da lista.

### Quando o número importa

Às vezes a variante corresponde a um número do mundo de fora: o valor de um registrador, um código num protocolo. Nesse caso você declara o tipo do número e o valor de cada variante:

```c,grizzly
enum Baud : u32 {
    Slow = 9600,
    Fast = 115200,
}
```

A conversão para o número é explícita e nunca falha: `u32(Baud.Fast)` é 115200. A conversão no outro sentido pode falhar, porque a maior parte dos números não corresponde a variante nenhuma. Ela devolve um opcional, que você vai ver adiante neste capítulo: `Baud.from(9600)` é um `Baud?`.

### Variantes com dados

Uma variante pode levar dados consigo. Os dados são declarados entre parênteses, com tipo e nome, como os parâmetros de uma função:

```c,grizzly
enum Event {
    Tick,
    Key(u8 code),
    Move(i16 dx, i16 dy),
}
```

Um `Event` é um `Tick`, sem nada dentro, ou um `Key` com um código, ou um `Move` com dois deslocamentos. Um valor se escreve com o nome da variante e os dados entre parênteses:

```c,grizzly
Event a = Event.Tick;
Event b = Event.Key(65);
Event c = Event.Move(-3, 12);
```

Os dados de uma variante só existem quando o valor é aquela variante. Não há como perguntar o `code` de um `Event` qualquer, porque ele pode ser um `Tick` ou um `Move`. Para chegar aos dados você precisa primeiro verificar qual é a variante, e é isso que o `switch` faz.

Quem conhece C já resolveu esse problema com uma `union` e um campo ao lado dizendo qual parte dela está em uso. A diferença é que em C nada obriga a olhar o campo antes de ler a `union`. Quem conhece Rust reconhece aqui o `enum` de lá, com outra escrita.

Um `enum` é copiado ou movido conforme o que carrega, como uma struct. `Event` só tem dados simples, e é copiado.

## `switch`

O `switch` recebe um valor e executa um único caso, o primeiro que corresponde a ele.

```c,grizzly
void handle(Event event) {
    switch (event) {
        case Event.Tick: io.println("tique");
        case Event.Key(code): io.println("tecla {code}");
        case Event.Move(dx, dy): io.println("moveu {dx} {dy}");
    }
}
```

Três regras o separam do `switch` do C:

- **Um caso nunca cai no seguinte.** Depois dos dois-pontos cabe um único comando, e em seguida o programa continua depois do `switch`. Por isso não se escreve `break`.
- **Todos os valores precisam ser tratados.** Se faltar uma variante, o programa não compila, como você viu no Capítulo 9 com o erro `E0601`.
- **O `case` entrega os dados.** Em `case Event.Key(code)`, o nome entre parênteses é uma variável nova, que recebe o dado da variante e existe só dentro daquele caso.

Quando um caso precisa de mais de um comando, ele usa chaves no lugar dos dois-pontos, como um `if`:

```c,grizzly
        case Event.Move(dx, dy) {
            x += dx;
            y += dy;
        }
```

### Vários valores no mesmo caso

Quando dois valores pedem o mesmo tratamento, eles dividem um `case`, separados por vírgula:

```c,grizzly
switch (mode) {
    case Mode.Heat, Mode.Cool: io.println("ligado");
    case Mode.Off: io.println("desligado");
}
```

### `default`

O `default` trata tudo o que nenhum `case` tratou. Ele é necessário quando os valores possíveis não podem ser listados, como acontece com números e textos:

```c,grizzly
switch (code) {
    case 200: io.println("ok");
    case 404: io.println("não encontrado");
    default: io.println("código {code}");
}
```

Com um `enum`, evite o `default`. Ele cala o compilador: se uma variante nova entrar na lista, o `default` a engole, e você perde o aviso que apontaria aquele `switch`. Listar as variantes dá um pouco mais de trabalho hoje e poupa uma busca no dia em que a lista crescer.

### Padrões

O que vem depois de `case` se chama **padrão**. Um padrão descreve um formato de valor, e pode ser mais exigente do que só o nome da variante. No lugar de um nome de variável, você pode escrever um valor fixo:

```c,grizzly
switch (cmd) {
    case Command.Level(0): wave.on = false;
    case Command.Level(percent): wave.level = percent;
    default {
    }
}
```

O primeiro caso só corresponde a um `Level` cujo número é zero. O segundo fica com todos os outros `Level`. Os casos são testados na ordem em que foram escritos, e por isso o mais específico vem antes. Na ordem contrária, o caso geral ficaria com tudo:

**Não compila**

```c,grizzly
void apply(ref Wave wave, Command cmd) {
    switch (cmd) {
        case Command.Level(percent): wave.level = percent;
        case Command.Level(0): wave.on = false;
        default {
        }
    }
}
```

```console
error[E0603]: this `case` is never reached
 --> exemplo.grz:4:9
  |
4 |         case Command.Level(0): wave.on = false;
  |         ^^^^^^^^^^^^^^^^^^^^^ never reached
  note: the `case` on line 3 already handles every `Command.Level`
```

Quando um dado não interessa, um `_` no lugar do nome o ignora, como você já fez com a resposta de uma função:

```c,grizzly
        case Event.Move(dx, _): io.println("moveu {dx} na horizontal");
```

### `is`: um padrão só

Quando só uma possibilidade interessa, um `switch` inteiro é muito. O operador `is` testa um valor contra um único padrão, e serve em qualquer condição:

```c,grizzly
if (event is Event.Key(code)) {
    io.println("tecla {code}");
}
```

Se o valor corresponde, a condição é verdadeira e as variáveis do padrão passam a existir dentro do bloco. Elas já podem ser usadas no restante da própria condição:

```c,grizzly
if (event is Event.Key(code) && code >= '0' && code <= '9') {
    io.println("dígito");
}
```

## Métodos de um enum

Um enum tem métodos como uma struct. Eles vêm dentro das chaves, depois das variantes, e seguem as mesmas regras do Capítulo 8:

```c,grizzly
enum Command {
    On,
    Off,
    Level(u8 percent),

    str name(Command cmd) {
        switch (cmd) {
            case Command.On: return "on";
            case Command.Off: return "off";
            case Command.Level(_): return "level";
        }
    }
}
```

```c,grizzly
Command cmd = Command.Level(40);
io.println("{}", cmd.name());
```

Este trecho escreve `level`. Uma função de dentro do enum que não o recebe é chamada no tipo, como `Command.parse(line)`.

## Opcionais

Em C, a ausência de um valor é representada por um valor combinado: um ponteiro nulo, um −1, um zero. O problema é que o combinado mora na cabeça de quem programa. Nada no tipo diz que aquele ponteiro pode ser nulo, e nada obriga a conferir antes de usar. É a origem de uma das falhas mais comuns em programas C.

Em Grizzly, a ausência faz parte do tipo. Para qualquer tipo `T`, o tipo `T?` é um **opcional**: ou contém um valor de `T`, ou é `none`.

```c,grizzly
u8? level = none;
level = 40;
```

Um valor comum é aceito onde se espera um opcional, e é por isso que a segunda linha funciona, e que uma função `u8? parse_percent(str text)` pode terminar com `return u8(value);`. O contrário não vale. Um `u8?` não é um `u8`, e não pode ser usado como se fosse:

**Não compila**

```c,grizzly
void main() {
    u8? level = parse_percent("40");
    u8 half = level / 2;
}
```

```console
error[E0602]: `level` is a `u8?` and may be `none`
 --> exemplo.grz:3:15
  |
3 |     u8 half = level / 2;
  |               ^^^^^ may be `none`
  help: check it with `is some`, or give it a default with `else`
```

E um tipo sem o ponto de interrogação nunca é `none`. Um `str` sempre aponta para um texto, e um `Time` sempre é um horário. Não existe referência nula em Grizzly.

Há três formas de sair de um opcional para o valor.

### `is some`

A primeira você usou no Capítulo 9. O padrão `some nome` corresponde a um opcional que tem valor, e entrega o valor na variável:

```c,grizzly
if (parse_percent(text) is some percent) {
    wave.level = percent;
} else {
    io.println("número inválido");
}
```

Ele funciona em qualquer condição, inclusive na de um `while`. É o que faltava para a função `pop` do Capítulo 7, que devolvia um `bool` e entregava o valor por um parâmetro `ref`. Com um opcional, o método devolve as duas informações de uma vez:

```c,grizzly
    u8? pop(ref Ring ring) {
        if (ring.count == 0) {
            return none;
        }
        u8 value = ring.data[ring.head];
        ring.head = (ring.head + 1) % ring.data.len();
        ring.count -= 1;
        return value;
    }
```

E o laço que esvazia a fila fica assim:

```c,grizzly
while (ring.pop() is some value) {
    io.println("{value}");
}
```

### `else`: um valor para o caso de faltar

Muitas vezes existe um valor razoável para usar quando o opcional está vazio. O `else` depois de um opcional fornece esse valor:

```c,grizzly
u8 level = parse_percent(text) else 50;
```

Se `parse_percent` devolver um número, ele vai para `level`. Se devolver `none`, `level` recebe 50. Em qualquer dos casos, `level` é um `u8` comum.

O `else` também aceita um bloco, para quando não há valor razoável e o certo é desistir. O bloco precisa sair dali: com `return`, `break` ou `continue`.

```c,grizzly
while (true) {
    str line = io.ask_str("> ", &buffer);
    Command cmd = parse(line) else {
        io.println("não entendi: {line}");
        continue;
    }
    wave.apply(cmd);
}
```

Esta forma mantém o caminho principal do programa encostado na margem, com os casos de falha resolvidos e encerrados logo no começo.

### `switch`

Um opcional também pode ser examinado num `switch`, com os padrões `some nome` e `none`:

```c,grizzly
switch (ring.pop()) {
    case some value: io.println("saiu {value}");
    case none: io.println("fila vazia");
}
```

Para saber apenas se há valor, sem usá-lo, compare com `none`: `if (level == none)`.

### Uma referência que pode faltar

O Capítulo 6 mostrou que uma função pode devolver uma referência a um valor, um `const ref T` ou um `ref T`. Quando o valor pode não existir, como numa busca, o resultado é uma referência opcional, escrita `const ref? T` ou `ref? T`:

```c,grizzly
import std.io;

struct Sensor {
    u8 id;
    u32 count;
}

ref? Sensor by_id(ref Sensor[] all, u8 id) {
    for (i in 0..all.len()) {
        if (all[i].id == id) {
            return &all[i];
        }
    }
    return none;
}

void main() {
    Sensor[2] sensors = { { .id = 3 }, { .id = 7 } };
    if (by_id(&sensors, 7) is some s) {
        s.count += 1;
    }
    ref Sensor first = by_id(&sensors, 3) else {
        return;
    }
    first.count = 10;
    io.println("{} {}", sensors[0].count, sensors[1].count);
}
```

```console
$ grizzly run exemplo.grz
10 1
```

O `?` fica logo depois do `ref`, e não no fim, porque `const ref T?` já tem outro sentido: uma referência a um opcional, como o `ref Timers.Id? head` do Capítulo 24. Em `ref? Sensor`, o que pode faltar é a referência. Em `ref Sensor?`, é o sensor.

As três portas são as mesmas de qualquer opcional. `is some s` entrega `s` como um `ref Sensor`. O `else` entrega a referência ou sai do bloco. E o `switch` tem os casos `some` e `none`. Enquanto a referência estiver em uso, valem as regras do Capítulo 6: o array fica travado até a última linha que usa `s` ou `first`.

### Opcionais dentro de outros tipos

Um opcional é um tipo como os outros, e pode ser campo de uma struct, elemento de um array ou dado de uma variante:

```c,grizzly
struct Alarm {
    Time at;
    Time? snooze;
}
```

Um `Alarm` criado com `{}` tem `snooze` igual a `none`. O valor zero de qualquer opcional é `none`.

## No C gerado

Um `enum` sem dados vira um número pequeno. Um `enum` com dados vira o que um programador de C escreveria à mão: um número que diz qual é a variante, chamado de etiqueta, seguido de uma `union` com espaço para a maior delas.

```c
typedef struct {
    uint8_t tag;
    union {
        struct { uint8_t code; } Key;
        struct { int16_t dx; int16_t dy; } Move;
    } as;
} events_Event;
```

Um `Event` ocupa seis bytes: a etiqueta, um byte de alinhamento e os quatro bytes de um `Move`, que é a maior variante. O `switch` vira um `switch` de C sobre a etiqueta.

Um opcional vira o valor acompanhado de um `bool` que diz se ele existe. Quando o tipo é uma referência, nem isso: o endereço zero, que nenhuma referência válida usa, representa o `none`. Um `str?` ocupa o mesmo espaço que um `str`, e um `ref? Sensor` é um ponteiro só.

A diferença para o C escrito à mão não está no resultado, e sim em quem confere. A regra de olhar a etiqueta antes de ler a `union`, e o `bool` antes de ler o valor, deixou de ser um cuidado seu e passou a ser uma verificação do compilador.

## Resumo

- Um `enum` é um tipo cujo valor é uma entre várias variantes. Ele não é um número, a menos que você declare o tipo e os valores, como em `enum Baud : u32`.
- Uma variante pode carregar dados, que só existem quando o valor é aquela variante.
- O `switch` executa um único caso, exige que todos os valores sejam tratados e entrega os dados da variante em variáveis.
- Um padrão pode ter nomes, valores fixos e `_`. Os casos são testados em ordem.
- `is` testa um valor contra um padrão só, em qualquer condição.
- Um enum tem métodos, escritos dentro das chaves, depois das variantes.
- `T?` é um valor de `T` ou `none`. Um tipo sem `?` nunca é `none`.
- Chega-se ao valor de um opcional com `is some`, com `else` ou com `switch`.
- `const ref? T` e `ref? T` são referências que podem faltar, do tamanho de um ponteiro.

Um opcional diz que algo pode faltar, mas não diz por quê. Quando `parse_percent` devolve `none`, o programa não sabe se o texto estava vazio, tinha uma letra ou passava de 100. No Capítulo 11 você vai escrever um leitor de configurações, o `config-reader`, em que o motivo da falha importa.
