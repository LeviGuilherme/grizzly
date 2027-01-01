# Structs e métodos

> **Onde estamos** · [Parte II: Memória e tipos](parte-2.md) · Capítulo 8 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 7](ch07-ring-buffer.md) você juntou os dados de uma fila circular numa struct chamada `Ring` e escreveu os métodos dela.
>
> **Você precisa de:** os tipos e as funções do [Capítulo 4](ch04-conceitos-comuns.md), e o dono, a cópia e os empréstimos do [Capítulo 6](ch06-dono-unico.md).
>
> **Neste capítulo.** Como se declara uma struct, como se cria um valor dela, o que acontece quando ela é copiada ou emprestada, os métodos e os argumentos com nome. Os exemplos não precisam dos arquivos do projeto.
>
> **Depois.** O [Capítulo 9](ch09-command-parser.md) usa structs e métodos para controlar a primeira função do aparelho, e o [Capítulo 14](ch14-modulos.md) mostra como esconder os campos de uma struct.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Um *handle* é o valor que dá acesso a algo guardado em outro lugar, como o [Capítulo 24](ch24-pools.md) explica. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte II](parte-2.md).

No Capítulo 7 você juntou um array e dois números num tipo chamado `Ring`, e escreveu funções que trabalham com ele. Este capítulo volta a cada peça com calma: como se declara uma struct, as formas de criar um valor, o que acontece quando ela é copiada ou emprestada, e o que é de fato um método.

Os exemplos usam um tipo pequeno, um horário do dia:

```c,grizzly
struct Time {
    u8 hour;
    u8 minute;
}
```

## Definindo uma struct

Uma `struct` descreve um tipo novo a partir de tipos que já existem. Entre as chaves vem a lista de **campos**, cada um com o seu tipo e o seu nome, terminado por ponto e vírgula.

A declaração fica fora das funções, e pode vir antes ou depois de quem a usa, como acontece com as funções. O nome de um tipo começa com letra maiúscula, e é assim que você distingue `Time`, o tipo, de `time`, uma variável.

Um campo pode ter qualquer tipo: um número, um `bool`, um array, e também outra struct.

## Criando valores

Uma variável de um tipo struct segue a regra de todas as variáveis: nasce com um valor. Há três formas de escrevê-lo.

```c,grizzly
Time start = {};
Time lunch = { .hour = 12, .minute = 30 };
Time noon = { .hour = 12 };
```

A primeira você já usou: as chaves vazias põem zero em todos os campos. A segunda dá um valor a cada campo, pelo nome, com um ponto na frente. A terceira mistura as duas: os campos citados recebem o valor escrito, e os que ficaram de fora recebem zero.

Alguns tipos dos capítulos seguintes não têm valor zerado, como as funções guardadas em campos e os handles. Um campo de um tipo assim precisa sempre ser dado, e o compilador recusa as chaves vazias. Uma fatia, como `str`, tem valor zerado: a fatia vazia, sem nenhum elemento.

O ponto antes do nome marca que aquilo é um campo, e espelha o acesso: você cria com `.hour = 12` e depois lê com `lunch.hour`. Quem vem do C reconhece a forma, que é a mesma do C99. Quem vem do Rust conhece a ideia como `Time { hour: 12, minute: 30 }`.

Os campos são sempre dados pelo nome. Escrever `{ 12, 30 }`, contando com a ordem, não compila. A ordem dos campos numa struct muda com o tempo, e um programa que dependesse dela continuaria compilando com os valores trocados.

A mesma forma serve onde o tipo já é conhecido, como no `return` de uma função:

```c,grizzly
Time make_time(u32 total) {
    return { .hour = u8(total / 60 % 24), .minute = u8(total % 60) };
}
```

A função recebe uma quantidade de minutos contada desde a meia-noite e devolve o horário correspondente. `make_time(750)` é 12:30.

## Lendo e alterando campos

Um campo é alcançado com um ponto depois do nome da variável, e se comporta como uma variável do tipo dele:

```c,grizzly
Time lunch = { .hour = 12, .minute = 30 };
lunch.minute += 15;
io.println("{lunch.hour}:{lunch.minute}");
```

Este trecho escreve `12:45`.

Pedir um campo que não existe é um erro de compilação:

**Não compila**

```c,grizzly
void main() {
    Time lunch = { .hour = 12, .minute = 30 };
    io.println("{lunch.second}");
}
```

```console
error[E0207]: `Time` has no field named `second`
 --> exemplo.grz:3:24
  |
3 |     io.println("{lunch.second}");
  |                        ^^^^^^ `Time` has the fields `hour` and `minute`
```

Uma struct declarada com `const` não muda, e isso vale para cada campo dela:

**Não compila**

```c,grizzly
const Time NOON = { .hour = 12 };

void main() {
    NOON.minute = 30;
}
```

```console
error[E0208]: cannot assign to `NOON`, which is a constant
 --> exemplo.grz:4:5
  |
4 |     NOON.minute = 30;
  |     ^^^^ `NOON` is declared with `const`
```

## Structs são copiadas

No Capítulo 6 você viu que dados simples são copiados e recursos são movidos. Uma struct segue os seus campos. `Time` é feita de dois números, logo é um dado simples, e atribuí-la faz uma cópia:

```c,grizzly
Time a = { .hour = 9, .minute = 15 };
Time b = a;
b.hour = 10;
io.println("{a.hour} {b.hour}");
```

Este trecho escreve `9 10`. As duas variáveis são independentes, cada uma dona do seu horário. O mesmo vale para a `Ring` do Capítulo 7: copiá-la copia o array inteiro que está dentro dela.

Uma struct que tenha entre os campos um recurso, como um arquivo aberto, passa a ser um recurso também. Ela é movida, e não copiada, pelos motivos que você já conhece.

Uma struct assim também não pode nascer vazia. Um arquivo só existe depois de aberto, e zeros não são um arquivo:

**Não compila**

```c,grizzly
import std.fs;
import std.io;

struct Log {
    fs.File file;
    u32 lines;
}

void main() {
    Log log = {};
    io.println("{log.lines}");
}
```

```console
error[E0212]: `Log` has no zero value
 --> exemplo.grz:10:15
   |
10 |     Log log = {};
   |               ^^ must be given a value
  note: `Log.file` is a `fs.File`, which has no zero value
```

O mesmo vale para um array de arquivos criado com `{}`, e para o campo `file` deixado de fora em `{ .lines = 1 }`. Quando o arquivo pode faltar, o campo é um opcional, `fs.File?`, que nasce sem valor. O Capítulo 10 mostra como usá-lo.

Duas structs do mesmo tipo podem ser comparadas com `==` e `!=`. Elas são iguais quando todos os campos são iguais:

```c,grizzly
if (a == b) {
    io.println("mesmo horário");
}
```

Um campo que é um array é comparado elemento por elemento. Fora de uma struct, dois arrays ou dois slices não aceitam `==`: compare os elementos num `for`.

## Structs dentro de structs

Um campo pode ser outra struct. Um despertador tem um horário, um interruptor e um nome:

```c,grizzly
struct Alarm {
    Time at;
    bool on;
    str label;
}
```

Os valores se escrevem um dentro do outro, e os pontos se encadeiam para alcançar um campo de dentro:

```c,grizzly
Alarm wake = {
    .at = { .hour = 6, .minute = 45 },
    .on = true,
    .label = "Acordar",
};

wake.at.minute = 50;
io.println("{wake.label} às {wake.at.hour}:{wake.at.minute}");
```

Este trecho escreve `Acordar às 6:50`.

Structs também podem ser elementos de um array. Tudo o que você sabe sobre arrays continua valendo:

```c,grizzly
Alarm[4] alarms = {};
alarms[0] = wake;

for (a in alarms) {
    if (a.on) {
        io.println("{a.label}");
    }
}
```

O array nasce com quatro despertadores zerados: horário 0:00, desligados e com o nome vazio.

### Tabelas constantes

Um array de structs declarado com `const`, fora das funções, é uma tabela pronta para consulta:

```c,grizzly
struct Preset {
    str name;
    Time at;
}

const Preset[3] PRESETS = {
    { .name = "cedo", .at = { .hour = 6 } },
    { .name = "almoço", .at = { .hour = 12, .minute = 30 } },
    { .name = "noite", .at = { .hour = 22 } },
};
```

```c,grizzly
for (p in PRESETS) {
    io.println("{p.name}: {p.at.hour}:{p.at.minute}");
}
```

A tabela é montada na compilação. Ela não custa nenhuma instrução quando o programa começa, e num microcontrolador fica na memória só de leitura, sem ocupar RAM.

O compilador confere a tabela inteira. O tipo declara três linhas, e escrever duas ou quatro é um erro. Um campo com o nome errado também é. Quem vem do C reconhece o `static const` com os campos dados pelo nome, que lá é opcional e aqui é a única forma.

### Campos que são referências

O campo `label` é um `str`, e um `str` é uma referência. Uma struct pode guardar referências, e quando guarda passa a se comportar como uma: ela tem uma origem e segue as duas regras do Capítulo 6.

```c,grizzly
void main() {
    u8[32] buffer = {};
    Alarm wake = {};
    wake.label = io.read_line(&buffer);
    io.println("{wake.label}");
}
```

Este programa compila. A partir da quarta linha, `wake` depende do `buffer`. Enquanto `wake` ainda for usada, o `buffer` fica congelado, como ficaria com um `str` solto. E `wake` não pode viver mais do que o `buffer`:

**Não compila**

```c,grizzly
Alarm make_alarm() {
    u8[32] buffer = {};
    Alarm wake = {};
    wake.label = io.read_line(&buffer);
    return wake;
}
```

```console
error[E0504]: the returned value holds a reference to `buffer`, a variable of `make_alarm` that ends when the function returns
 --> exemplo.grz:5:12
  |
5 |     return wake;
  |            ^^^^ `wake.label` refers to `buffer`
  note: the caller would get a reference to memory that no longer exists
  help: copy the data into the value, or let the caller own the space and take it as a `ref` parameter
```

Você não precisa declarar nada no tipo para que isso funcione. O compilador sabe quais campos são referências e acompanha a origem de cada um. Um texto escrito entre aspas, como o `"Acordar"` que `wake` recebeu antes, existe do começo ao fim do programa e não prende a struct a nada.

Quando o texto precisa durar mais do que o lugar de onde veio, a saída é a do Capítulo 5: a struct passa a ser a dona de um lugar para ele. Ela ganha um array e um tamanho, e o texto é copiado para lá.

```c,grizzly
struct Alarm {
    Time at;
    bool on;
    u8[16] label;
    usize label_len;
}
```

### Uma struct não aponta para si mesma

Há uma referência que uma struct não pode guardar: a que aponta para um campo dela mesma.

**Não compila**

```c,grizzly
void main() {
    Parser p = {};
    p.current = p.buffer[0..4];
}

struct Parser {
    u8[64] buffer;
    const u8[] current;
}
```

```console
error[E0509]: `p.current` cannot refer to `p.buffer`, a field of the same struct
 --> exemplo.grz:3:17
  |
3 |     p.current = p.buffer[0..4];
  |                 ^^^^^^^^^^^^^^ a reference into `p` itself
  help: store the position and the length, and take the slice when it is needed
```

O motivo é a cópia. Uma struct é copiada, devolvida e guardada em arrays, e a cada vez o `buffer` vai para um lugar novo enquanto `current` continuaria apontando para o antigo. Em C isso compila e falha longe dali. Rust também recusa, e as saídas que oferece são complicadas.

Pelo mesmo motivo, o valor novo de uma struct não pode apontar para o que ele substitui. Em `p = { .buffer = {}, .current = p.buffer[0..4] };`, `current` apontaria para um `buffer` que acabou de ser trocado, e o erro é o mesmo `E0509`.

A saída aqui é simples. Guarde a posição e o tamanho, que são números e acompanham qualquer cópia, e peça o trecho na hora de usar:

```c,grizzly
struct Parser {
    u8[64] buffer;
    usize start;
    usize len;
}
```

```c,grizzly
const u8[] current = p.buffer[p.start..p.start + p.len];
```

## Structs e funções

Uma struct é passada a uma função pelas três formas que você viu no Capítulo 6, e a escolha segue o mesmo raciocínio.

| Na função | Na chamada | Quando usar |
| --- | --- | --- |
| `Time t` | `f(now)` | A struct é pequena e a função só precisa do valor |
| `const ref Ring ring` | `f(ring)` | A função só lê, e copiar seria desperdício |
| `ref Ring ring` | `f(&ring)` | A função altera a struct de quem chamou |

Uma `Time` tem dois bytes, e copiá-la custa menos do que emprestá-la. Uma `Ring` carrega um array, e copiá-la a cada chamada seria trabalho jogado fora. Não há uma linha exata entre as duas. Na dúvida, `const ref` nunca está errado.

Uma função também pode devolver uma struct, como fez `make_time`. O valor é entregue a quem chamou, que passa a ser o dono dele.

### Emprestando um campo

Um campo pode ser emprestado sozinho, sem emprestar a struct inteira. E o compilador acompanha cada campo em separado: emprestar dois campos diferentes para escrita, ao mesmo tempo, é permitido.

```c,grizzly
void main() {
    Time t = { .hour = 7, .minute = 30 };
    swap(&t.hour, &t.minute);
}

void swap(ref u8 a, ref u8 b) {
    u8 old = a;
    a = b;
    b = old;
}
```

A regra de que quem escreve fica sozinho continua valendo, e ela é respeitada: `t.hour` e `t.minute` são lugares diferentes. Já `swap(&t.hour, &t.hour)` não compila, com o erro `E0501` que você conhece.

## Métodos

Um **método** é uma função escrita dentro da struct, que recebe a própria struct como primeiro parâmetro. Ele é chamado com ponto, e o valor antes do ponto vira o primeiro argumento.

```c,grizzly
struct Time {
    u8 hour;
    u8 minute;

    Time from_minutes(u32 total) {
        return { .hour = u8(total / 60 % 24), .minute = u8(total % 60) };
    }

    u32 minutes(Time t) {
        return u32(t.hour) * 60 + t.minute;
    }

    bool is_before(Time a, Time b) {
        return a.minutes() < b.minutes();
    }

    void advance(ref Time t, u32 amount) {
        u32 total = (t.minutes() + amount) % (24 * 60);
        t = Time.from_minutes(total);
    }
}
```

```c,grizzly
void main() {
    Time now = { .hour = 23, .minute = 50 };
    now.advance(25);
    io.println("{now.hour}:{now.minute}");
}
```

```console
$ grizzly run clock.grz
0:15
```

O primeiro parâmetro diz como o método recebe o valor, pelas mesmas três formas das funções:

| Chamada | Primeiro parâmetro | O que o método recebe |
| --- | --- | --- |
| `now.minutes()` | `Time t` | Uma cópia |
| `ring.show()` | `const ref Ring ring` | O valor, só para leitura |
| `now.advance(25)` | `ref Time t` | O valor, para alterar |

Na terceira linha está a única coisa que o ponto faz além de entregar o valor: quando o primeiro parâmetro é `ref`, o ponto fornece o `&`. Esta é uma regra da linguagem, e vale guardá-la: o `&` marca os argumentos, e o valor antes do ponto pode ser alterado pelo método. Ele é o sujeito da operação, e é para ele que quem lê `now.advance(25)` já está olhando. Rust, Swift e C# fazem a mesma escolha. Os demais argumentos seguem a regra de sempre e levam o seu próprio `&`, como em `ring.pop(&value)`.

Duas consequências da regra do `ref` continuam valendo com o ponto. Um método que altera não pode ser chamado numa constante: `NOON.advance(5)` é o erro `E0208`. E não pode ser chamado enquanto houver uma referência em uso para a mesma variável.

### Método ou função

A regra para escolher é uma só. Uma função que existe para servir a um tipo é um método, e vai dentro da struct. Uma função que não pertence a nenhum tipo, como `swap`, fica solta no módulo e é chamada pelo nome: `swap(&a, &b)`.

As duas chamadas não se misturam. Só um método é chamado com ponto, e um método só é chamado com ponto. Por isso, quem lê `now.advance(25)` sabe onde está a função: na declaração de `Time`.

### Funções chamadas no tipo

Uma função pode morar dentro da struct sem receber a struct. É o caso das que criam um valor, como `from_minutes`, que é a `make_time` do começo do capítulo no lugar a que pertence. Como ainda não há um valor para pôr antes do ponto, ela é chamada no nome do tipo:

```c,grizzly
Time lunch = Time.from_minutes(750);
```

A regra olha só o primeiro parâmetro. Se ele é o próprio tipo, a função é chamada num valor, como `now.advance(25)`. Se não é, ela é chamada no tipo, como `Time.from_minutes(750)`. Você já usou essa segunda forma em `u8.wrap(x)`.

### `Self`

Dentro de uma struct, `Self` é outro nome para o tipo dela. Em `Time`, `void advance(ref Self t, u32 amount)` é o mesmo que `void advance(ref Time t, u32 amount)`. As duas escritas valem. `Self` poupa repetição quando o nome do tipo é longo, e você vai vê-lo bastante a partir do Capítulo 17.

### O mesmo nome em tipos diferentes

Cada struct tem os seus métodos. A `Ring` do Capítulo 7 tem um `show`, e `Time` pode ter outro:

```c,grizzly
struct Time {
    u8 hour;
    u8 minute;

    void show(Time t) {
        io.println("{t.hour}:{t.minute}");
    }
}
```

`ring.show()` chama o método da `Ring`, e `now.show()`, o de `Time`. Os nomes não colidem, porque cada um mora dentro do seu tipo. Já duas funções soltas com o mesmo nome, no mesmo módulo, são um erro.

Dentro de uma mesma struct, porém, um campo e um método não dividem o nome. Se dividissem, `p.len` e `p.len()` poderiam fazer coisas diferentes, e a diferença entre os dois seria só um par de parênteses:

**Não compila**

```c,grizzly
struct Parser {
    u8[64] buffer;
    usize start;
    usize len;

    usize len(const ref Parser p) {
        return p.len - p.start;
    }
}
```

```console
error[E0102]: `len` is both a field and a function of `Parser`
 --> main.grz:6:11
  |
6 |     usize len(const ref Parser p) {
  |           ^^^ a function with the name of a field
  help: rename the field or the function
```

O campo `len` sozinho é permitido: o `len()` de arrays e slices é um método deles, não uma palavra reservada, e não colide com o campo de uma struct sua.

### Tipos que não são seus

Os números, os textos e os tipos de outros módulos não foram declarados por você, e não há onde escrever um método para eles. Para esses, escreva uma função comum: a `count_words(str text)` do Capítulo 5 é chamada como `count_words(line)`.

## Argumentos com nome

Veja esta chamada:

```c,grizzly
set_alarm(&clock, 30, 7);
```

O despertador é para as 7h30 ou para as 30h07? A função espera a hora e depois o minuto, e a chamada os deu trocados. Os dois são `u8`, e o compilador não tem como perceber. É um defeito antigo, que nenhuma conferência de tipos pega.

A forma que dá nome aos campos de uma struct também dá nome aos argumentos de uma chamada:

```c,grizzly
set_alarm(&clock, .hour = 7, .minute = 30);
```

Agora a chamada diz o que cada valor é, e a ordem deixa de importar: `.minute = 30, .hour = 7` é a mesma chamada. Os argumentos sem nome vêm primeiro, na ordem da função, e os com nome vêm depois.

Um nome errado não compila:

**Não compila**

```c,grizzly
void main() {
    Clock clock = {};
    set_alarm(&clock, .hour = 7, .minutes = 30);
}

void set_alarm(ref Clock clock, u8 hour, u8 minute) {
    clock.alarm = { .hour = hour, .minute = minute };
}
```

```console
error[E0205]: `set_alarm` has no parameter named `minutes`
 --> exemplo.grz:3:34
  |
3 |     set_alarm(&clock, .hour = 7, .minutes = 30);
  |                                  ^^^^^^^^ unknown name
  help: there is a parameter named `minute`
```

Dar nome é uma escolha de quem chama. Use quando dois argumentos vizinhos têm o mesmo tipo, e quando um valor solto, como `true` ou `0`, não diz o que significa. Como os nomes aparecem nas chamadas, o nome de um parâmetro de uma função pública faz parte do que ela promete.

## Respostas que não podem ser ignoradas

No Capítulo 7 o compilador recusou esta linha:

```c,grizzly
    push(&ring, 10);
```

A regra é geral. Quando uma função devolve um valor, quem chama precisa fazer algo com ele: guardar numa variável, usar numa conta ou numa condição, ou passar adiante. Deixar a resposta cair no chão é o erro `E0210`.

O motivo é o uso mais comum de um valor devolvido, que é avisar se a operação deu certo. Em C, ignorar esse aviso não exige esforço nenhum, e é assim que programas seguem em frente depois de uma falha, como se nada tivesse acontecido.

Quando a resposta realmente não interessa, você diz isso por escrito:

```c,grizzly
    _ = ring.push(10);
```

O `_` não é uma variável. Ele é um lugar que aceita qualquer valor e o descarta. Quem ler o programa depois vê que a resposta foi dispensada de propósito, e não esquecida.

A regra não se aplica a funções `void`, que não devolvem nada.

## No C gerado

Uma struct de Grizzly vira uma struct de C com os mesmos campos, na mesma ordem. Os métodos viram funções comuns, com o nome do tipo na frente, e um parâmetro `ref` ou `const ref` vira um ponteiro:

```c
typedef struct {
    uint8_t hour;
    uint8_t minute;
} clock_Time;

uint32_t clock_Time_minutes(clock_Time t);
void clock_Time_advance(clock_Time *t, uint32_t amount);
```

Não há nada escondido dentro da struct: nenhum campo extra, nenhuma tabela de funções. Uma `Time` ocupa dois bytes, como ocuparia em C. A chamada com ponto é resolvida na compilação e não custa nada quando o programa roda.

## Resumo

- Uma `struct` cria um tipo novo com campos nomeados. O nome do tipo começa com maiúscula.
- Um valor é criado com `{}`, que zera tudo, ou com os campos dados pelo nome, como em `{ .hour = 12 }`. Os campos não citados recebem zero.
- Um campo é alcançado com ponto. Numa struct `const`, nenhum campo muda.
- Uma struct feita de dados simples é copiada. Uma struct que contém um recurso é movida.
- Structs podem conter outras structs e ser elementos de arrays. Um array `const` de structs é uma tabela montada na compilação. Uma struct que guarda uma referência segue as regras das referências: não vive mais que a origem.
- Um método é uma função escrita dentro da struct, e só ele é chamado com ponto. O valor antes do ponto é o primeiro argumento, e o ponto fornece o `&` quando o parâmetro é `ref`.
- Cada struct tem os seus métodos, e dois tipos podem ter métodos com o mesmo nome. Dentro de uma struct, um campo e um método não têm o mesmo nome. Uma função solta é chamada pelo nome.
- Uma função de dentro da struct que não a recebe é chamada no tipo: `Time.from_minutes(750)`.
- Uma struct não guarda referência para um campo dela mesma. Guarde a posição e o tamanho.
- Uma chamada pode dar nome aos argumentos, como em `set_alarm(&clock, .hour = 7, .minute = 30)`.
- A resposta de uma função precisa ser usada, ou dispensada com `_ =`.

Uma struct junta dados que existem todos ao mesmo tempo: um horário tem hora **e** minuto. Falta um tipo para as situações em que o valor é uma coisa **ou** outra, como um comando que pode ser "ligar", "desligar" ou "ajustar para tal horário". No Capítulo 9 você vai escrever um interpretador de comandos, o `command-parser`, e precisar exatamente disso.
