# Na compilação

> **Onde estamos** · [Parte V: Até o metal](parte-5.md) · Capítulo 32 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 31](ch31-heartbeat.md) um `if` sobre uma constante escolheu o que entra no programa do computador e no da placa.
>
> **Você precisa de:** as constantes e o `if` do [Capítulo 4](ch04-conceitos-comuns.md), os pacotes do [Capítulo 14](ch14-modulos.md) e os moldes do [Capítulo 18](ch18-generics.md).
>
> **Neste capítulo.** As constantes, as funções que rodam na compilação, o `if` com condição constante, as opções de um pacote e como percorrer os campos de um tipo.
>
> **Depois.** O [Capítulo 33](ch33-biblioteca.md) usa uma opção na biblioteca que publica.
>
> **Termos.** Uma *placa* de desenvolvimento é um chip pequeno já montado com a entrada do cabo, pronto para ser programado. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte V](parte-5.md).

No Capítulo 31, um `if` sobre uma constante decidiu o que entra no programa. Esse é um caso de uma ideia mais ampla: muita coisa pode ser resolvida antes de o programa rodar. O que é resolvido na compilação não custa tempo nem memória depois, e um erro encontrado ali nunca chega a quem usa o programa.

Em C essa tarefa é do pré-processador, uma segunda linguagem que troca texto antes de o compilador olhar. Em outras linguagens há macros, com regras próprias. Grizzly não tem nenhum dos dois. Tudo neste capítulo é feito com o que você já conhece: constantes, funções, `if` e `assert`.

## O que é uma constante

Uma constante é um valor que o compilador conhece. Ela vai para a parte do executável que só é lida. Num microcontrolador isso significa a memória flash, e não a RAM, que é o recurso mais escasso.

```c,grizzly
const u32 BAUD = 115_200;
const u32 DIVIDER = 40_000_000 / BAUD;
const Preset[3] PRESETS = { ... };
```

O valor de uma constante pode vir de uma conta com outras constantes, como `DIVIDER`. A conta é feita na compilação, com as conferências de sempre: um overflow ali é um erro de compilação.

## Funções que rodam na compilação

O valor de uma constante também pode vir de uma função. O compilador a executa e guarda o resultado:

```c,grizzly
u32[256] make_table() {
    u32[256] table = {};
    for (i in 0..256) {
        u32 value = u32(i);
        for (bit in 0..8) {
            if (value.bit(0)) {
                value = (value >> 1) ^ 0xEDB8_8320;
            } else {
                value = value >> 1;
            }
        }
        table[i] = value;
    }
    return table;
}

const u32[256] CRC_TABLE = make_table();
```

A tabela de 256 números usada para calcular o CRC-32 de um arquivo é montada enquanto o programa compila. No executável ela aparece pronta, como se você tivesse digitado os 256 valores, e sem a chance de errar um deles. Em C o costume é gerar a tabela com um programa à parte e colar o resultado no código.

`make_table` é uma função comum. Não há palavra que a marque, e ela também pode ser chamada com o programa rodando. Uma função pode rodar na compilação quando depende só dos seus argumentos:

| Pode | Não pode |
| --- | --- |
| Contas, também com `f32` e `f64`, laços, `if`, `switch` | Ler ou escrever arquivos, tela, rede |
| Structs, arrays, enums, opcionais, erros | Alterar um pool ou uma global |
| Chamar outras funções que também podem | `unsafe` |
| `List<T, N>`, `Text<N>`, `Map<K, V, N>` | Tarefas, canais, tempo, o alocador |

O compilador descobre sozinho de que lado cada função está, e avisa quando uma constante pede o que não pode ter:

**Não compila**

```c,grizzly
import std.fs;

u32 read_limit() {
    fs.File file = try fs.open("limit.txt") else {
        return 0;
    }
    return 10;
}

const u32 LIMIT = read_limit();
```

```console
error[E0901]: `read_limit` cannot run during compilation
 --> exemplo.grz:10:19
   |
10 | const u32 LIMIT = read_limit();
   |                   ^^^^^^^^^^^^ used to compute a constant
  note: it calls `fs.open` on line 4, which reaches outside the program
  help: a constant can only depend on other constants
```

A restrição tem um motivo além do técnico. Uma constante que dependesse de um arquivo ou do relógio faria o mesmo código gerar programas diferentes em máquinas diferentes. Aqui, o mesmo código compila sempre no mesmo programa.

### Um trap na compilação é um erro de compilação

As conferências valem para o código que roda na compilação:

**Não compila**

```c,grizzly
u8 scale(u8 percent) {
    return percent * 10;
}

const u8 LIMIT = scale(40);
```

```console
error[E0902]: this constant cannot be computed: `scale(40)` ends in a trap
 --> exemplo.grz:5:18
  |
5 | const u8 LIMIT = scale(40);
  |                  ^^^^^^^^^ evaluated during compilation
  note: overflow at exemplo.grz:2: 40 * 10 is 400, and a `u8` holds up to 255
```

O defeito que derrubaria o programa em uso foi encontrado antes de o programa existir. Quanto mais valores você calcula em constantes, mais defeitos têm esse destino.

O compilador limita o trabalho de cada constante, para que um laço sem fim não trave a compilação. O limite é de 10 milhões de passos, centenas de vezes o que `make_table` gasta. Uma constante que passa dele também é um `E0902`, e a mensagem diz como aumentá-lo, no campo `const_steps` do `grizzly.toml`, quando uma tabela grande precisar.

## Afirmações na compilação

Um `assert` fora das funções, com uma condição constante, é conferido na compilação. Ele não gera código:

**Não compila**

```c,grizzly
struct Header {
    u8 kind;
    u32 length;
}

assert(Header.size == 5);
```

```console
error[E0903]: this assertion is false
 --> exemplo.grz:6:8
  |
6 | assert(Header.size == 5);
  |        ^^^^^^^^^^^^^^^^ `Header.size` is 8
  note: `length` is aligned to 4 bytes, which leaves 3 empty bytes after `kind`
  help: mark the struct `@packed` if the format has no gaps
```

Use-o para escrever no código as suposições que hoje ficam em comentários: o tamanho de uma struct que precisa bater com um formato de arquivo, uma tabela que precisa ter uma entrada por variante de um enum, um buffer que precisa caber num pacote.

```c,grizzly
assert(PRESETS.len() == 3);
assert(BUFFER_SIZE >= Header.size + MAX_PAYLOAD);
```

Nos moldes, a mesma ideia já apareceu no Capítulo 18, com `where N > 0`. O `where` é a afirmação que faz parte da assinatura, e quem usa o molde a vê. O `assert` de módulo é para o que é assunto interno.

## `if` com condição constante

A regra do Capítulo 31 vale para qualquer condição que o compilador conheça: ele fica com um lado e deixa o outro de fora. Um `switch` sobre um valor conhecido faz o mesmo, e fica com um caso só. São três fontes de condições assim.

### O alvo

O módulo `std.target` descreve para onde o programa está sendo compilado:

| Constante | Valores |
| --- | --- |
| `target.os` | `Os.None`, `Os.Linux`, `Os.Windows`, `Os.MacOs` |
| `target.arch` | `Arch.X64`, `Arch.Arm64`, `Arch.Arm32`, `Arch.RiscV32`, `Arch.Xtensa`, e outras |
| `target.endian` | `Endian.Little`, `Endian.Big` |
| `target.pointer_bits` | 16, 32 ou 64 |
| `target.name` | O nome do alvo, como `"esp32s3"` |

Um `switch` sobre `target.os` é obrigado a tratar todos os sistemas, como qualquer `switch` sobre um enum. No dia em que a linguagem ganhar um sistema novo, o compilador aponta cada lugar que precisa de uma decisão. Um `#ifdef` esquecido não avisa ninguém.

### O modo de compilação

O módulo `std.build` diz como o programa está sendo compilado:

| Constante | Verdadeira quando |
| --- | --- |
| `build.debug` | A compilação é a comum, de desenvolvimento |
| `build.release` | A compilação é a otimizada, com `--release` |
| `build.test` | O código está rodando sob `grizzly test` |

```c,grizzly
    if (build.debug) {
        io.println("fila: {} de {}", queue.len(), queue.cap());
    }
```

Uma coisa nenhum modo faz: desligar conferências. Overflow, posições de array, handles e as demais são conferidos em todos os modos. Um programa de Grizzly não tem uma versão rápida e insegura para entregar e uma lenta e segura para testar. O que você testou é o que você entrega.

### As opções do pacote

Um pacote pode declarar as suas próprias opções, com tipo e valor padrão, no `grizzly.toml`:

```toml
[options]
log = false
buffer_size = 256
```

O código as lê pelo módulo `options`, um nome reservado para as opções do próprio pacote:

```c,grizzly
import options;

const usize BUFFER_SIZE = options.buffer_size;

void record(str text) {
    if (options.log) {
        io.println("{text}");
    }
}
```

Quem compila escolhe os valores na linha de comando, e quem usa o pacote como dependência, no seu próprio arquivo de projeto:

```console
$ grizzly build --option log=true
```

```toml
[dependencies]
queue = { version = "1.2", options = { buffer_size = 1024 } }
```

Um programa tem uma cópia só de cada pacote. Se duas dependências pedem valores diferentes para a mesma opção de um terceiro pacote, é um erro, o `E0306`. O seu programa resolve o conflito pondo esse pacote nas suas próprias dependências, com o valor que escolher.

As opções têm tipo, e os nomes são conferidos:

**Não compila**

```c,grizzly
import options;

const usize BUFFER = options.buffer;
```

```console
error[E0904]: this package has no option named `buffer`
 --> exemplo.grz:3:30
  |
3 | const usize BUFFER = options.buffer;
  |                              ^^^^^^ not declared under `[options]` in grizzly.toml
  help: there is an option named `buffer_size`
```

Em C, uma macro de configuração com o nome errado vale zero em silêncio, e o programa compila com a opção desligada.

### Dentro de um molde

Num molde, o que se sabe sobre `T` é constante em cada cópia, e um `if` pode escolher com base nisso:

```c,grizzly
pub usize per_block<T>() {
    if (T.size == 0) {
        return 0;
    }
    return 4096 / T.size;
}
```

As condições disponíveis são as constantes do tipo, `T.size` e `T.align`, e `T is Interface`, que diz se o tipo declara uma interface, como em `if (T is Copy)`. Cada cópia do molde fica só com o lado que vale para o seu tipo.

## Olhando para dentro de um tipo

Há um tipo de código que se repete para cada struct do programa: escrevê-la na tela, gravá-la num arquivo, convertê-la para JSON, compará-la campo a campo num teste. O texto muda pouco de uma struct para outra, e precisa ser atualizado a cada campo novo.

Num molde, o compilador conhece o tipo `T`, e deixa você percorrer os campos dele:

```c,grizzly
import std.io;

void main() {
    Reading reading = { .place = "sala", .value = 21, .valid = true };
    dump(reading);
}

struct Reading {
    str place;
    i32 value;
    bool valid;
}

void dump<T>(const ref T value) {
    io.println("{T.name}");
    for (field in T.fields) {
        io.println("  {field.name} = {}", value.get(field));
    }
}
```

```console
$ grizzly run exemplo.grz
Reading
  place = sala
  value = 21
  valid = true
```

`T.fields` é a lista dos campos do tipo. Um `for` sobre ela é desenrolado na compilação: para `Reading`, o corpo do laço aparece três vezes no programa, uma para cada campo, com o tipo certo em cada uma. `value.get(field)` é o campo daquele valor, e `value.set(field, x)` o altera. No programa pronto não sobra laço nem lista, só três chamadas a `println`.

| Constante | O que é | Vale para |
| --- | --- | --- |
| `T.name` | O nome do tipo, como texto | Todo tipo |
| `T.kind` | O que o tipo é: `Kind.Int`, `Kind.Struct`, `Kind.Enum`, e os demais | Todo tipo |
| `T.fields` | Os campos, cada um com `name`, `kind`, `label` e `skip` | Structs |
| `T.variants` | As variantes, cada uma com `name` e, se nenhuma guarda dados, `value` | Enums |
| `T.size`, `T.align` | O tamanho e o alinhamento, em bytes | Todo tipo |

`Kind` é um enum do módulo `std.types`. Com `T.kind` num `switch`, uma função trata números de um jeito, textos de outro, e chama a si mesma para os campos que são structs. É assim que o módulo `std.json` converte qualquer struct sem que você escreva nada por tipo:

```c,grizzly
    try json.write(&out, reading);
```

O caminho de volta é `json.read(&reading, text)`, que preenche a struct a partir do texto e devolve um erro se faltar um campo ou se um valor não couber no tipo. Para um JSON cujo formato não é conhecido na compilação, existe o `json.Document`, do Capítulo 24.

### Do nome para o valor

`T.variants` serve ao caminho entre um enum e o seu nome, nos dois sentidos. Esta função encontra a variante que tem um nome lido de um arquivo ou de uma linha de comando:

```c,grizzly
import std.io;

enum Mode {
    Idle,
    Reading,
    Sleeping,
}

T? named<T: Copy>(str name) {
    for (variant in T.variants) {
        if (variant.name == name) {
            return variant.value;
        }
    }
    return none;
}

void main() {
    Mode mode = named<Mode>("Reading") else Mode.Idle;
    bool unknown = named<Mode>("Flying") is none;
    io.println("{} {unknown}", mode == Mode.Reading);
}
```

```console
$ grizzly run exemplo.grz
true true
```

Uma variante nova passa a ser reconhecida sem que ninguém mude `named`.

### O nome de fora e os campos que ficam

O nome de um campo no código nem sempre é o nome que ele tem num arquivo, e nem todo campo deve sair do programa. Dois atributos dizem isso a quem percorre a struct:

```c,grizzly
import std.io;

struct Sample {
    @named("temp_c") i32 temperature;
    @skip u32 checks;
}

void write<T>(const ref T value) {
    for (field in T.fields) {
        if (!field.skip) {
            io.println("{field.label} = {}", value.get(field));
        }
    }
}

void main() {
    Sample sample = { .temperature = 21, .checks = 3 };
    write(sample);
}
```

```console
$ grizzly run exemplo.grz
temp_c = 21
```

`field.label` é o texto de `@named`, ou o próprio nome do campo quando ele não tem o atributo. `field.skip` é verdadeiro num campo marcado com `@skip`. Os atributos não mudam a struct: quem decide o que fazer com eles é a função que a percorre. A lista é fechada, como a de todos os atributos, e por isso um atributo digitado errado é um erro, e não um campo gravado com o nome errado.

### Quando um campo não serve

Cada uso é conferido com o tipo de verdade. Se um campo não serve para o que a função faz com ele, o erro aparece na compilação, e diz qual campo:

**Não compila**

```c,grizzly
void main() {
    Probe probe = { .place = "rua", .test = b => b > 0 };
    dump(probe);
}

struct Probe {
    str place;
    bool fn(u8) test;
}
```

```console
error[E0702]: `dump` cannot be used with `Probe`
 --> exemplo.grz:3:5
  |
3 |     dump(probe);
  |     ^^^^^^^^^^^ the field `test` is a `bool fn(u8)`, which cannot be written with `{}`
  note: required by `io.println("  {field.name} = {}", value.get(field))` in `dump`, on line 14
```

Duas regras mantêm a ferramenta sob controle.

**Só se olha, não se cria.** O programa pode percorrer os campos de um tipo, e não pode inventar tipos, campos nem funções. Continua valendo que o código que você lê é o código que existe.

**O `pub` é respeitado.** De fora do módulo de um tipo, `T.fields` só traz os campos públicos. Uma struct de campos privados não tem o seu interior exposto por uma função genérica de outro pacote. Se ela quiser ser gravada ou convertida, o módulo dela oferece o método.

## Mantendo as condições sob controle

O `if` constante resolve o problema técnico do `#ifdef`, e o problema de legibilidade continua sendo seu. Um programa com condições de alvo em cem lugares é difícil de ler em qualquer linguagem.

- **Poucas condições, perto da partida.** O desenho do Capítulo 31 é o recomendado: uma interface, uma implementação por alvo em módulos separados, e a escolha feita uma vez.
- **Opções que mudam valores são melhores que opções que mudam código.** `buffer_size` não cria caminhos novos para testar. `log` cria um. Dez opções booleanas criam mil combinações.
- **`grizzly check --all-targets`**, do Capítulo 31, confere todos os alvos. Com `--all-options` ele também confere o pacote com cada opção booleana trocada, uma de cada vez, e não todas as combinações.

## O que Grizzly não tem, e por quê

| Em outras linguagens | Aqui |
| --- | --- |
| Pré-processador e `#ifdef` | `if` com condição constante |
| Macros de constantes | `const` |
| Macros com parâmetros | Funções e moldes |
| Tabelas geradas por scripts | Funções que rodam na compilação |
| `static_assert` | `assert` fora das funções |
| Macros que escrevem o mesmo código para cada struct | Percorrer `T.fields` num molde |
| Macros que criam código novo | Não há |

A última linha é uma escolha. Macros que geram código são poderosas, e cobram um preço: o que você lê deixa de ser o que é compilado, as mensagens de erro apontam para código que ninguém escreveu, e as ferramentas param de entender o programa. Em Grizzly, o código que você lê é o código que existe.

## Resumo

- Uma constante é conhecida na compilação e mora na memória só de leitura.
- Uma função comum pode calcular uma constante, se depender só dos seus argumentos. Um trap nessa conta é um erro de compilação.
- Um `assert` fora das funções é conferido na compilação.
- Um `if` com condição constante fica com um lado só, e um `switch` sobre uma constante, com um caso só. As condições vêm de `std.target`, de `std.build`, das opções do pacote e, num molde, do tipo.
- Nenhum modo de compilação desliga conferências.
- As opções de um pacote são declaradas no `grizzly.toml`, têm tipo, e são lidas pelo módulo `options`.
- Num molde, `T.fields` e `T.variants` permitem percorrer um tipo na compilação. Só se olha, e o `pub` é respeitado. `@named` e `@skip` dizem a quem percorre o nome de fora de um campo e quais ficam.
- Não há pré-processador nem macros.

O Capítulo 33 volta à prática pela última vez: você vai transformar a fila do Capítulo 17 numa biblioteca, com documentação, versão e opções, e publicá-la para que outros a usem.
