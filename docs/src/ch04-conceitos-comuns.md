# Conceitos comuns de programação

> **Onde estamos** · [Parte I: O começo](parte-1.md) · Capítulo 4 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 3](ch03-hailstone.md) você escreveu o `hailstone` com variáveis, tipos, funções, decisões e repetições.
>
> **Você precisa de:** o programa do [Capítulo 3](ch03-hailstone.md), e saber rodar um arquivo, como no [Capítulo 1](ch01-hello-world.md).
>
> **Neste capítulo.** As variáveis, os tipos, as contas, os arrays, as funções e as formas de decidir e de repetir. É um capítulo longo, para ler com calma e consultar depois.
>
> **Depois.** O [Capítulo 5](ch05-palavras.md) começa o projeto do livro e usa quase tudo o que está aqui. O [Capítulo 12](ch12-erros.md) explica os traps por inteiro.
>
> **Termos.** Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Uma *placa* de desenvolvimento é um chip pequeno já montado com a entrada do cabo, pronto para ser programado. Um *registrador* é um endereço fixo por onde o programa dá ordens ao chip. Uma *interrupção* é o aviso com que o chip para o programa, chama uma função dele e depois devolve o controle. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte I](parte-1.md).

No Capítulo 3 você escreveu o `hailstone` usando variáveis, tipos, funções, um comentário, decisões e repetições, com uma frase de explicação para cada coisa. Este capítulo explica todas elas direito.

Nada aqui é exclusivo de Grizzly. Quase toda linguagem tem esses conceitos, e se você já programa vai reconhecer a maioria. Leia mesmo assim, porque é nos detalhes que Grizzly se separa do C: o que acontece quando uma conta estoura, quando dois tipos se misturam, quando uma variável fica sem valor.

## Variáveis

Uma **variável** é um lugar com nome onde o programa guarda um valor. No `hailstone` havia duas:

```c,grizzly
u32 n = 27;
u32 steps = 0;
```

A declaração tem sempre a mesma forma: o tipo, o nome, o sinal de igual e o valor inicial.

### Toda variável nasce com um valor

Em Grizzly não existe variável sem valor inicial.

**Não compila**

```c,grizzly
void main() {
    u32 n;
}
```

```console
error[E0209]: variable `n` has no initial value
 --> exemplo.grz:2:9
  |
2 |     u32 n;
  |         ^ give it a value, as in `u32 n = 0;`
```

Em C essa declaração é aceita, e `n` começa com o que por acaso estava naquele pedaço da memória. Ler esse valor é um dos defeitos mais antigos e mais difíceis de achar. Grizzly fecha essa porta na compilação: se você ainda não sabe o valor, diga isso com um zero.

O zero vale para os números. O valor inicial de cada um dos outros tipos está numa tabela no fim da seção sobre tipos de dados.

### Variáveis mudam, constantes não

Uma variável pode receber um valor novo a qualquer momento. É o que o nome promete, e é o que `n = next(n);` fazia a cada volta do laço.

Quando um valor não deve mudar, declare-o com `const`:

```c,grizzly
const u32 LAST = 10;
```

Uma constante não pode ser alterada depois de criada.

**Não compila**

```c,grizzly
void main() {
    const u32 LAST = 10;
    LAST = 20;
}
```

```console
error[E0208]: cannot assign to `LAST`, which is a constant
 --> exemplo.grz:3:5
  |
3 |     LAST = 20;
  |     ^^^^ `LAST` is declared with `const`
```

Use `const` sempre que puder. Quem lê o programa sabe, sem procurar, que aquele valor é o mesmo do começo ao fim. Por costume, constantes têm nome em maiúsculas.

Uma constante também pode ser declarada fora de qualquer função. Nesse caso ela vale para o arquivo inteiro.

### `auto`

Quando o valor inicial já deixa o tipo claro, você pode pedir ao compilador que o deduza:

```c,grizzly
auto steps = count_steps(27);
```

A função `count_steps` devolve `u32`, e portanto `steps` é `u32`. A variável tem um tipo fixo como qualquer outra; a única diferença é que você não precisou escrevê-lo. `auto` só existe para variáveis dentro de funções. Os Capítulos 16 e 22 mostram um segundo uso, no lugar de um tamanho que o compilador sabe calcular.

### Escopo

Uma variável existe da linha em que é declarada até o fim do bloco, isto é, até a chave que fecha o bloco onde ela está. Fora dali o nome não existe.

```c,grizzly
void main() {
    u32 n = 6;
    if (n % 2 == 0) {
        u32 half = n / 2;
        io.println("{half}");
    }
    // Aqui `half` não existe mais, e `n` ainda existe.
}
```

Dentro de um mesmo bloco, dois nomes iguais são um erro.

Um bloco de dentro pode declarar de novo um nome do bloco de fora. Ali o nome é o da variável nova, e volta a ser o da outra quando o bloco acaba. Um parâmetro conta como declarado no bloco da função, que por isso não repete o nome dele.

## Tipos de dados

Todo valor em Grizzly tem um **tipo**, e o compilador conhece o tipo de tudo antes de o programa rodar. O tipo diz duas coisas: quanto espaço o valor ocupa e o que se pode fazer com ele.

### Inteiros

Os tipos inteiros têm o tamanho no nome. A letra diz se o tipo aceita números negativos (`i`, de _integer_) ou não (`u`, de _unsigned_), e o número diz quantos bits ele ocupa.

| Tamanho | Com sinal | Sem sinal |
| --- | --- | --- |
| 8 bits | `i8` | `u8` |
| 16 bits | `i16` | `u16` |
| 32 bits | `i32` | `u32` |
| 64 bits | `i64` | `u64` |

Um tipo sem sinal de _n_ bits guarda de 0 a 2ⁿ − 1. É por isso que `u8` vai de 0 a 255 e que o 322 do Capítulo 3 não coube. Um tipo com sinal divide a faixa ao meio: `i8` vai de −128 a 127.

Os limites de um tipo não precisam ser decorados nem escritos à mão. Todo tipo numérico tem duas constantes, `min` e `max`, com o menor e o maior valor que ele guarda:

```c,grizzly
u8 top = u8.max;          // 255
i8 bottom = i8.min;       // -128
i32 largest = i32.max;    // 2147483647
```

Elas existem também em `usize` e nos tipos com vírgula da próxima seção. Em todos, `min` é o menor valor que o tipo guarda. Quem vem do C precisa de atenção num ponto: lá, `FLT_MIN` é o menor número positivo, e não o mais negativo. Aqui, `f32.min` é o mais negativo.

Existe ainda o `usize`, um inteiro sem sinal do tamanho de um endereço de memória: 64 bits num computador de mesa, 32 ou menos num microcontrolador. Ele é o tipo das posições e dos tamanhos, como você vai ver nos arrays, e tem uma seção própria mais adiante, depois das contas e das conversões.

Em C, o tamanho de `int` e de `long` depende do computador. Em Grizzly, `i32` tem 32 bits em qualquer lugar, e um programa se comporta do mesmo jeito no seu computador e num chip de dois dólares.

Um número escrito no programa pode vir em três bases, e aceita `_` para separar grupos de dígitos:

```c,grizzly
u32 million = 1_000_000;
u32 mask = 0xFF00;
u8 flags = 0b1010_0001;
```

Um número escrito assim, um **literal**, não tem tipo próprio. Ele assume o tipo que o lugar pede: em `u8 n = 6;` o 6 é `u8`, e em `u32 n = 6;` é `u32`. Se o literal não cabe no tipo pedido, como em `u8 n = 300;`, o erro aparece na compilação. Onde nada indica o tipo, como em `auto x = 6;`, o literal é `i32`.

### Números com vírgula

Para números com parte fracionária existem `f32` e `f64`, de 32 e 64 bits. Na dúvida, use `f64`, que é mais preciso.

```c,grizzly
f64 ratio = 0.75;
```

### Booleanos

O tipo `bool` tem dois valores, `true` e `false`. É o tipo do resultado de uma comparação, e é o único tipo aceito na condição de um `if` ou de um `while`.

### Caracteres e texto

Um caractere entre aspas simples é um número: `'A'` é o `u8` de valor 65, o código da letra A. Alguns caracteres se escrevem com uma barra invertida: `'\n'` é a quebra de linha, `'\0'` é o byte zero, `'\\'` é a própria barra e `'\''` é a aspa simples. As mesmas formas valem dentro de um texto entre aspas duplas. Uma letra que não cabe num byte, como `'ã'`, é uma `rune`, o tipo das letras, que o Capítulo 22 apresenta.

Um texto entre aspas duplas tem o tipo `str`. Você tem usado `str` desde o primeiro programa, e ele ganha uma explicação completa no Capítulo 6, porque texto ocupa memória de um jeito diferente dos números.

### Arrays

Um **array** é uma fila de valores do mesmo tipo, de tamanho fixo. O tamanho faz parte do tipo:

```c,grizzly
u32[5] primes = { 2, 3, 5, 7, 11 };
u8[64] buffer = {};
```

A primeira linha cria um array de cinco `u32`. A segunda cria um array de 64 bytes, todos zero: `{}` quer dizer "tudo zerado". Quando você lista os valores, a lista precisa ter exatamente o tamanho do array.

Cada elemento é alcançado pela sua posição, entre colchetes, contando a partir de zero. O tamanho do array é dado por `.len()`:

```c,grizzly
u32 first = primes[0];
primes[4] = 13;
io.println("{}", primes.len());
```

A posição e o tamanho são do tipo `usize`.

O tamanho é conhecido na compilação. Além de um número, ele pode ser uma constante inteira, e assim o tamanho fica escrito num lugar só:

```c,grizzly
const usize LINE = 64;

void main() {
    u8[LINE] line = {};
    io.println("{}", line.len());
}
```

A constante pode ser de qualquer tipo inteiro, desde que o valor seja maior que zero e caiba num `usize`. Uma constante de outro módulo também serve, escrita com o nome do módulo, como `limits.LINE`, desde que seja `pub`. Uma constante que não é um número não serve:

**Não compila**

```c,grizzly
const str NAME = "probe";

void main() {
    u8[NAME] buffer = {};
}
```

```console
error[E0205]: `NAME` is not a number
 --> exemplo.grz:4:8
  |
4 |     u8[NAME] buffer = {};
  |        ^^^^
```

E se a posição não existe? Depende de quando o compilador fica sabendo. Se ela está escrita no programa, o erro é de compilação:

**Não compila**

```c,grizzly
u32 sixth = primes[5];
```

```console
error[E0401]: index 5 is out of bounds for an array of 5 elements
 --> exemplo.grz:1:20
  |
1 | u32 sixth = primes[5];
  |                    ^ `primes` has positions 0 to 4
```

Se a posição só é conhecida quando o programa roda, a conferência acontece nesse momento:

**Gera trap**

```c,grizzly
usize position = io.ask_usize("Posição: ");
io.println("{}", primes[position]);
```

```console
Posição: 9
trap: bounds at exemplo.grz:6
```

Em C, as duas versões leriam um pedaço de memória que não pertence ao array, e o programa seguiria com um valor qualquer. Esse é o defeito por trás de boa parte das falhas de segurança já registradas. Em Grizzly ele não existe: ou o programa não compila, ou para com um trap.

### O valor inicial de cada tipo

Toda variável nasce com um valor, e esse valor precisa ser do tipo dela. Quando ainda não há um valor de verdade para dar, use o mais simples do tipo:

| Tipo | Valor inicial | Exemplo |
| --- | --- | --- |
| Inteiros | `0` | `u32 n = 0;` |
| `f32` e `f64` | `0.0` | `f64 ratio = 0.0;` |
| `bool` | `false` | `bool found = false;` |
| `str` | `""`, o texto vazio | `str name = "";` |
| Arrays | `{}`, todos os elementos zerados | `u8[64] buffer = {};` |

Os tipos dos próximos capítulos seguem a mesma ideia: `{}` para uma struct (Capítulo 8) ou um enum (Capítulo 10), e `none` para um opcional (Capítulo 10). Alguns tipos não têm um valor assim, como um arquivo aberto, e a variável só pode nascer com o valor definitivo.

Um valor de outro tipo é recusado. O zero não serve para um texto:

**Não compila**

```c,grizzly
void main() {
    str name = 0;
}
```

```console
error[E0201]: expected `str`, found `i32`
 --> exemplo.grz:2:16
  |
2 |     str name = 0;
  |                ^ change it to a `str` value, as in `""`
```

Tanto aqui quanto na variável sem valor inicial, o compilador mostra um valor que serve para aquele tipo.

## Contas

### Os operadores

| Operador | Significado |
| --- | --- |
| `+` `-` `*` | Soma, subtração, multiplicação |
| `/` | Divisão. Entre inteiros, o resultado é inteiro e a fração é descartada: `7 / 2` é 3 |
| `%` | Resto da divisão: `7 % 2` é 1 |
| `==` `!=` | Igual, diferente |
| `<` `<=` `>` `>=` | Menor, menor ou igual, maior, maior ou igual |
| `&&` `\|\|` `!` | E, ou, não, entre valores `bool` |
| `&` `\|` `^` `~` | E, ou, ou exclusivo e inversão, bit a bit |
| `<<` `>>` | Deslocamento de bits para a esquerda e para a direita |

Cada operador aritmético tem uma forma que atualiza a variável: `steps += 1;` é o mesmo que `steps = steps + 1;`. Existem `+=`, `-=`, `*=`, `/=`, `%=` e os equivalentes para os operadores de bits.

Não existem `++` nem `--`. Escreve-se `i += 1`.

### A ordem das contas

Numa expressão com vários operadores, os de cima desta tabela são aplicados antes dos de baixo. Operadores da mesma linha são aplicados da esquerda para a direita. As comparações são a exceção, porque não se encadeiam: `a < b < c` e `a < b == c` não compilam, e pedem parênteses.

| Ordem | Operadores |
| --- | --- |
| 1 | `-x` `!x` `~x` |
| 2 | `*` `/` `%` |
| 3 | `+` `-` |
| 4 | `<<` `>>` `&` `^` `\|` |
| 5 | `==` `!=` `<` `<=` `>` `>=` |
| 6 | `&&` |
| 7 | `\|\|` |

Assim, `2 + 3 * 4` é 14, e `a + 1 < b && ready` compara primeiro e junta depois, como na matemática da escola.

Quem vem do C precisa notar uma diferença. Lá, `a & 1 == 0` quer dizer `a & (1 == 0)`, o que quase nunca é a intenção, e é um defeito clássico. Aqui os operadores de bits vêm antes das comparações, e `a & 1 == 0` quer dizer `(a & 1) == 0`.

Em três misturas, nenhuma ordem é óbvia para quem lê. Nelas o compilador não escolhe por você, e pede parênteses:

| Mistura | Exemplo recusado | Escreva |
| --- | --- | --- |
| Operadores de bits diferentes | `a & b \| c` | `(a & b) \| c` |
| Operador de bits com aritmético | `1 << n + 1` | `1 << (n + 1)` |
| `&&` com `\|\|` | `a && b \|\| c` | `(a && b) \|\| c` |

**Não compila**

```c,grizzly
u32 mask = 1 << bit + 1;
```

```console
error[E0004]: `<<` and `+` cannot be mixed without parentheses
 --> exemplo.grz:1:12
  |
1 | u32 mask = 1 << bit + 1;
  |            ^^^^^^^^^^^^ which one comes first?
  help: write `1 << (bit + 1)` or `(1 << bit) + 1`
```

Na dúvida, use parênteses mesmo onde não são exigidos. Eles não custam nada.

O limite está longe do que alguém escreve à mão: 256 níveis de código, um dentro do outro, contando parênteses, chamadas, blocos e cada `else if`, e 10.000 operações em sequência, como numa soma. Um programa gerado por outro programa pode passar dele, e o erro é o `E0005`. A saída é dar um nome a uma parte da conta, ou levar parte do código para uma função.

### Overflow

Uma conta cujo resultado não cabe no tipo é um **overflow**, e em Grizzly um overflow é um trap. Você viu isso com o 27 no `hailstone`. A regra vale para os dois lados da faixa: num tipo sem sinal, subtrair além do zero também é overflow.

**Gera trap**

```c,grizzly
u32 stock = 3;
stock -= 5;
```

Há situações em que dar a volta é exatamente o que se quer, como num contador que gira ou num cálculo de checksum. Em outras, o certo é parar no limite do tipo, como no volume de um som, que não deve passar do máximo. Para as duas existe uma palavra, que envolve a conta:

```c,grizzly
u8 level = io.ask_u8("Nível: ");    // a pessoa digita 250
u8 a = level + 10;          // trap
u8 b = wrap(level + 10);    // dá a volta: 4
u8 c = sat(level + 10);     // para no limite: 255
```

`wrap` faz o resultado dar a volta, como o hodômetro de um carro que passa de 999999 para 000000. `sat`, de _saturar_, prende o resultado no maior ou no menor valor do tipo.

A regra completa cabe numa frase: toda conta que não cabe no tipo é um trap, exceto as que estão escritas dentro de `wrap(...)` ou de `sat(...)`. Ela vale para qualquer operador e para a expressão inteira de uma vez:

```c,grizzly
hash = wrap(hash * 31 + byte);
```

O efeito alcança só os operadores escritos entre os parênteses. Uma função chamada ali dentro continua com as regras normais.

O trap é para a conta cujo resultado só se conhece com o programa rodando. Quando a conta é feita só de números escritos no programa e de constantes, o compilador já sabe o resultado, e não espera o programa rodar para avisar:

**Não compila**

```c,grizzly
u8 a = 250 + 10;
```

```console
error[E0214]: 260 is outside `u8`, which holds 0 to 255
 --> exemplo.grz:1:8
  |
1 | u8 a = 250 + 10;
  |        ^^^^^^^^ this is 260
  help: write `wrap(250 + 10)` or `sat(250 + 10)` if that is what you mean
```

É o mesmo erro do literal que não cabe, como `u8 n = 300;`. Dentro de `wrap(...)` ou de `sat(...)` a conta continua valendo, e o resultado é calculado na compilação.

A diferença para o C é de intenção. Lá, dar a volta é o que acontece quando ninguém pensou no assunto. Aqui, é algo que você pede por escrito, e quem lê o programa vê que foi de propósito.

A divisão de um inteiro por zero é sempre um trap, mesmo dentro de `wrap` ou de `sat`, porque não existe resultado razoável para devolver.

O menor valor de um tipo com sinal dividido por -1 também é sempre um trap: `i32.min / -1` seria 2147483648, um a mais do que o maior `i32`.

Os deslocamentos de bits têm uma regra própria. Num deslocamento, os bits que saem pela ponta se perdem, e isso é o uso normal do operador, não um overflow: `0b1000_0001 << 1` num `u8` é `0b0000_0010`, sem trap. O que é conferido é a quantidade. Deslocar um `u32` em 32 posições ou mais é um trap, porque quase sempre é um defeito. Dentro de `wrap(...)` o resultado é zero, já que todos os bits saíram.

Uma quantidade negativa é o mesmo trap, e dentro de `wrap(...)` também dá zero.

Quando você quer que o bit que sai por um lado entre pelo outro, a operação é outra, a **rotação**. Todo tipo inteiro tem os métodos `rotl` e `rotr`, que giram os bits para a esquerda e para a direita e nunca falham: `x.rotl(1)` transforma `0b1000_0001` em `0b0000_0011`.

### Bits pelo nome

Em C, ler ou alterar alguns bits de um número é feito com máscaras e deslocamentos escritos à mão, como `(status >> 4) & 0x7`. Um número errado numa linha dessas passa despercebido. Todo tipo inteiro tem quatro métodos que fazem o mesmo trabalho pelo nome:

| Método | O que faz |
| --- | --- |
| `x.bit(3)` | Diz se o bit 3 está ligado, com um `bool` |
| `x.with_bit(3, true)` | Devolve `x` com o bit 3 ligado ou desligado |
| `x.field(4, 3)` | Devolve os 3 bits que começam no bit 4, como um número |
| `x.with_field(4, 3, 5)` | Devolve `x` com esses 3 bits trocados por 5 |

O bit 0 é o de menor valor.

```c,grizzly
u8 status = 0b0101_0010;
bool ready = status.bit(1);            // true
u8 mode = status.field(4, 3);          // 5
status = status.with_field(4, 3, 2);   // 0b0010_0010
```

As posições são conferidas como as de um array. Uma posição que o tipo não tem, como `status.bit(8)` num `u8`, é um erro de compilação quando está escrita no programa e um trap quando só é conhecida ao rodar. Um valor que não cabe no campo, como 9 em três bits, segue a mesma regra.

Outros três métodos contam bits, e também existem em todo tipo inteiro:

| Método | O que devolve |
| --- | --- |
| `x.trailing_zeros()` | Quantos bits desligados existem abaixo do primeiro bit ligado |
| `x.leading_zeros()` | Quantos bits desligados existem acima do último bit ligado |
| `x.count_ones()` | Quantos bits estão ligados |

```c,grizzly
u8 flags = 0b0010_1000;
u32 lowest = flags.trailing_zeros();   // 3: o primeiro bit ligado é o bit 3
u32 above = flags.leading_zeros();     // 2
u32 on = flags.count_ones();           // 2
```

O resultado é sempre um `u32`, e os três nunca falham. Quando o número é zero não há bit ligado para encontrar, e `trailing_zeros` e `leading_zeros` devolvem a largura do tipo, 8 num `u8` e 64 num `u64`. Num tipo com sinal, o que se conta são os bits como estão guardados: `i8 n = -1;` tem os oito bits ligados. Achar o primeiro bit ligado é o que um programa de sistemas faz o tempo todo, para saber qual interrupção chegou, qual bloco de um mapa de bits está livre ou quantos bits um número ocupa, e o processador tem uma instrução para cada uma dessas perguntas. É essa instrução que o programa usa.

No C gerado, cada método vira a máscara e o deslocamento que você escreveria à mão. Os operadores `&`, `|`, `^` e `<<` continuam disponíveis para os outros casos. O Capítulo 30 mostra como dar nome aos campos de um registrador de hardware.

### Misturando tipos

Os dois lados de uma conta precisam ter o mesmo tipo. Grizzly faz uma única conversão por conta própria: de um tipo menor para um maior que guarda todos os valores dele. Um `u8` vira `u32` sem que você peça, porque nada se perde.

```c,grizzly
u8 small = 200;
u32 wide = small;
wide += 100;
```

No sentido contrário, do maior para o menor, a conversão pode perder informação, e por isso nunca é automática.

**Não compila**

```c,grizzly
void main() {
    u32 wide = 300;
    u8 small = wide;
}
```

```console
error[E0202]: cannot convert `u32` to `u8` implicitly
 --> exemplo.grz:3:16
  |
3 |     u8 small = wide;
  |                ^^^^ this is a `u32`
  help: choose a conversion: `u8(wide)`, `u8.wrap(wide)` or `u8.sat(wide)`
```

Você escolhe o que fazer, e há três respostas possíveis:

```c,grizzly
u8 checked = u8(wide);
u8 wrapped = u8.wrap(wide);
u8 limited = u8.sat(wide);
```

São as mesmas três escolhas das contas, com as mesmas palavras. `u8(wide)` converte conferindo: se o valor não couber, é um trap. `u8.wrap(wide)` converte dando a volta: fica com os 8 bits de baixo, e 300 vira 44. `u8.sat(wide)` converte parando no limite, e 300 vira 255. A primeira forma é a que você quer quase sempre.

Misturar um tipo com sinal e um sem sinal também não é automático, porque nenhum dos dois guarda todos os valores do outro.

**Não compila**

```c,grizzly
void main() {
    i32 delta = -5;
    u32 total = 100;
    u32 sum = total + delta;
}
```

```console
error[E0203]: cannot mix `u32` and `i32` in the same operation
 --> exemplo.grz:4:15
  |
4 |     u32 sum = total + delta;
  |               ^^^^^^^^^^^^^ `total` is a `u32` and `delta` is an `i32`
  help: convert one of them, as in `i32(total) + delta`
```

Em C essa conta compila, converte o −5 num número enorme e devolve um resultado que parece certo por acidente. Aqui você decide para que tipo converter, e a conversão aparece escrita.

Entre um inteiro e um número com vírgula, e entre um `f32` e um `f64`, nenhuma conversão é automática, nem do menor para o maior. A média de três leituras pede as duas conversões:

```c,grizzly
u32 total = 50;
u32 count = 3;
f64 average = f64(total) / f64(count);
```

Um literal continua sem tipo próprio: em `average * 2`, o 2 é um `f64`.

Na volta, `i32(x)` descarta a fração. `i32(3.7)` é 3, e `i32(-3.7)` é -3. Se o que sobra não cabe no tipo, é um trap, como nas outras conversões.

Uma conta entre números com vírgula nunca é um trap. Um resultado maior que o maior valor do tipo vira infinito. Uma conta sem resultado, como `0.0 / 0.0`, dá um valor que não é um número, e que é diferente de todos os outros e até de si mesmo. Converter um desses dois valores para um inteiro é um trap.

### `usize`, o tipo das posições e dos tamanhos

O `usize` apareceu nos arrays, e daqui em diante ele está em quase todo programa. Ele responde a duas perguntas: em que posição está, e quantos são. Agora que você conhece as contas e as conversões, dá para ver por que ele existe e como ele convive com os outros inteiros.

Uma posição precisa alcançar qualquer ponto da memória, e o tamanho da memória muda de uma máquina para outra. Num computador, um `u32` não alcança tudo. Num chip pequeno, um `u64` gasta memória e instruções à toa. O `usize` acompanha a máquina para a qual o programa é compilado:

| Máquina | Tamanho do `usize` | `usize.max` |
| --- | --- | --- |
| Um computador de mesa | 64 bits | 18446744073709551615 |
| Uma placa com o ESP32-S3 | 32 bits | 4294967295 |
| Um Arduino Uno | 16 bits | 65535 |

Ele é o único tipo inteiro que muda de tamanho. Todos os outros têm o tamanho no nome.

Use `usize` para o que conta ou localiza coisas na memória: a posição num array, o tamanho de um texto, quantos elementos já foram preenchidos. É o tipo que `.len()` devolve, e a variável de um `for` que vai até `.len()` também é `usize`.

Para o resto, escolha um tipo de tamanho fixo. Uma temperatura, um preço ou a contagem de passos do `hailstone` não dependem da memória da máquina, e o programa deve dar o mesmo resultado em todas. O mesmo vale para um número gravado num arquivo ou enviado pela rede: quem vai ler pode estar numa máquina em que o `usize` tem outro tamanho.

### Convertendo de e para `usize`

Como o tamanho do `usize` muda, o compilador não o trata como igual a nenhum outro tipo, nem ao `u64` num computador de 64 bits.

| De | Para | Conversão |
| --- | --- | --- |
| `u8`, `u16` | `usize` | Automática |
| `u32` | `usize` | Automática, menos num chip de 16 bits, como o do Arduino Uno: `usize(n)` |
| `u64` | `usize` | Escrita: `usize(big)` |
| `i8`, `i16`, `i32`, `i64` | `usize` | Escrita: `usize(delta)`. Um valor negativo é um trap |
| `usize` | Qualquer outro | Escrita: `u32(count)`, `u64(count)` |

O `u32` segue a regra das outras conversões: ela só é automática quando todo valor cabe. Num computador e no ESP32-S3 todo `u32` cabe num `usize`. No Uno não cabe, e lá o compilador pede que você escreva a conversão, que é conferida. Um programa que usa `u16` ou `usize` para posições compila igual nos três.

A última linha é a que mais aparece na prática. Aqui, a média de uma lista de números:

**Não compila**

```c,grizzly
import std.io;

void main() {
    u32[5] primes = { 2, 3, 5, 7, 11 };
    u32 total = 0;
    for (prime in primes) {
        total += prime;
    }
    u32 mean = total / primes.len();
    io.println("{mean}");
}
```

```console
error[E0202]: expected `u32`, found `usize`: narrowing is never implicit
 --> exemplo.grz:9:16
  |
9 |     u32 mean = total / primes.len();
  |                ^^^^^^^^^^^^^^^^^^^^
  help: convert with `u32(...)`, which traps if the value does not fit
```

O `total` é `u32` e `primes.len()` é `usize`. O `u32` vira `usize` sozinho, a divisão é feita em `usize`, e o resultado não volta a ser `u32` sem que você peça. Converta o tamanho, e a conta inteira fica em `u32`:

```c,grizzly
import std.io;

void main() {
    u32[5] primes = { 2, 3, 5, 7, 11 };
    u32 total = 0;
    for (prime in primes) {
        total += prime;
    }
    u32 mean = total / u32(primes.len());
    io.println("{mean}");
}
```

```console
$ grizzly run exemplo.grz
5
```

Entre os colchetes de um array a regra é mais simples: qualquer tipo inteiro serve, sem conversão, porque a posição é conferida de todo jeito. Uma posição negativa é um trap, como qualquer outra que não existe.

### Subtraindo posições e tamanhos

O `usize` não tem sinal, e por isso não existe posição −1. O descuido mais comum é tirar 1 de um tamanho que pode ser zero:

**Gera trap**

```c,grizzly
import std.io;

void main() {
    usize count = 0;
    usize last = count - 1;
    io.println("{last}");
}
```

```console
$ grizzly run exemplo.grz
trap: overflow at exemplo.grz:5
```

Em C, essa conta dá a volta e `last` vira o maior número que o tipo guarda. Aqui o programa para na linha do defeito. Há duas formas de evitar o trap: teste antes se `count` é zero, ou troque a subtração por uma soma do outro lado da comparação. `i + 1 < count` diz o mesmo que `i < count - 1`, e funciona também quando `count` é zero.

Para percorrer um array de trás para a frente, não faça a conta à mão: o `for` com `rev`, no fim deste capítulo, cuida disso.

### Atribuir não é comparar

`=` guarda um valor. `==` compara dois valores. Em C, trocar um pelo outro dentro de um `if` compila e cria um defeito clássico. Em Grizzly a atribuição é uma instrução, e não um valor, então ela não pode aparecer onde se espera uma condição.

**Não compila**

```c,grizzly
if (n = 1) {
    io.println("um");
}
```

```console
error[E0002]: expected `==`, found `=`
 --> exemplo.grz:1:7
  |
1 | if (n = 1) {
  |       ^ `=` assigns a value
  help: write `==` to compare
```

Pelo mesmo motivo, não se escreve `a = b = 0;`. São duas instruções: `a = 0; b = 0;`.

### Ordem das operações

A ordem é a da matemática e a do C: multiplicação e divisão antes de soma e subtração, e parênteses para mudar isso. Há uma diferença em relação ao C, para melhor. Os operadores de bits são calculados antes das comparações, e portanto

```c,grizzly
if (n & 1 == 0) {
```

quer dizer "se o último bit de `n` é zero", que é o que parece. Em C, a mesma linha compara 1 com 0 primeiro e exige parênteses para funcionar.

Há uma segunda diferença, que não se vê no texto do programa. As partes de uma conta, os argumentos de uma chamada e os valores de um `println` são calculados sempre da esquerda para a direita. Em `f(a(), b())`, a função `a` roda antes de `b`. Em C essa ordem fica a critério do compilador, e um programa que depende dela pode mudar de resultado de uma máquina para outra.

## Funções

Uma **função** é um trecho de programa com nome, que recebe valores e pode devolver um. Você escreveu três no Capítulo 3. Esta era uma delas:

```c,grizzly
u32 next(u32 n) {
    if (n % 2 == 0) {
        return n / 2;
    }
    return 3 * n + 1;
}
```

A primeira linha é a **assinatura**, e ela diz tudo o que alguém precisa para usar a função: o tipo do valor devolvido, o nome e os **parâmetros**, cada um com o seu tipo. Uma função com mais de um parâmetro os separa com vírgula:

```c,grizzly
u32 largest(u32 a, u32 b) {
    if (a > b) {
        return a;
    }
    return b;
}
```

Para usar a função, você a **chama**, com um valor para cada parâmetro, na mesma ordem: `largest(steps, 100)`. Passar valores a mais, a menos ou do tipo errado é erro de compilação.

### Devolvendo valores

O `return` encerra a função e entrega o valor a quem chamou. Uma função que declara um tipo de retorno precisa devolver um valor em todos os caminhos possíveis.

**Não compila**

```c,grizzly
u32 next(u32 n) {
    if (n % 2 == 0) {
        return n / 2;
    }
}
```

```console
error[E0206]: function `next` does not return a value on every path
 --> exemplo.grz:1:5
  |
1 | u32 next(u32 n) {
  |     ^^^^ one path reaches the end without a `return`
```

Quando `n` é ímpar, a função chegaria ao fim sem ter o que devolver. Em C isso compila e devolve lixo.

Uma função `void` não devolve nada. Ela termina quando chega à última chave, ou antes, num `return;` sem valor, como o que recusava o zero no `hailstone`.

### Parâmetros são cópias

Quando você chama uma função, cada parâmetro recebe uma cópia do valor que você passou. A função pode mudar o parâmetro à vontade, e nada acontece com a variável original.

```c,grizzly
void main() {
    u32 x = 10;
    halve(x);
    io.println("{x}");
}

void halve(u32 n) {
    n = n / 2;
}
```

Este programa escreve 10. A função `halve` dividiu a cópia dela, e `x` continuou como estava. Foi por isso que, no Capítulo 3, `next` devolvia o resultado e a `main` escrevia `n = next(n);`.

Existe uma forma de deixar uma função mexer numa variável de quem a chamou. Ela é assunto do Capítulo 6.

### Uma função pode chamar a si mesma

```c,grizzly
u32 count_steps(u32 n) {
    if (n == 1) {
        return 0;
    }
    return 1 + count_steps(next(n));
}
```

Esta versão de `count_steps` não tem laço. Ela diz: do 1 até o 1 são zero passos, e de qualquer outro número é um passo a mais do que a partir do número seguinte. Uma função que se chama assim é **recursiva**.

## Comentários

Um comentário é um texto para quem lê o programa. O compilador o ignora. Há duas formas:

```c,grizzly
// Vai até o fim da linha.

/* Começa aqui
   e termina aqui. */
```

A primeira é a mais usada. Um bom comentário diz o que o código não consegue dizer sozinho: por que algo é feito, e não o que a linha faz.

## Controle de fluxo

Um programa não roda sempre em linha reta. Ele escolhe caminhos e repete trechos.

### `if`

```c,grizzly
if (n == 0) {
    io.println("zero");
} else if (n % 2 == 0) {
    io.println("par");
} else {
    io.println("ímpar");
}
```

As condições são testadas em ordem, e só o primeiro bloco cuja condição é verdadeira é executado. O `else` final, que é opcional, cobre o que sobrou.

Duas regras valem para o `if` e para todos os laços.

A primeira: a condição precisa ser um `bool`. Um número não serve como condição.

**Não compila**

```c,grizzly
void main() {
    u32 n = 3;
    if (n) {
        io.println("não é zero");
    }
}
```

```console
error[E0204]: expected `bool`, found `u32`
 --> exemplo.grz:3:9
  |
3 |     if (n) {
  |         ^ this is a `u32`
  help: write a comparison, as in `n != 0`
```

Escreva o que você quer dizer: `if (n != 0)`.

A segunda: as chaves são obrigatórias, mesmo com uma instrução só. Em C, as chaves opcionais permitem acrescentar uma segunda linha recuada que parece estar dentro do `if` e não está. Em Grizzly, `if (n == 0) return;` é um erro de compilação.

### `while`

O `while` repete o bloco enquanto a condição for verdadeira. A condição é testada antes de cada volta, e se já começa falsa o bloco não roda nenhuma vez.

```c,grizzly
while (n != 1) {
    n = next(n);
}
```

Dentro de um laço, `break` sai dele na hora e `continue` pula para a próxima volta. Um laço sem fim natural se escreve com `while (true)` e termina com um `break`:

```c,grizzly
while (true) {
    u32 n = io.ask_u32("Número (0 para sair): ");
    if (n == 0) {
        break;
    }
    io.println("{} passos", count_steps(n));
}
```

### `for`

O `for` percorre uma faixa de números:

```c,grizzly
for (i in 0..5) {
    io.println("{i}");
}
```

Este laço escreve 0, 1, 2, 3 e 4. A faixa `a..b` começa em `a` e termina antes de `b`. Parece estranho no começo, mas combina com a contagem a partir de zero: `0..primes.len()` passa por todas as posições de um array, sem sobra e sem falta.

```c,grizzly
for (i in 0..primes.len()) {
    io.println("{}", primes[i]);
}
```

Há mais duas formas. Com `by`, o laço anda em passos maiores que 1. Com `rev`, ele percorre a mesma faixa de trás para a frente.

```c,grizzly
for (i in 0..10 by 3) {
    io.println("{i}");
}

for (i in rev 0..4) {
    io.println("{i}");
}
```

O primeiro escreve 0, 3, 6 e 9. O segundo escreve 3, 2, 1 e 0.

A variável do laço é criada pelo `for`, existe só dentro dele e não pode ser alterada no corpo. O tipo dela vem dos limites da faixa: se um deles é `u32`, como o `LAST` do Capítulo 3, ela é `u32`.

Os limites são calculados uma vez só, antes da primeira volta. Uma faixa que termina onde começa, ou antes, não dá volta nenhuma: `for (i in 5..3)` não escreve nada.

A mesma faixa serve numa condição. `hour in 0..24` é verdadeiro quando `hour` está na faixa, e diz o mesmo que `hour >= 0 && hour < 24` com menos chance de errar um dos lados.

### Para quem vem do C

O `for` do C, com três partes separadas por ponto e vírgula, não existe em Grizzly. Estas são as traduções:

| Em C | Em Grizzly |
| --- | --- |
| `for (int i = 0; i < n; i++)` | `for (i in 0..n)` |
| `for (i = 0; i < n; i += 2)` | `for (i in 0..n by 2)` |
| `for (i = n - 1; i >= 0; i--)` | `for (i in rev 0..n)` |
| `for` com várias variáveis ou condição livre | `while (cond) { ... }` |

A troca não é só de aparência. Como a variável do laço não muda no corpo e o compilador conhece a faixa inteira, ele consegue provar que `primes[i]` está sempre dentro do array e dispensa a conferência de limites em cada volta. E o terceiro laço da tabela, em C, nunca termina quando `i` é de um tipo sem sinal, porque `i >= 0` é sempre verdade. Com `rev` esse defeito não tem como ser escrito.

## Resumo

Você agora conhece a base sobre a qual o resto da linguagem se apoia:

- Toda variável tem um tipo e nasce com um valor. O que não muda é `const`.
- Os inteiros têm tamanho fixo e declarado. Um literal assume o tipo que o lugar pede.
- Uma conta que não cabe no tipo é um trap, a não ser que você peça outro comportamento com `wrap` ou `sat`. Se o compilador já conhece o resultado, é um erro de compilação.
- Conversões que podem perder informação são sempre escritas por você.
- Posições e tamanhos são `usize`, que acompanha o tamanho da memória da máquina. Para os outros números, use um tipo de tamanho fixo.
- Bits são lidos e alterados pelo nome, com `bit`, `field`, `with_bit` e `with_field`, e a posição é conferida.
- Um array conhece o próprio tamanho, e uma posição inválida nunca é lida.
- Uma função declara o que recebe e o que devolve, e recebe cópias.
- Condições são `bool`, chaves são obrigatórias, e o `for` percorre faixas.

Em quase todos esses pontos a regra é a mesma: o que em C é um defeito silencioso, em Grizzly é um erro de compilação ou, quando só dá para saber rodando, um trap.

Até aqui todos os valores foram números pequenos, copiados de um lado para outro sem custo. No Capítulo 5 o programa passa a lidar com texto, que pode ser grande e que não convém copiar. É aí que entra a ideia mais importante da linguagem.
