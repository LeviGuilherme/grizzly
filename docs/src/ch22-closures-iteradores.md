# Closures e iteradores

> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 22 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 21](ch21-hex-dump.md) você passou uma função como argumento, escreveu uma closure e criou um tipo que o `for` sabe percorrer.
>
> **Você precisa de:** as referências do [Capítulo 6](ch06-dono-unico.md) e as interfaces do [Capítulo 18](ch18-generics.md).
>
> **Neste capítulo.** As funções como valores, o que uma closure captura e quanto tempo ela vive, os iteradores e os métodos prontos deles.
>
> **Depois.** O [Capítulo 23](ch23-task-graph.md) guarda um plano em que cada passo espera por outros, e o [Capítulo 25](ch25-sensor-pipeline.md) usa closures para criar tarefas.
>
> **Termos.** Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Um *pool* é um conjunto de valores do mesmo tipo em que cada um tem um lugar que não muda. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte III](parte-3.md).

No Capítulo 21 você passou uma função como argumento, escreveu uma closure que capturou uma variável, e criou um tipo que o `for` sabe percorrer. Este capítulo dá as regras das três coisas: o que é o tipo `fn`, como uma closure captura e quanto tempo ela vive, o que é um iterador e o que se pode fazer com ele.

As duas ideias vêm das linguagens funcionais, onde costumam custar memória alocada e chamadas indiretas. Aqui elas seguem a regra do resto da linguagem: nenhuma aloca memória, e o código gerado é o do laço que você escreveria à mão.

## Funções como valores

O nome de uma função, escrito sem os parênteses, é um valor. O tipo desse valor é escrito como uma declaração de função, com `fn` no lugar do nome: primeiro o tipo do resultado, depois `fn` e os tipos dos parâmetros entre parênteses:

| Tipo | Uma função que |
| --- | --- |
| `bool fn(u8)` | Recebe um `u8` e devolve um `bool` |
| `u32 fn(u32, u32)` | Recebe dois `u32` e devolve um `u32` |
| `void fn(ref Wave)` | Recebe uma `Wave` para alterar e não devolve nada |
| `u32!Error fn()` | Não recebe nada e pode falhar |

Um valor desses pode ser guardado numa variável, passado como argumento e guardado num campo de struct. Quem vem do C conhece a ideia como ponteiro para função, com uma escrita bem mais difícil de ler.

O uso mais comum, além do argumento que você já viu, é a tabela de ações:

```c,grizzly
struct Entry {
    str name;
    void fn(ref Wave) run;
}

void turn_on(ref Wave wave) {
    wave.on = true;
}

void turn_off(ref Wave wave) {
    wave.on = false;
}

const Entry[2] COMMANDS = {
    { .name = "on", .run = turn_on },
    { .name = "off", .run = turn_off },
};
```

```c,grizzly
for (entry in COMMANDS) {
    if (entry.name == word) {
        entry.run(&wave);
    }
}
```

O nome também pode vir de um módulo, como `crc.update`, ou de um tipo, como `Time.advance`. O formato tem de ser o mesmo: os mesmos parâmetros, com os mesmos `ref`, e o mesmo resultado. Uma função que exige algo com `where`, ou que guarda um parâmetro dentro de outro, com `from(a: b)`, não serve de valor, porque o tipo `fn` não teria como contar isso a quem chama. Nesses casos, entregue uma closure que a chame.

Um campo `fn` é chamado como uma função, com os argumentos e o `&` de sempre. Um valor `fn` nunca é nulo: como toda variável, ele nasce com um valor, e aqui o valor é uma função que existe. Por isso o tipo `fn` não tem valor zerado, e uma struct com um campo `fn` não pode ser criada com as chaves vazias:

**Não compila**

```c,grizzly
Entry empty = {};
```

```console
error[E0212]: `Entry` has no zero value
 --> exemplo.grz:1:15
  |
1 | Entry empty = {};
  |               ^^ the field `run` is a `fn` and must be given
```

Funções também não são comparadas nem escritas num texto formatado. Quem precisa saber qual é a função guarda um nome ao lado dela, como em `Entry`.

## Closures

Uma **closure** é uma função sem nome, escrita no lugar em que é usada. Antes da seta vêm os parâmetros, e depois dela, o resultado:

| Escrita | Significado |
| --- | --- |
| `b => b == 10` | Um parâmetro, e uma expressão que é o resultado |
| `(a, b) => a + b` | Dois parâmetros |
| `() => 42` | Nenhum parâmetro |
| `b => { total += b; }` | Um bloco de instruções no lugar da expressão |

Na forma com bloco, o resultado é dado com `return`, como numa função. Um `return` ou um `try` dentro da closure sai da closure, e não da função em que ela foi escrita. Pela mesma razão, um `break` não alcança um laço de fora.

Os tipos não são escritos. Uma closure só pode aparecer onde se espera um `fn`, e é desse tipo que o compilador tira o tipo de cada parâmetro e o do resultado:

```c,grizzly
bool fn(u8) is_digit = b => b >= '0' && b <= '9';
usize digits = count(data, b => b >= '0' && b <= '9');
```

Na primeira linha, o tipo vem da variável. Na segunda, do parâmetro de `count`. Em nenhum dos casos há o que adivinhar, e uma closure com o formato errado é o erro `E0205` que você viu no Capítulo 21.

### Captura

Uma closure enxerga as variáveis da função em que foi escrita. Usar uma delas é **capturá-la**.

```c,grizzly
u8 newline = '\n';
usize lines = count(data, b => b == newline);
```

A captura é um empréstimo, igual aos do Capítulo 6. A closure não copia `newline` nem se torna dona dela. Ela guarda uma referência, e por isso se comporta como uma referência.

Quando a closure só lê a variável, o empréstimo é para leitura. Quando altera, é para escrita:

```c,grizzly
u32 sum = 0;
each(data, b => { sum += b; });
io.println("{sum}");
```

A função `each` chama a closure para cada byte, e a closure soma em `sum`, que pertence a quem chamou. Quando `each` retorna, a closure deixa de existir e `sum` volta a ser uma variável como outra qualquer.

As duas regras das referências valem aqui sem mudança. Enquanto a closure ainda for usada, a variável capturada para escrita não pode ser tocada por outro caminho:

**Não compila**

```c,grizzly
void main() {
    u32 sum = 0;
    void fn(u8) add = b => { sum += b; };
    sum = 10;
    add(1);
}
```

```console
error[E0501]: `sum` is changed while a reference to it is still in use
 --> exemplo.grz:4:5
  |
4 |     sum = 10;
  |     ^^^ `sum` is changed here
  note: `add` has captured `sum` since line 3
  note: `add` is used again on line 5
```

A mensagem é a mesma de qualquer referência, e a correção também: usar `add` pela última vez antes de mexer em `sum`.

Uma closure que captura para escrita tem mais uma restrição, pela mesma razão que faz existir um `ref` só de cada vez. Ela não é copiada. Entregá-la como argumento é um empréstimo, que dura a chamada. Atribuí-la a outra variável é uma mudança de dono, e a variável antiga deixa de valer, como acontece com um recurso. Assim nunca existem dois caminhos de escrita para a mesma variável. Uma closure que só lê pode ser copiada à vontade.

Capturar é pedir emprestado, e quem pede emprestado não dá o que não é seu. Uma closure não pode mover para fora uma variável que capturou.

O tipo `fn` também não diz se a função que está ali guarda referências. Por isso, quando uma chamada por um valor `fn` devolve uma referência, o compilador supõe que ela pode vir de qualquer referência entregue na chamada, ou do que a closure capturou. É o que ele já faz com uma função sem `from`, no Capítulo 18.

Pela mesma razão, uma closure que altera uma variável não devolve uma referência para ela, porque a chamada seguinte a alteraria com a referência ainda em uso. E nenhuma closure guarda, numa variável capturada, uma referência que recebeu: quem a chama não teria como saber que ela ficou lá.

### Quanto tempo vive uma closure

A segunda regra das referências diz que uma referência não vive mais que a origem. Uma closure que capturou uma variável não pode sair da função em que a variável mora:

**Não compila**

```c,grizzly
u32 fn(u32) adder(u32 n) {
    return x => x + n;
}
```

```console
error[E0504]: the returned closure captures `n`, which ends with the function
 --> exemplo.grz:2:12
  |
2 |     return x => x + n;
  |            ^^^^^^^^^^ captures `n`
  help: return a struct that holds the value and has a method, or a `Closure<F, N>`, with the value in brackets
```

Em outras linguagens esse código funciona, porque a closure leva `n` consigo para um bloco de memória alocado às escondidas. Grizzly não aloca às escondidas, e por isso a regra é simples: **uma closure vive, no máximo, até o fim do bloco em que foi escrita.** Ela serve para ser entregue a uma função que a usa e retorna.

Quando um comportamento precisa durar mais, ele ganha um tipo. Uma struct guarda os dados, um método faz o trabalho, e o valor pode ser devolvido, copiado e guardado como qualquer outro:

```c,grizzly
struct Adder {
    u32 n;

    u32 apply(Adder adder, u32 x) {
        return x + adder.n;
    }
}
```

É isso que uma closure é por dentro, com a diferença de que a struct é dona dos seus dados.

Uma closure que não captura nada é uma função comum. Ela não se refere a nada, e não tem restrição nenhuma: pode ser devolvida e guardada numa tabela constante.

Uma struct com um campo `fn` pode guardar uma closure que capturou algo, e então vive tanto quanto ela. É uma struct que guarda referências, e por isso, quando é pública, é declarada `pub ref struct`, como no Capítulo 14.

### Closures que são guardadas

Há casos em que escrever uma struct para cada comportamento pesa: a ação de um botão, o que fazer quando um temporizador vence, uma tabela de comandos montada com o programa rodando. Para eles existe a closure que leva os seus dados consigo.

Uma lista entre colchetes, antes dos parâmetros, diz o que a closure **copia** para dentro de si:

```c,grizzly
import std.closure: Closure;

void main() {
    Closure<u32 fn(u32), 4> add5 = adder(5);
    io.println("{}", add5(10));
}

Closure<u32 fn(u32), 4> adder(u32 n) {
    return [n] x => x + n;
}
```

Este programa escreve 15. A closure não se refere mais ao `n` da função, que acabou. Ela tem a sua cópia.

O tipo `Closure<F, N>` vem da biblioteca, e segue a ideia do `Text<N>` e da `List<T, N>`: guarda uma função do tipo `F` e até `N` bytes de dados copiados, dentro do próprio valor. Nada é alocado. O valor pode ser devolvido, guardado num campo, posto numa lista ou num pool, e é aceito onde se espera um `F`.

O que não cabe é recusado na compilação:

**Não compila**

```c,grizzly
import std.closure: Closure;

Closure<u32 fn(u32), 4> scaler(u32 a, u32 b) {
    return [a, b] x => x * a + b;
}
```

```console
error[E0215]: this closure carries 8 bytes, and a `Closure<u32 fn(u32), 4>` holds 4
 --> exemplo.grz:4:12
  |
4 |     return [a, b] x => x * a + b;
  |            ^^^^^^^^^^^^^^^^^^^^^ `a` and `b` are 4 bytes each
  help: use a `Closure<u32 fn(u32), 8>` or larger
```

Contar bytes à mão é um trabalho que o compilador faz melhor. No lugar do número, `auto` pede a ele o tamanho exato:

```c,grizzly
Closure<u32 fn(u32), auto> adder(u32 n) {
    return [n] x => x + n;
}
```

O tipo continua fixo e conhecido na compilação: aqui ele é `Closure<u32 fn(u32), 4>`, e é isso que o editor e o `grizzly doc` mostram. O `auto` vale numa variável local que já nasce com o valor e no retorno de uma função. Num campo de struct e num item `pub`, o número é escrito, porque ali ele é um compromisso com quem usa:

**Não compila**

```c,grizzly
pub Closure<u32 fn(u32), auto> adder(u32 n) {
    return [n] x => x + n;
}
```

```console
error[E0216]: a public item needs its size written
 --> exemplo.grz:1:26
  |
1 | pub Closure<u32 fn(u32), auto> adder(u32 n) {
  |                          ^^^^ the compiler would use 4 here
  help: write `Closure<u32 fn(u32), 4>`
```

As regras de sempre continuam valendo. O que vai nos colchetes é copiado, ou movido quando o tipo não é copiável. O compilador só aceita no corpo as variáveis que estão nos colchetes: outra qualquer ficaria para trás quando a função terminasse.

O valor inteiro segue a regra de um recurso: um `Closure<F, N>` é movido, e nunca copiado, porque pode levar dentro de si algo que não se copia, como um arquivo aberto. Quando ele acaba, o que carrega é liberado.

O que a closure carrega é só para leitura. Ela não consegue contar quantas vezes foi chamada, por exemplo:

**Não compila**

```c,grizzly
import std.closure: Closure;

Closure<u32 fn(), 4> counter() {
    u32 n = 0;
    return [n] () => {
        n += 1;
        return n;
    };
}
```

```console
error[E0208]: `n` was copied into the closure, and is read-only there
 --> exemplo.grz:6:9
  |
6 |         n += 1;
  |         ^ changed here
  help: keep a state that changes in a struct with a method
```

Um comportamento com um estado que muda é uma struct com um método, como a `Adder` desta seção.

Uma referência só pode ir nos colchetes se apontar para algo que dura o programa inteiro, como numa struct guardada num pool.

| | Closure comum | Com colchetes |
| --- | --- | --- |
| Captura | Empresta as variáveis | Copia as que estão nos colchetes |
| Vive | Até o fim do bloco | Enquanto o valor existir |
| Tipo | `F` | `Closure<F, N>` |
| Serve para | Entregar a uma função que a usa e retorna | Guardar e chamar mais tarde |

### `fn` como tipo e como exigência

Um parâmetro do tipo `bool fn(u8)` recebe dois endereços: o do código e o das variáveis capturadas. A chamada passa por esse endereço, como um ponteiro para função em C. Há uma versão só da função que recebe, e cada chamada à closure custa um salto indireto.

Quando esse salto importa, o `fn` pode ser usado como exigência de um molde, do mesmo jeito que uma interface:

```c,grizzly
usize count<F: bool fn(u8)>(const u8[] bytes, F test) {
```

Na chamada nada muda: continua sendo `count(data, printable)` ou `count(data, b => b == newline)`. Agora o compilador gera uma versão de `count` para cada função ou closure entregue, com o corpo dela embutido no laço. O resultado é o laço escrito à mão. É a mesma escolha que o Capítulo 18 mostrou entre `S: Sensor` e `dyn Sensor`: uma cópia por uso e nenhuma chamada indireta, ou uma versão só e um salto por chamada.

| Parâmetro | Versões geradas | Custo da chamada |
| --- | --- | --- |
| `bool fn(u8) test` | Uma | Um salto indireto |
| `F test`, com `F: bool fn(u8)` | Uma por closure | Nenhum |

A biblioteca padrão usa a segunda forma nos métodos de iterador, que rodam dentro de laços.

## Iteradores

Um **iterador** é um valor que entrega outros valores, um de cada vez. A interface vem com a linguagem:

```c,grizzly
interface Iterator<T> {
    T? next(ref Self it);
}
```

Uma interface pode ter parâmetros, como uma struct. `Iterator<u64>` é um iterador de números, e `Iterator<const u8[]>`, de slices de bytes. As interfaces que você escreve também podem. Um tipo declara cada interface uma vez só: não há como ser `Iterator<u64>` e `Iterator<str>` ao mesmo tempo, e por isso o compilador sempre sabe o que o tipo entrega. O método `next` devolve o próximo valor, ou `none` quando acabou.

O `for` é escrito sobre essa interface. Estes dois trechos são o mesmo programa:

```c,grizzly
for (row in Chunks.over(data, 16)) {
    print_row(offset, row);
}
```

```c,grizzly
Chunks rows = Chunks.over(data, 16);
while (rows.next() is some row) {
    print_row(offset, row);
}
```

O que pode vir depois do `in` é, portanto:

- uma faixa, como `0..n`;
- um array, um slice, ou o que é aceito como slice, como uma `List`;
- qualquer tipo que satisfaça `Iterator<T>`.

O laço fica com o iterador, como a variável `rows` do segundo trecho. Se ele estava numa variável, é copiado para o laço, ou movido quando não é copiável, e a variável não anda.

### Um iterador não precisa de uma coleção

O iterador do Capítulo 21 percorria bytes que já existiam. Um iterador também pode calcular cada valor na hora de entregá-lo. Este produz a sequência do Capítulo 3:

```c,grizzly
struct Hailstone : Iterator<u64> {
    u64 n;
    bool done;

    Hailstone start(u64 n) {
        return { .n = n };
    }

    u64? next(ref Self it) {
        if (it.done) {
            return none;
        }
        u64 value = it.n;
        if (value == 1) {
            it.done = true;
        } else if (value % 2 == 0) {
            it.n = value / 2;
        } else {
            it.n = 3 * value + 1;
        }
        return value;
    }
}
```

```c,grizzly
for (n in Hailstone.start(6)) {
    io.print("{n} ");
}
```

Este trecho escreve `6 3 10 5 16 8 4 2 1`. Nenhum array foi criado. O iterador ocupa dezesseis bytes, e cada número existe só durante a sua volta do laço.

### Métodos prontos

Uma interface pode trazer métodos já escritos, além dos que ela exige. Eles são escritos dentro da interface, com corpo, e usam só o que a interface promete. Todo tipo que a satisfaz os recebe.

```c,grizzly
interface Iterator<T> {
    T? next(ref Self it);

    usize count(Self it) {
        usize total = 0;
        while (it.next() is some _) {
            total += 1;
        }
        return total;
    }
}
```

O método `count` foi escrito uma vez, e vale para `Chunks`, para `Hailstone` e para os iteradores que você ainda vai escrever:

```c,grizzly
usize steps = Hailstone.start(27).count();
```

Este trecho põe 112 em `steps`.

Um tipo que sabe fazer melhor escreve a sua versão, com a mesma assinatura, e é ela que passa a valer para ele. Um iterador sobre um slice, por exemplo, sabe quantos valores faltam sem percorrer nenhum.

Por um `dyn`, só podem ser chamados os métodos que recebem o valor por referência e não têm parâmetros de molde. O `next` serve, e o `count`, que recebe uma cópia, não.

A `Iterator` da biblioteca traz estes métodos:

| Método | O que faz |
| --- | --- |
| `count()` | Conta os valores |
| `any(test)` | Diz se algum valor passa no teste, e para no primeiro |
| `all(test)` | Diz se todos passam, e para no primeiro que não passa |
| `find(test)` | Devolve o primeiro valor que passa, ou `none` |
| `filter(test)` | Devolve um iterador só com os valores que passam |
| `map(change)` | Devolve um iterador com cada valor transformado |
| `limit(n)` | Devolve um iterador com os `n` primeiros valores |
| `skip(n)` | Devolve um iterador sem os `n` primeiros valores |

Os quatro últimos devolvem outro iterador, e por isso as chamadas se encadeiam:

```c,grizzly
u64 ceiling = 1000;
bool high = Hailstone.start(27).any(n => n > ceiling);

for (n in Hailstone.start(27).filter(n => n % 2 == 1).limit(4)) {
    io.print("{n} ");
}
```

`high` é `true`, e o laço escreve `27 41 31 47`, os quatro primeiros ímpares da sequência.

Para usar esses métodos sobre um array, um slice ou uma lista, peça o iterador com `iter()`, que entrega uma cópia de cada elemento:

```c,grizzly
usize text = data.iter().filter(printable).count();
```

Uma cadeia dessas é **preguiçosa**. `filter` e `limit` não percorrem nada: só montam um iterador que guarda o anterior. O trabalho acontece quando alguém pede valores, com um `for` ou com um método como `count`, e cada valor atravessa a cadeia inteira antes de o seguinte ser pedido. Não existe lista intermediária, e o laço que usa `limit(4)` para de calcular a sequência no quarto ímpar.

Para guardar os valores, a lista tem o método `add_all`, que recebe um iterador e pode falhar quando a capacidade acaba:

```c,grizzly
List<u64, 16> odd = {};
try odd.add_all(Hailstone.start(27).filter(n => n % 2 == 1).limit(16));
```

Quando a capacidade acaba no meio, os valores que couberam ficam na lista.

O tipo de uma cadeia com closures não tem nome que se possa escrever, porque cada closure é diferente de todas as outras. Uma cadeia é usada onde foi montada, num `for`, num método ou como argumento de um molde. Ela também guarda as capturas das suas closures, e vive tanto quanto elas.

### As letras de um texto

O `for` sobre um `str` entrega bytes, e basta para procurar um espaço ou uma vírgula. Quando a pergunta é sobre letras, o texto entrega um iterador delas com `runes()`:

```c,grizzly
import std.io;

void main() {
    str word = "ação";
    for (r in word.runes()) {
        io.print("{r} ocupa {}; ", r.len());
    }
    io.println("");
    io.println("{} letras em {} bytes", word.runes().count(), word.len());
}
```

```console
$ grizzly run exemplo.grz
a ocupa 1; ç ocupa 2; ã ocupa 2; o ocupa 1; 
4 letras em 6 bytes
```

Cada item é uma **`rune`**, o tipo básico que guarda uma letra: o seu número no Unicode, a tabela que dá um número a cada letra de cada idioma, e também aos sinais e aos emojis. São 32 bits. Uma `rune` é sempre um número que essa tabela permite, do mesmo jeito que um `str` é sempre texto.

Entre aspas simples, uma letra fora do ASCII é uma `rune`. Uma letra do ASCII vale para os dois lados, e fica com o tipo que o lugar pede:

```c,grizzly
usize count_a(str text) {
    usize total = 0;
    for (r in text.runes()) {
        if (r == 'a' || r == 'ã' || r == 'á' || r == 'à' || r == 'â') {
            total += 1;
        }
    }
    return total;
}
```

As letras são comparadas e ordenadas pelo número, e por isso `r >= '0' && r <= '9'` pergunta se `r` é um algarismo. Contas não são aceitas: somar um a uma letra pode dar algo que não é letra. Para fazer uma conta, passe pelo número:

| Operação | O que faz | Devolve |
| --- | --- | --- |
| `s.runes()` | As letras de um `str` ou de um `Text`, em ordem | Um iterador de `rune` |
| `r.len()` | Quantos bytes a letra ocupa num texto, de 1 a 4 | `usize` |
| `u32(r)` | O número da letra | `u32` |
| `rune.from(n)` | A letra de número `n`, ou `none` se não houver | `rune?` |
| `t.push(r)` | Acrescenta a letra a um `Text` | `void!text.Error` |

Uma `rune` escrita com `{r}` sai como a letra. Com `{r:x}` sai o número dela em hexadecimal, e `{r:04x}` é a forma usada nas tabelas do Unicode.

Com isso, um filtro de texto é um laço. Este copia um texto e deixa de fora o que não é ASCII, que são as letras de um byte só:

```c,grizzly
import std.text;

void!text.Error keep_ascii(ref text.Text<64> out, str source) {
    out.clear();
    for (r in source.runes()) {
        if (r.len() == 1) {
            try out.push(r);
        }
    }
}
```

O que uma pessoa chama de letra pode ser mais de uma `rune`. O `é` pode ser escrito como uma só, ou como um `e` seguido de um acento que se junta a ele, e a família de um emoji são várias pessoas unidas. `runes()` entrega cada parte.

Para saber que tipo de letra é, pergunte a ela:

| Em qualquer idioma | Só no ASCII | Verdadeiro para |
| --- | --- | --- |
| `r.is_letter()` | `r.is_letter_ascii()` | Uma letra: `a`, `ã`, `Ж`, `熊` |
| `r.is_upper()` | `r.is_upper_ascii()` | Uma maiúscula: `A`, `Ã`, `Ж` |
| `r.is_lower()` | `r.is_lower_ascii()` | Uma minúscula: `a`, `ã`, `ж` |
| `r.is_digit()` | `r.is_digit_ascii()` | Um algarismo de 0 a 9, na escrita de algum idioma: `7`, `٧` |
| `r.is_space()` | `r.is_space_ascii()` | Um espaço, uma tabulação, uma quebra de linha |

As da primeira coluna seguem a versão 17.0 do Unicode, e consultam uma tabela que só entra no programa que as chama. As da segunda não têm tabela, e servem também para um `u8`, como em `line[0].is_digit_ascii()`. Use a segunda para ler um formato, como um número ou um comando. O `٧` é um algarismo, mas `u32.parse` não o aceita.

### Palavras, partes e linhas

Três métodos percorrem um texto em pedaços maiores que uma letra. Cada item é um `str`, um pedaço do original, e nada é copiado:

| Método | Os itens |
| --- | --- |
| `s.words()` | As palavras, separadas por um ou mais espaços. Nenhuma é vazia |
| `s.split(sep)` | As partes entre um separador e o seguinte, inclusive as vazias |
| `s.lines()` | As linhas, sem o `\n` ou o `\r\n` do fim |

```c,grizzly
import std.io;

void main() {
    str table = "nome,cidade\nAna,São Paulo\nJosé,\n";
    for (line in table.lines().skip(1)) {
        for (field in line.split(",")) {
            io.print("[{field}]");
        }
        io.println(" {}", line.split(",").count());
    }
    io.println("{} palavras", "  a casa   é azul ".words().count());
}
```

```console
$ grizzly run exemplo.grz
[Ana][São Paulo] 2
[José][] 2
4 palavras
```

Uma quebra de linha no fim do texto termina a última linha, e não começa outra. Com um separador vazio, `split` entrega o texto inteiro, uma vez. Os itens valem enquanto o texto original não mudar, mesmo depois do item seguinte.

### De onde vêm os itens

Quando os itens de um iterador são valores, como os `u64` da `Hailstone`, não há mais nada a dizer: cada um é uma cópia, e é seu.

Quando são referências, vale a regra do Capítulo 18. O resultado de `next` pode vir de qualquer referência recebida, e a única que `next` recebe é o próprio iterador. Por isso o compilador trata cada item como emprestado do iterador, válido até a chamada seguinte de `next`.

Para alguns iteradores isso é a verdade exata. Um iterador que lê linhas de um arquivo tem um buffer só, dentro de si, e cada linha entregue é uma janela para esse buffer, que a leitura seguinte sobrescreve. O `for` respeita a regra sem esforço, porque cada item deixa de ser usado antes da volta seguinte. Segurar dois itens ao mesmo tempo é que é recusado:

**Não compila**

```c,grizzly
void main() {
    u8[6] data = { 1, 2, 3, 4, 5, 6 };
    Chunks rows = Chunks.over(data, 2);
    const u8[]? first = rows.next();
    const u8[]? second = rows.next();
    show(first, second);
}
```

```console
error[E0501]: `rows` is changed while a reference to it is still in use
 --> exemplo.grz:5:26
  |
5 |     const u8[]? second = rows.next();
  |                          ^^^^ `rows` is changed here
  note: `first` may be a reference to `rows` since line 4
  note: `first` is used again on line 6
```

Só que os pedaços de `Chunks` não moram no iterador. Eles são partes de `data`, e os dois poderiam existir juntos sem perigo. A regra padrão foi cautelosa demais, e a saída é a que você conhece, o `from`. Aqui ele nomeia um campo do parâmetro:

```c,grizzly
    const u8[]? next(ref Self it) from(it.rest) {
```

`from(it.rest)` declara que o resultado vem do lugar para onde `it.rest` aponta, e não do iterador. O compilador confere o corpo, como sempre. Com isso o trecho acima compila: `first` e `second` dependem de `data`, e `rows` pode ser alterada à vontade.

| O iterador | O que escrever | O item vale até |
| --- | --- | --- |
| Entrega valores | Nada | Quando você quiser |
| Entrega janelas para um buffer próprio | Nada | A chamada seguinte de `next` |
| Entrega partes de algo que ele só referencia | `from(it.campo)` | O fim desse algo |

Quem vem do Rust talvez reconheça na segunda linha os iteradores que emprestam, que lá pedem recursos avançados da linguagem. Aqui são o caso padrão.

### `rev`

O `rev` do Capítulo 4 continua onde estava. `for (i in rev 0..n)` vale para faixas, que têm um fim conhecido de onde começar. Um iterador qualquer só sabe andar para a frente, e não aceita `rev`.

## Quanto custa

Um iterador é uma struct, e os métodos prontos são moldes. Para cada cadeia usada no programa, o compilador gera as structs e os `next` com os tipos e as closures no lugar, e o compilador C junta tudo num laço só. O C gerado para a cadeia de `filter` e `limit` acima equivale a isto:

```c
uint64_t n = 27;
uintptr_t taken = 0;
while (taken < 4) {
    if (n % 2 == 1) {
        print_u64(n);
        taken += 1;
    }
    if (n == 1) break;
    n = (n % 2 == 0) ? n / 2 : 3 * n + 1;
}
```

Não há alocação, nem tabela de funções, nem chamada indireta. É por isso que os métodos de iterador podem ser usados num microcontrolador com a mesma tranquilidade que um `for`.

## Resumo

- Uma closure com colchetes, como `[n] x => x + n`, copia o que captura e pode ser guardada num `Closure<F, N>`. Com `auto` no lugar de `N`, o compilador calcula o tamanho.
- `bool fn(u8)` é o tipo de uma função. O nome de uma função, sem parênteses, é um valor desse tipo.
- Uma closure é uma função sem nome, escrita como `b => b + 1`. Os tipos vêm do `fn` esperado no lugar.
- Uma closure captura variáveis por empréstimo, para leitura ou para escrita, e segue as regras das referências. A que captura para escrita não é copiada.
- Uma closure vive no máximo até o fim do bloco em que foi escrita. Nenhuma closure aloca memória. O que precisa durar mais vira uma struct com um método.
- `fn` como tipo de parâmetro dá uma versão e um salto indireto. `F: bool fn(u8)` dá uma versão por closure e nenhum salto.
- Um iterador é um tipo que satisfaz `Iterator<T>`, com um método `next`. O `for` percorre faixas, slices e iteradores.
- Uma interface pode trazer métodos prontos. Os de `Iterator` se encadeiam, são preguiçosos e não criam coleções intermediárias.
- `s.runes()` percorre as letras de um texto. Cada uma é uma `rune`, e `t.push(r)` a acrescenta a um `Text`. `s.words()`, `s.split(sep)` e `s.lines()` percorrem pedaços maiores, sem copiar.
- `r.is_letter()` e as parecidas dizem o que uma letra é, em qualquer idioma. Com `_ascii` no nome, só olham o ASCII e não têm tabela.
- Um item que é referência vale até o `next` seguinte, a menos que `from(it.campo)` diga que ele vem de outro lugar.

Até aqui, toda estrutura de dados do livro era uma fila ou uma tabela: valores lado a lado. No Capítulo 23 você vai escrever o `task-graph`, uma lista de tarefas em que uma depende da outra, e descobrir que valores que apontam uns para os outros pedem uma ideia nova.
