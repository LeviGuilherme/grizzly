# Enums, `switch` e opcionais

> **Onde estamos** · [Parte II: Memória e tipos](parte-2.md) · Capítulo 10 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 9](ch09-command-parser.md) o aparelho passou a entender comandos, com um `enum`, um `switch` e um opcional.
>
> **Você precisa de:** as structs e os métodos do [Capítulo 8](ch08-structs.md) e as referências do [Capítulo 6](ch06-dono-unico.md).
>
> **Neste capítulo.** O `enum`, o `switch`, os padrões e o opcional `T?`. Cada exemplo é um programa inteiro, que você pode copiar para um arquivo e rodar. Nenhum deles precisa dos arquivos do projeto.
>
> **Depois.** O [Capítulo 11](ch11-config-reader.md) usa um `enum` para dar nome aos erros de um programa, e o [Capítulo 12](ch12-erros.md) explica como um erro é devolvido e tratado.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. A *placa* é a placa de desenvolvimento em que ele vai rodar. Uma *porta serial* é a ligação por onde a placa e o computador trocam um byte de cada vez. As outras palavras do projeto estão em [O projeto do livro](projeto.md) e no [Glossário](glossario.md).

No [Capítulo 9](ch09-command-parser.md) você usou três coisas novas: o `enum`, para um valor que é uma coisa ou outra, o `switch`, para decidir o que fazer com ele, e o opcional `T?`, para um valor que pode não existir. Este capítulo explica cada uma, e mostra que as três se apoiam numa ideia só: um dado só fica ao seu alcance no lugar em que ele com certeza existe.

## Enums {#enums}

Uma struct junta valores que existem todos ao mesmo tempo. Um `enum` descreve um valor que é exatamente uma entre várias possibilidades.

O exemplo é um ar-condicionado, que está desligado, aquecendo ou resfriando. Crie o arquivo `mode.grz`:

```c,grizzly
import std.io;

void main() {
    Mode mode = Mode.Heat;
    if (mode == Mode.Heat) {
        io.println("aquecendo");
    }

    Mode start = {};
    if (start == Mode.Off) {
        io.println("começa desligado");
    }
}

enum Mode {
    Off,
    Heat,
    Cool,
}
```

```console
$ grizzly run mode.grz
aquecendo
começa desligado
```

`Mode` é um tipo, e uma variável desse tipo vale `Mode.Off`, `Mode.Heat` ou `Mode.Cool`. Cada possibilidade se chama **variante**. Como o nome de um tipo, o nome de uma variante começa com maiúscula.

O programa mostra três coisas:

- Uma variante se escreve com o nome do tipo, um ponto e o nome dela, como em `Mode.Heat`.
- Dois valores do mesmo `enum` são comparados com `==`, como em `mode == Mode.Heat`.
- Uma variável de um tipo `enum` precisa de um valor inicial, como todas. As chaves vazias dão a ela a primeira variante da lista, e por isso `Mode start = {};` deixa `start` valendo `Mode.Off`.

Um `enum` não é um número. Você não pode somar duas variantes nem guardar um 7 numa variável do tipo `Mode`. Troque a primeira linha da `main` e rode de novo:

**Não compila**

```c,grizzly
    Mode mode = 7;
```

```console
$ grizzly run mode.grz
error[E0201]: expected `Mode`, found `i32`
 --> mode.grz:4:17
  |
4 |     Mode mode = 7;
  |                 ^ change it to a `Mode` value, as in `{}`
```

O compilador esperava um `Mode` e encontrou um número. É essa recusa que garante que um `Mode` é sempre um dos três valores da lista. Em C, um `enum` é um inteiro com apelidos, e nada impede que ele carregue um valor que não está na lista.

### Quando o número importa {#numeros}

Às vezes a variante corresponde a um número que vem de fora do programa, e que precisa ser exatamente aquele. Nesse caso você declara o tipo do número e o valor de cada variante. O arquivo `baud.grz` faz isso com as velocidades de uma porta serial, em bits por segundo:

```c,grizzly
import std.io;

void main() {
    u32 rate = u32(Baud.Fast);
    io.println("Fast vale {rate}");

    Baud? known = Baud.from(9600);
    if (known is some baud) {
        io.println("9600 é aceito, e vale {}", u32(baud));
    }

    Baud? unknown = Baud.from(1200);
    if (unknown == none) {
        io.println("1200 não é uma velocidade aceita");
    }
}

enum Baud : u32 {
    Slow = 9600,
    Fast = 115200,
}
```

```console
$ grizzly run baud.grz
Fast vale 115200
9600 é aceito, e vale 9600
1200 não é uma velocidade aceita
```

As duas conversões são diferentes, e o programa mostra por quê:

- **Da variante para o número**, a conversão nunca falha: `u32(Baud.Fast)` é 115200.
- **Do número para a variante**, ela pode falhar, porque a maior parte dos números não corresponde a variante nenhuma. Por isso `Baud.from(9600)` não devolve um `Baud`. Devolve um `Baud?`, um valor que pode não existir.

O `Baud?` é um opcional. O `is some` e a comparação com `none` são duas formas de olhar dentro dele, e a seção [Opcionais](#opcionais), mais adiante, explica as duas.

A conversão para o número nunca falha, mas precisa ser escrita. Tire o `u32(...)` da primeira linha da `main`:

**Não compila**

```c,grizzly
    u32 rate = Baud.Fast;
```

```console
$ grizzly run baud.grz
error[E0201]: expected `u32`, found `Baud`
 --> baud.grz:4:16
  |
4 |     u32 rate = Baud.Fast;
  |                ^^^^^^^^^ the value must be a `u32`
```

Um `enum` declarado sem o tipo do número, como o `Mode`, não tem valor numérico nenhum, e `u32(Mode.Heat)` também é recusado.

### Variantes com dados {#dados}

Uma variante pode levar dados consigo. Os dados são declarados entre parênteses, com tipo e nome, como os parâmetros de uma função. O arquivo `events.grz` descreve o que um programa com tela pode receber: um tique do relógio, uma tecla apertada ou um movimento do mouse.

```c,grizzly
import std.io;

void main() {
    Event a = Event.Tick;
    Event b = Event.Key(65);
    Event c = Event.Move(-3, 12);

    handle(a);
    handle(b);
    handle(c);
}

void handle(Event event) {
    switch (event) {
        case Event.Tick: io.println("tique");
        case Event.Key(code): io.println("tecla {code}");
        case Event.Move(dx, dy): io.println("moveu {dx} {dy}");
    }
}

enum Event {
    Tick,
    Key(u8 code),
    Move(i16 dx, i16 dy),
}
```

```console
$ grizzly run events.grz
tique
tecla 65
moveu -3 12
```

O programa mostra três coisas:

- Um `Event` é um `Tick`, sem nada dentro, ou um `Key` com um código, ou um `Move` com dois deslocamentos.
- Um valor se escreve com o nome da variante e os dados entre parênteses, como em `Event.Key(65)` e `Event.Move(-3, 12)`.
- As variáveis `a`, `b` e `c` têm o mesmo tipo, `Event`, e a mesma função `handle` recebe qualquer uma delas.

Os dados de uma variante só existem quando o valor é aquela variante. Não há como perguntar o `code` de um `Event` qualquer, porque ele pode ser um `Tick` ou um `Move`. Troque o `handle` por este, que tenta ler o dado direto, como se `Event` fosse uma struct:

```c,grizzly
void handle(Event event) {
    io.println("tecla {}", event.code);
}
```

**Não compila**

```console
$ grizzly run events.grz
error[E0207]: `Event` has no field `code`
 --> events.grz:14:34
   |
14 |     io.println("tecla {}", event.code);
   |                                  ^^^^
```

Para chegar aos dados você precisa primeiro verificar qual é a variante. É isso que o `switch` do primeiro `handle` faz, e ele é o assunto da próxima seção.

Quem conhece C já resolveu esse problema com uma `union` e um campo ao lado dizendo qual parte dela está em uso. A diferença é que em C nada obriga a olhar o campo antes de ler a `union`. Quem conhece Rust reconhece aqui o `enum` de lá, com outra escrita.

Um `enum` é copiado ou movido conforme o que carrega, como uma struct. `Event` só tem dados simples, e é copiado.

## `switch` {#switch}

O `switch` recebe um valor e executa um único caso, o primeiro que corresponde a ele.

Ponha de volta em `events.grz` o primeiro `handle`, que é um `switch` sobre um `Event`:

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

- **Um caso nunca cai no seguinte.** Depois dos dois-pontos cabe uma única instrução, e em seguida o programa continua depois do `switch`. Por isso não se escreve `break`. A saída do programa confirma: cada chamada de `handle` escreveu uma linha só.
- **Todos os valores precisam ser tratados.** Se faltar uma variante, o programa não compila.
- **O `case` entrega os dados.** Em `case Event.Key(code)`, o nome entre parênteses é uma variável nova, que recebe o dado da variante e existe só dentro daquele caso.

Para ver a segunda regra, apague a linha do `case Event.Move`:

```c,grizzly
void handle(Event event) {
    switch (event) {
        case Event.Tick: io.println("tique");
        case Event.Key(code): io.println("tecla {code}");
    }
}
```

**Não compila**

```console
$ grizzly run events.grz
error[E0601]: this `switch` does not handle `Event.Move(_, _)`
 --> events.grz:14:5
   |
14 |     switch (event) {
   |     ^^^^^^ `Event.Move(_, _)` has no `case`
  help: add `case Event.Move(_, _):`, or a `default:`
```

A mensagem aponta o `switch` e diz qual variante ficou sem caso. Em `Event.Move(_, _)`, cada `_` está no lugar de um dado, e quer dizer qualquer valor. É o erro `E0601`, o mesmo que você viu no [Capítulo 9](ch09-command-parser.md) ao acrescentar um comando à lista.

Ponha a linha de volta. O `events.grz` inteiro volta a ser usado no fim do capítulo, na seção [No C gerado](#c-gerado).

Quando um caso precisa de mais de uma instrução, ele usa chaves no lugar dos dois-pontos, como um `if`. O arquivo `cursor.grz` guarda a posição de um cursor e a muda a cada `Move`:

```c,grizzly
import std.io;

void main() {
    Cursor cursor = {};
    cursor.handle(Event.Move(3, 4));
    cursor.handle(Event.Key(65));
    cursor.handle(Event.Tick);
    cursor.handle(Event.Move(-1, 2));
    io.println("o cursor está em {cursor.x}, {cursor.y}");
}

struct Cursor {
    i32 x;
    i32 y;

    void handle(ref Cursor cursor, Event event) {
        switch (event) {
            case Event.Move(dx, dy) {
                cursor.x += dx;
                cursor.y += dy;
            }
            case Event.Key(code): io.println("tecla {code}");
            case Event.Tick {
            }
        }
    }
}

enum Event {
    Tick,
    Key(u8 code),
    Move(i16 dx, i16 dy),
}
```

```console
$ grizzly run cursor.grz
tecla 65
o cursor está em 2, 6
```

O programa mostra duas coisas:

- O caso de `Event.Move(dx, dy)` tem duas instruções, e por isso usa chaves.
- Um caso que não faz nada se escreve com um bloco vazio, como o de `Event.Tick`. Ele não pode simplesmente faltar, porque todos os valores precisam ser tratados.

### Vários valores no mesmo caso {#varios}

Quando dois valores pedem o mesmo tratamento, eles dividem um `case`, separados por vírgula. O arquivo `power.grz` só quer saber se o ar-condicionado está ligado:

```c,grizzly
import std.io;

void main() {
    report(Mode.Off);
    report(Mode.Heat);
    report(Mode.Cool);
}

void report(Mode mode) {
    switch (mode) {
        case Mode.Heat, Mode.Cool: io.println("ligado");
        case Mode.Off: io.println("desligado");
    }
}

enum Mode {
    Off,
    Heat,
    Cool,
}
```

```console
$ grizzly run power.grz
desligado
ligado
ligado
```

`Mode.Heat` e `Mode.Cool` escrevem a mesma linha. O `switch` continua completo, porque as três variantes aparecem em algum `case`.

### `default` {#default}

O `default` trata tudo o que nenhum `case` tratou. Ele é necessário quando os valores possíveis não podem ser listados, como acontece com números e textos. O arquivo `codes.grz` percorre uma lista de códigos de resposta, em que um zero marca o fim:

```c,grizzly
import std.io;

void main() {
    u16[5] codes = { 200, 404, 503, 0, 200 };
    for (code in codes) {
        switch (code) {
            case 0: break;
            case 200: io.println("ok");
            case 404: io.println("não encontrado");
            default: io.println("código {code}");
        }
    }
    io.println("fim");
}
```

```console
$ grizzly run codes.grz
ok
não encontrado
código 503
fim
```

O programa mostra duas coisas:

- O 503 não está em nenhum `case`, e quem o trata é o `default`. Sem essa linha o programa não compila. O erro é o mesmo `E0601`, e a mensagem diz que o `switch` não trata todos os valores de um `u16`.
- O `case 0` usa um `break`. Como um caso nunca cai no seguinte, o `break` não tem papel dentro do `switch`, e continua sendo o `break` dos laços: ele encerra o `for`. Por isso o último 200 da lista não chega a ser lido, e o programa segue para a linha que escreve `"fim"`. Em C, esse mesmo `break` sairia só do `switch`.

O `switch` também trabalha com texto, e ali o `default` é igualmente necessário. A função `parse` do [Capítulo 9](ch09-command-parser.md) é um exemplo.

Com um `enum`, evite o `default`. Ele cala o compilador: se uma variante nova entrar na lista, o `default` a engole, e você perde o aviso que apontaria aquele `switch`. Listar as variantes dá um pouco mais de trabalho hoje e poupa uma busca no dia em que a lista crescer.

### Padrões {#padroes}

O que vem depois de `case` se chama **padrão**. Um padrão descreve um formato de valor, e pode ser mais exigente do que só o nome da variante. No lugar de um nome de variável, você pode escrever um valor fixo. O arquivo `keys.grz` trata de um jeito a tecla Esc, que tem o código 27, e de outro um movimento que é só na horizontal:

```c,grizzly
import std.io;

void main() {
    describe(Event.Key(27));
    describe(Event.Key(65));
    describe(Event.Move(4, 0));
    describe(Event.Move(4, -2));
    describe(Event.Tick);
}

void describe(Event event) {
    switch (event) {
        case Event.Key(27): io.println("tecla Esc");
        case Event.Key(code): io.println("tecla {code}");
        case Event.Move(dx, 0): io.println("moveu {dx} na horizontal");
        case Event.Move(_, _): io.println("moveu em outra direção");
        case Event.Tick: io.println("tique");
    }
}

enum Event {
    Tick,
    Key(u8 code),
    Move(i16 dx, i16 dy),
}
```

```console
$ grizzly run keys.grz
tecla Esc
tecla 65
moveu 4 na horizontal
moveu em outra direção
tique
```

O programa mostra três coisas:

- `case Event.Key(27)` só corresponde a um `Key` cujo código é 27. O caso seguinte, `case Event.Key(code)`, fica com todas as outras teclas.
- Nomes e valores fixos se misturam. `case Event.Move(dx, 0)` exige que o segundo dado seja zero, e entrega o primeiro em `dx`.
- Quando um dado não interessa, um `_` no lugar do nome o ignora, como você faz com a resposta de uma função desde o [Capítulo 7](ch07-ring-buffer.md). `case Event.Move(_, _)` aceita qualquer `Move` e não cria variável nenhuma.

Os casos são testados na ordem em que foram escritos, e por isso o mais específico vem antes. Troque de lugar os dois primeiros casos de `describe`:

```c,grizzly
void describe(Event event) {
    switch (event) {
        case Event.Key(code): io.println("tecla {code}");
        case Event.Key(27): io.println("tecla Esc");
        case Event.Move(dx, 0): io.println("moveu {dx} na horizontal");
        case Event.Move(_, _): io.println("moveu em outra direção");
        case Event.Tick: io.println("tique");
    }
}
```

**Não compila**

```console
$ grizzly run keys.grz
error[E0603]: this `case` is never reached
 --> keys.grz:14:9
   |
14 |         case Event.Key(27): io.println("tecla Esc");
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ never reached
  note: the `case` on line 13 already handles every `Event.Key`
```

Nesta ordem, `case Event.Key(code)` fica com todas as teclas, e o caso da tecla 27 nunca seria executado. O compilador recusa um caso assim, em vez de deixá-lo no programa sem efeito. Pelo mesmo motivo, o `default` é sempre o último: um `case` escrito depois dele é recusado com este erro.

Um valor fixo não dispensa o caso geral. Sem o `case Event.Key(code)`, o `switch` trataria só a tecla 27, e o compilador avisaria que falta um caso para `Event.Key(_)`.

### `is`: um padrão só {#is}

Quando só uma possibilidade interessa, um `switch` inteiro é muito. O operador `is` testa um valor contra um único padrão, e serve em qualquer condição.

O arquivo `digits.grz` procura as teclas e, entre elas, as que são dígitos:

```c,grizzly
import std.io;

void main() {
    look(Event.Key('7'));
    look(Event.Key('a'));
    look(Event.Tick);
}

void look(Event event) {
    if (event is Event.Key(code)) {
        io.println("tecla {code}");
    }
    if (event is Event.Key(code) && code >= '0' && code <= '9') {
        io.println("é um dígito");
    }
}

enum Event {
    Tick,
    Key(u8 code),
    Move(i16 dx, i16 dy),
}
```

```console
$ grizzly run digits.grz
tecla 55
é um dígito
tecla 97
```

O programa mostra três coisas:

- Se o valor corresponde ao padrão, a condição é verdadeira e as variáveis do padrão passam a existir dentro do bloco. Em `if (event is Event.Key(code))`, o bloco usa `code`.
- As variáveis já podem ser usadas no restante da própria condição, depois de um `&&`. A segunda condição só compara `code` quando o evento é mesmo um `Key`.
- Para `Event.Tick`, as duas condições são falsas, e a terceira chamada de `look` não escreve nada.

A tecla `'7'` aparece como 55 porque um caractere é um número, o código dele, como você viu no [Capítulo 4](ch04-conceitos-comuns.md).

Um nome de padrão só tem valor quando o padrão correspondeu. Por isso uma condição com nomes não aceita o `||`, que a deixaria ser verdadeira sem isso. Troque o `look` por este:

```c,grizzly
void look(Event event) {
    if (event is Event.Key(code) || event is Event.Tick) {
        io.println("tecla {code} ou tique");
    }
}
```

**Não compila**

```console
$ grizzly run digits.grz
error[E0201]: the names of this pattern would have no value here
 --> digits.grz:10:18
   |
10 |     if (event is Event.Key(code) || event is Event.Tick) {
   |                  ^^^^^^^^^^^^^^^ a pattern with names
  help: use `is` with names in the condition of `if` or `while`, joined only with `&&`
```

Se o evento fosse um `Tick`, a condição seria verdadeira e `code` não teria valor nenhum. Um padrão sem nomes não tem esse problema: `event is Event.Key(_) || event is Event.Tick` compila.

**No projeto.** O `Command` do [Capítulo 9](ch09-command-parser.md) é um `enum` em que uma variante leva um dado, `Level(u8 percent)`. O método `apply` é um `switch` sobre ele, e é o caso `case Command.Level(percent)` que entrega o número.

## Métodos de um enum {#metodos}

Um enum tem métodos como uma struct. Eles vêm dentro das chaves, depois das variantes, e seguem as mesmas regras do [Capítulo 8](ch08-structs.md). O arquivo `thermostat.grz` dá três funções ao `Mode` do ar-condicionado:

```c,grizzly
import std.io;

void main() {
    Mode mode = Mode.Off;
    io.println("{}", mode.label());

    mode = mode.next();
    io.println("{}", mode.label());

    if (Mode.parse("cool") is some wanted) {
        io.println("{}", wanted.label());
    }
}

enum Mode {
    Off,
    Heat,
    Cool,

    str label(Mode mode) {
        switch (mode) {
            case Mode.Off: return "desligado";
            case Mode.Heat: return "aquecendo";
            case Mode.Cool: return "resfriando";
        }
    }

    Mode next(Mode mode) {
        switch (mode) {
            case Mode.Off: return Mode.Heat;
            case Mode.Heat: return Mode.Cool;
            case Mode.Cool: return Mode.Off;
        }
    }

    Mode? parse(str text) {
        switch (text) {
            case "off": return Mode.Off;
            case "heat": return Mode.Heat;
            case "cool": return Mode.Cool;
            default: return none;
        }
    }
}
```

```console
$ grizzly run thermostat.grz
desligado
aquecendo
resfriando
```

O programa mostra quatro coisas:

- `label` e `next` recebem um `Mode` como primeiro parâmetro. Elas são métodos, e são chamadas com ponto num valor: `mode.label()` e `mode.next()`.
- `parse` não recebe um `Mode`. Ela é chamada no tipo: `Mode.parse("cool")`.
- `label` e `next` não têm `return` depois do `switch`, e não precisam. O `switch` trata as três variantes, e todo caso devolve um valor. Em `parse`, quem fecha a lista é o `default`.
- `parse` devolve um `Mode?`, porque a maior parte dos textos não é o nome de modo nenhum.

## Opcionais {#opcionais}

Em C, a ausência de um valor é representada por um valor combinado: um ponteiro nulo, um −1, um zero. O problema é que o combinado mora na cabeça de quem programa. Nada no tipo diz que aquele ponteiro pode ser nulo, e nada obriga a conferir antes de usar. É a origem de uma das falhas mais comuns em programas C.

Em Grizzly, a ausência faz parte do tipo. Para qualquer tipo `T`, o tipo `T?` é um **opcional**: ou contém um valor de `T`, ou é `none`.

O arquivo `find.grz` procura um caractere num texto. A resposta é uma posição, ou nada:

```c,grizzly
import std.io;

void main() {
    usize? first = find("write 5 1", ' ');
    if (first is some at) {
        io.println("o primeiro espaço está na posição {at}");
    }

    usize? second = find("status", ' ');
    if (second == none) {
        io.println("não há espaço");
    }
}

usize? find(str text, u8 wanted) {
    for (i in 0..text.len()) {
        if (text[i] == wanted) {
            return i;
        }
    }
    return none;
}
```

```console
$ grizzly run find.grz
o primeiro espaço está na posição 5
não há espaço
```

O programa mostra quatro coisas:

- `find` devolve um `usize?`: uma posição, ou `none`. Em C, a mesma função devolveria −1 para dizer que não achou.
- Um valor comum é aceito onde se espera um opcional. É por isso que `return i;` funciona numa função que devolve `usize?`.
- `first is some at` pergunta se há um valor e, quando há, o entrega na variável `at`.
- `second == none` pergunta só se o valor falta.

O contrário não vale. Um `usize?` não é um `usize`, e não pode ser usado como se fosse. Troque a `main` por esta, que faz uma conta com o resultado sem conferir:

**Não compila**

```c,grizzly
import std.io;

void main() {
    usize? first = find("write 5 1", ' ');
    usize next = first + 1;
    io.println("depois do espaço vem a posição {next}");
}
```

```console
$ grizzly run find.grz
error[E0602]: `first` is a `usize?` and may be `none`
 --> find.grz:5:18
  |
5 |     usize next = first + 1;
  |                  ^^^^^ may be `none`
  help: check it with `is some`, or give it a default with `else`
```

E um tipo sem o ponto de interrogação nunca é `none`. Um `str` sempre aponta para um texto, e um `Mode` sempre é uma das três variantes. Não existe referência nula em Grizzly.

Há três formas de sair de um opcional para o valor.

### `is some` {#is-some}

A primeira você usou no [Capítulo 9](ch09-command-parser.md), e ela está no `find.grz`. O padrão `some nome` corresponde a um opcional que tem valor, e entrega o valor na variável. Em `if (first is some at)`, a variável `at` é um `usize` comum, e existe só dentro do bloco do `if`.

Ele funciona em qualquer condição, inclusive na de um `while`. É o que faltava para a função `pop` do [Capítulo 7](ch07-ring-buffer.md), que devolvia um `bool` e entregava o valor por um parâmetro `ref`. Com um opcional, o método devolve as duas informações de uma vez. O arquivo `queue.grz` é a fila daquele capítulo com o novo `pop`:

```c,grizzly
import std.io;

void main() {
    Ring ring = {};
    _ = ring.push(10);
    _ = ring.push(20);
    _ = ring.push(30);

    while (ring.pop() is some value) {
        io.println("{value}");
    }
}

struct Ring {
    u8[8] data;
    usize head;
    usize count;

    bool push(ref Ring ring, u8 value) {
        if (ring.count == ring.data.len()) {
            return false;
        }
        usize tail = (ring.head + ring.count) % ring.data.len();
        ring.data[tail] = value;
        ring.count += 1;
        return true;
    }

    u8? pop(ref Ring ring) {
        if (ring.count == 0) {
            return none;
        }
        u8 value = ring.data[ring.head];
        ring.head = (ring.head + 1) % ring.data.len();
        ring.count -= 1;
        return value;
    }
}
```

```console
$ grizzly run queue.grz
10
20
30
```

O programa mostra duas coisas:

- `pop` devolve `none` quando a fila está vazia, com `return none;`, e o valor nos outros casos, com `return value;`.
- O `while` roda enquanto `pop` devolver um valor, e cada volta recebe esse valor em `value`. Quando a fila esvazia, `pop` devolve `none`, a condição fica falsa e o laço termina.

### `else`: um valor para o caso de faltar {#else}

Muitas vezes existe um valor razoável para usar quando o opcional está vazio. O `else` depois de um opcional fornece esse valor. O arquivo `words.grz` usa o `find` de antes e as duas formas do `else`:

```c,grizzly
import std.io;

void main() {
    first_word("write 5 1");
    first_word("status");

    value_of("baud=9600");
    value_of("echo");
}

void first_word(str line) {
    usize end = find(line, ' ') else line.len();
    io.println("{}", line[0..end]);
}

void value_of(str line) {
    usize at = find(line, '=') else {
        io.println("falta o sinal de igual");
        return;
    }
    io.println("{}", line[at + 1..line.len()]);
}

usize? find(str text, u8 wanted) {
    for (i in 0..text.len()) {
        if (text[i] == wanted) {
            return i;
        }
    }
    return none;
}
```

```console
$ grizzly run words.grz
write
status
9600
falta o sinal de igual
```

O programa mostra duas coisas:

- Em `first_word`, o `else` dá um valor. Se `find` achar um espaço, a posição vai para `end`. Se devolver `none`, `end` recebe `line.len()`, e a palavra vai até o fim da linha. Em qualquer dos casos, `end` é um `usize` comum.
- Em `value_of` não há valor razoável: sem o sinal de igual, não existe o que mostrar. O `else` leva então um bloco, que avisa e sai da função. Depois dele, `at` é um `usize` comum, e a função segue sem `if` nenhum.

O bloco precisa sair dali: com `return`, `break` ou `continue`. Apague o `return` de `value_of`:

```c,grizzly
void value_of(str line) {
    usize at = find(line, '=') else {
        io.println("falta o sinal de igual");
    }
    io.println("{}", line[at + 1..line.len()]);
}
```

**Não compila**

```console
$ grizzly run words.grz
error[E0201]: this `else` block reaches its end
 --> words.grz:17:37
   |
17 |     usize at = find(line, '=') else {
   |                                     ^ it must leave with `return`, `break`, `continue` or `panic`
  help: or give a value instead: `else value;`
```

Se o bloco chegasse ao fim, a linha seguinte usaria um `at` que não recebeu valor. A mensagem cita também o `panic`, que encerra o programa e é assunto do [Capítulo 12](ch12-erros.md).

Esta forma mantém o caminho principal do programa encostado na margem, com os casos de falha resolvidos e encerrados logo no começo.

### `switch` {#switch-de-opcional}

Um opcional também pode ser examinado num `switch`, com os padrões `some nome` e `none`. O arquivo `spaces.grz` responde aos dois casos:

```c,grizzly
import std.io;

void main() {
    report("write 5 1");
    report("status");
}

void report(str line) {
    switch (find(line, ' ')) {
        case some at: io.println("o primeiro espaço está na posição {at}");
        case none: io.println("não há espaço");
    }
}

usize? find(str text, u8 wanted) {
    for (i in 0..text.len()) {
        if (text[i] == wanted) {
            return i;
        }
    }
    return none;
}
```

```console
$ grizzly run spaces.grz
o primeiro espaço está na posição 5
não há espaço
```

Este `switch` também precisa tratar todos os valores. Sem o `case none`, o compilador avisa que `none` ficou sem caso.

Para saber apenas se há valor, sem usá-lo, compare com `none`, como o `find.grz` fez em `second == none`.

### Uma referência que pode faltar {#referencias}

O [Capítulo 6](ch06-dono-unico.md) mostrou que uma função pode devolver uma referência a um valor, um `const ref T` ou um `ref T`. Quando o valor pode não existir, como numa busca, o resultado é uma referência opcional, escrita `const ref? T` ou `ref? T`. O arquivo `sensors.grz` procura um sensor pelo número dele:

```c,grizzly
import std.io;

void main() {
    Sensor[2] sensors = { { .id = 3 }, { .id = 7 } };

    if (by_id(&sensors, 7) is some s) {
        s.count += 1;
    }

    ref Sensor first = by_id(&sensors, 3) else {
        return;
    }
    first.count = 10;

    switch (by_id(&sensors, 9)) {
        case some s: s.count += 1;
        case none: io.println("não há sensor 9");
    }

    io.println("{} {}", sensors[0].count, sensors[1].count);
}

ref? Sensor by_id(ref Sensor[] all, u8 id) {
    for (i in 0..all.len()) {
        if (all[i].id == id) {
            return &all[i];
        }
    }
    return none;
}

struct Sensor {
    u8 id;
    u32 count;
}
```

```console
$ grizzly run sensors.grz
não há sensor 9
10 1
```

As três formas são as mesmas de qualquer opcional:

- `is some s` entrega `s` como um `ref Sensor`, e `s.count += 1` altera o sensor 7, que está no array.
- O `else` entrega a referência ou sai do bloco. Depois dele, `first` é um `ref Sensor`, e `first.count = 10` altera o sensor 3.
- O `switch` tem os casos `some` e `none`. Não há sensor 9, e o programa escreve o aviso.

Enquanto a referência estiver em uso, valem as regras do [Capítulo 6](ch06-dono-unico.md): o array fica travado até a última linha que usa `s` ou `first`.

O `?` fica logo depois do `ref`, e não no fim, porque `ref T?` já tem outro sentido: uma referência a um opcional. O arquivo `level.grz` usa essa segunda forma, para esvaziar um opcional que pertence a quem chamou:

```c,grizzly
import std.io;

void main() {
    u8? level = 40;
    clear(&level);
    if (level == none) {
        io.println("sem nível");
    }
}

void clear(ref u8? level) {
    level = none;
}
```

```console
$ grizzly run level.grz
sem nível
```

A função `clear` recebe uma referência à variável `level` da `main`, que é um `u8?`, e escreve `none` nela. O lugar do `?` diz o que pode faltar:

| Tipo | O que pode faltar |
| --- | --- |
| `ref? Sensor` | A referência. Quando ela existe, aponta para um `Sensor` |
| `ref u8?` | O número. A referência existe sempre, e aponta para um `u8?` |

### Opcionais dentro de outros tipos {#dentro-de-tipos}

Um opcional é um tipo como os outros, e pode ser campo de uma struct, elemento de um array ou dado de uma variante. O arquivo `alarm.grz` tem um despertador com uma soneca, que pode não estar marcada:

```c,grizzly
import std.io;

void main() {
    Alarm alarm = { .at = { .hour = 7, .minute = 30 } };
    if (alarm.snooze == none) {
        io.println("sem soneca");
    }

    alarm.snooze = { .hour = 7, .minute = 40 };
    if (alarm.snooze is some time) {
        io.println("soneca até {}:{}", time.hour, time.minute);
    }
}

struct Alarm {
    Time at;
    Time? snooze;
}

struct Time {
    u8 hour;
    u8 minute;
}
```

```console
$ grizzly run alarm.grz
sem soneca
soneca até 7:40
```

O programa mostra duas coisas:

- O `alarm` foi criado sem o campo `snooze`, e o campo vale `none`. O valor zerado de qualquer opcional é `none`, e um `Alarm` criado com `{}` também teria `snooze` igual a `none`.
- Atribuir um `Time` a `alarm.snooze` preenche o campo, porque um valor comum é aceito onde se espera um opcional.

O que não existe é o opcional de um opcional: `u8??` não compila.

**No projeto.** A função `parse` do [Capítulo 9](ch09-command-parser.md) devolve um `Command?`, e a `main` separa com `is some` o comando entendido do texto que não é comando nenhum. O `pop` do `queue.grz` é o da fila que o [Capítulo 17](ch17-generic-queue.md) escreve para qualquer tipo.

## No C gerado {#c-gerado}

Um `enum` sem dados vira um número pequeno. Um `enum` com dados vira o que um programador de C escreveria à mão: um número que diz qual é a variante, chamado de etiqueta, seguido de uma `union` com espaço para a maior delas.

Você pode conferir com o comando `grizzly emit-c`, do [Capítulo 1](ch01-hello-world.md), que mostra o C de um programa:

```console
$ grizzly emit-c events.grz
```

A resposta é longa, porque traz junto o código de apoio que todo programa leva. Procure nela por `events_Event`, que é o `Event` do arquivo `events.grz`:

```c
typedef struct events_Event {
    uint8_t tag;
    union {
        struct { grz_u8 code; } Key;
        struct { int16_t dx; int16_t dy; } Move;
    } as;
} events_Event;
```

O `grz_u8` é o nome que o C gerado dá ao `u8`. Um `Event` ocupa seis bytes: a etiqueta, um byte de alinhamento e os quatro bytes de um `Move`, que é a maior variante. O `switch` vira um `switch` de C sobre a etiqueta.

Um opcional vira o valor acompanhado de um `bool` que diz se ele existe. Quando o tipo é uma referência, nem isso: o endereço zero, que nenhuma referência válida usa, representa o `none`. Um `str?` ocupa o mesmo espaço que um `str`, e um `ref? Sensor` é um ponteiro só.

A diferença para o C escrito à mão não está no resultado, e sim em quem confere. A regra de olhar a etiqueta antes de ler a `union`, e o `bool` antes de ler o valor, deixou de ser um cuidado seu e passou a ser uma verificação do compilador.

## Resumo {#resumo}

- Um `enum` é um tipo cujo valor é uma entre várias variantes. Ele não é um número. Quando você declara o tipo do número, como em `enum Baud : u32`, cada variante tem um valor, e a conversão é sempre escrita: `u32(Baud.Fast)` para o número e `Baud.from(9600)` para a variante, que vem num `Baud?` porque nem todo número tem variante.
- Uma variante pode carregar dados, que só existem quando o valor é aquela variante.
- O `switch` executa um único caso, exige que todos os valores sejam tratados e entrega os dados da variante em variáveis.
- Um padrão pode ter nomes, valores fixos e `_`. Os casos são testados em ordem.
- `is` testa um valor contra um padrão só, em qualquer condição.
- Um enum tem métodos, escritos dentro das chaves, depois das variantes.
- `T?` é um valor de `T` ou `none`. Um tipo sem `?` nunca é `none`.
- Chega-se ao valor de um opcional com `is some`, com `else` ou com `switch`.
- `const ref? T` e `ref? T` são referências que podem faltar, do tamanho de um ponteiro.

Um opcional diz que algo pode faltar, mas não diz por quê. Para o `find` isso basta: se a resposta é `none`, o caractere não está no texto. Já quando a função `parse_percent` do [Capítulo 9](ch09-command-parser.md) devolve `none`, o programa não sabe se o texto estava vazio, tinha uma letra ou passava de 100. No [Capítulo 11](ch11-config-reader.md) você vai escrever um leitor de configurações, o `config-reader`, em que o motivo da falha importa.
