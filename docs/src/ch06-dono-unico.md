# Entendendo o dono único

> **Onde estamos** · [Parte II: Memória e tipos](parte-2.md) · Capítulo 6 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 5](ch05-palavras.md) o compilador recusou um programa em que a variável `last` apontava para um texto que ia ser reescrito.
>
> **Você precisa de:** as variáveis, os arrays e as funções do [Capítulo 4](ch04-conceitos-comuns.md).
>
> **Neste capítulo.** O dono único, a cópia e o move, os empréstimos com `ref` e `const ref`, os slices e as referências. É o capítulo mais importante do livro, e tudo o que vem depois se apoia nele.
>
> **Depois.** O [Capítulo 7](ch07-ring-buffer.md) usa `ref` e `const ref` para trabalhar com uma struct, e o [Capítulo 25](ch25-sensor-pipeline.md) mostra as mesmas regras entre tarefas.
>
> **Termos.** Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Uma *fila circular* guarda um número fixo de valores e os devolve na ordem em que chegaram. Um *generic* é um tipo ou uma função escritos uma vez para muitos tipos. Um *ponteiro* é um valor que guarda um endereço de memória. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte II](parte-2.md).

No Capítulo 5 o compilador recusou um programa que parecia correto. A variável `last` apontava para dentro do `buffer`, o `buffer` ia ser reescrito, e o compilador percebeu antes de você. Este capítulo explica como ele sabe.

A resposta é a ideia mais importante de Grizzly, e a que mais o separa do C. Ela cabe em três regras:

1. Todo valor tem um único **dono**.
2. Quando o dono deixa de existir, o valor deixa de existir junto.
3. Quem não é dono pode **pegar emprestado**: vários ao mesmo tempo para ler, ou um só para escrever.

Tudo é verificado na compilação. Nenhuma dessas regras custa uma instrução sequer quando o programa roda.

## O problema que as regras resolvem

Um programa em C lida com a memória por meio de ponteiros, que são endereços. Um ponteiro não sabe se o lugar para onde aponta ainda existe, se mudou de conteúdo ou se outra parte do programa está mexendo ali. Cabe a quem programa lembrar. Quando a pessoa esquece, surgem três defeitos famosos:

- usar um dado depois que ele foi liberado;
- liberar o mesmo dado duas vezes;
- guardar um ponteiro para um dado que foi trocado por outro, como o `last` do Capítulo 5.

O que os torna perigosos é o silêncio. O programa compila, costuma passar nos testes e falha meses depois, longe da linha que tem o erro. A maior parte das falhas de segurança graves em sistemas escritos em C vem daí.

Outras linguagens resolvem isso com um coletor de lixo, um programa auxiliar que roda junto com o seu e cuida da memória. Funciona, mas custa tempo e memória, e não cabe num microcontrolador. Grizzly resolve com as três regras acima, conferidas pelo compilador.

## Dono

O **dono** de um valor é a variável que o guarda.

```c,grizzly
void main() {
    u8[256] buffer = {};
    usize lines = 0;
}
```

Aqui `buffer` é a dona de 256 bytes e `lines` é a dona de um número. Pela segunda regra, os dois valores existem enquanto as variáveis existem, e uma variável existe até o fim do bloco em que foi declarada. Quando a `main` chega à chave final, `buffer` e `lines` deixam de existir, e a memória que ocupavam volta a ficar livre.

Você não escreveu nada para reservar essa memória nem para devolvê-la. O escopo que você conheceu no Capítulo 4 é a regra inteira.

## Copiar e mover

O que acontece quando um valor passa de uma variável para outra? Depende do tipo de valor.

### Dados simples são copiados

Números, booleanos e os arrays feitos deles são **dados simples**: o valor é só o conjunto dos seus bytes. Atribuir um dado simples faz uma cópia, e as duas variáveis seguem independentes, cada uma dona da sua.

```c,grizzly
u8[4] a = { 1, 2, 3, 4 };
u8[4] b = a;
b[0] = 9;
io.println("{} {}", a[0], b[0]);
```

Este trecho escreve `1 9`. É também o que acontece quando você passa um valor a uma função: o parâmetro é uma variável nova, dona de uma cópia.

### Recursos são movidos

Nem todo valor é só um conjunto de bytes. Um arquivo aberto, por exemplo, representa algo fora do programa: o sistema operacional está mantendo aquele arquivo aberto para você, e alguém tem que fechá-lo, exatamente uma vez. Um valor assim é um **recurso**.

Copiar um recurso não faz sentido. Se houvesse duas cópias de um arquivo aberto, qual delas o fecharia? As duas, e o arquivo seria fechado duas vezes? Nenhuma, e ele ficaria aberto para sempre?

Por isso um recurso não é copiado: ele é **movido**. Quando você o atribui a outra variável ou o passa a uma função, a posse muda de mãos, e a variável antiga deixa de valer.

O tipo `fs.File`, da biblioteca padrão, é um arquivo aberto. Veja o que acontece com ele:

**Não compila**

```c,grizzly
import std.fs;

void finish(fs.File file) {
    fs.write(&file, "fim\n");
}

void report(fs.File log) {
    fs.write(&log, "início\n");
    finish(log);
    fs.write(&log, "depois\n");
}
```

```console
error[E0503]: `log` was moved and can no longer be used
 --> exemplo.grz:10:15
   |
10 |     fs.write(&log, "depois\n");
   |               ^^^ used here, after the move
  note: `log` was moved into `finish` on line 9
```

Acompanhe o arquivo:

1. A função `report` recebe o arquivo no parâmetro `log`, que é o dono.
2. `finish(log)` entrega o arquivo à função `finish`. O dono agora é o parâmetro `file`.
3. Quando `finish` termina, `file` deixa de existir. Pela segunda regra, o arquivo acaba junto: ele é fechado ali, automaticamente.
4. De volta a `report`, o segundo `fs.write` tenta escrever num arquivo que já foi fechado.

Em C, o passo 4 escreveria num arquivo fechado, com resultado imprevisível. Em Grizzly ele não compila.

Repare em como os três defeitos da lista somem de uma vez. O arquivo é fechado, porque o dono sempre acaba. É fechado uma única vez, porque só há um dono. E não é usado depois de fechado, porque a variável antiga deixou de valer.

Uma variável que foi movida pode receber um valor novo, e a partir daí volta a valer.

### Como saber qual é qual

A regra é simples. Um tipo é copiado quando é feito só de dados simples. Um tipo é movido quando precisa de alguma limpeza no fim da vida, como fechar um arquivo ou devolver memória, ou quando contém um valor assim.

Você vai criar os seus próprios tipos no Capítulo 8, e tipos que fazem limpeza no Capítulo 24. Até lá, os únicos valores movidos que você vai encontrar vêm da biblioteca padrão, e a documentação de cada um avisa.

## Emprestar

Se toda chamada de função copiasse ou movesse, programar seria penoso. Copiar um texto grande só para contar palavras é desperdício, e mover um arquivo para uma função que só vai escrever uma linha obrigaria a função a devolvê-lo depois.

Na maior parte do tempo, uma função não quer ser dona de nada. Ela quer usar o valor por um instante e sair. Isso é um **empréstimo**: o dono continua sendo o dono, e a função recebe acesso ao valor enquanto roda.

Há dois tipos de empréstimo. O primeiro você já usou no Capítulo 5.

### `ref`: emprestar para alterar

```c,grizzly
void tally(ref usize lines, ref usize words, str line) {
```

A palavra `ref` antes de um parâmetro quer dizer que ele não é uma variável nova. É a variável de quem chamou, emprestada à função. Como qualquer variável, ela pode ser lida e alterada, e o que a função escrever fica lá quando ela terminar.

Na chamada, um empréstimo assim é marcado com `&`: `tally(&lines, &words, line)`. Como você viu no Capítulo 5, a marca é obrigatória quando a função escreve e proibida quando ela só lê. Quem lê uma chamada sabe o que pode mudar sem abrir a função chamada.

### `const ref`: emprestar para ler

No Capítulo 4 você viu que `const` na frente de uma variável impede que ela mude. Na frente de um `ref`, a palavra faz o mesmo:

```c,grizzly
u32 highest(const ref u32[1000] samples) {
```

Um parâmetro `const ref` é um empréstimo só de leitura. A função enxerga o array de quem chamou, sem copiar os seus 4000 bytes, e não pode alterá-lo.

**Não compila**

```c,grizzly
void erase(const ref u8[16] text) {
    text[0] = 0;
}
```

```console
error[E0505]: cannot change `text`, which is a `const ref`
 --> exemplo.grz:2:5
  |
2 |     text[0] = 0;
  |     ^^^^ `text` can only be read
  help: declare the parameter as `ref` to change it
```

Na chamada, um empréstimo de leitura não leva marca nenhuma: `highest(samples)`.

As duas formas são a mesma palavra, com e sem `const`. É a regra das variáveis, aplicada aos parâmetros.

Um texto ou um slice não precisa de `const ref`. Como você vai ver adiante neste capítulo, um `str` já é uma forma de olhar para um dado alheio, e é por isso que `count_words(str text)` recebe o texto sem cópia e sem palavra nenhuma.

### As três formas de passar um valor

| Na função | Na chamada | O que a função recebe | O que ela pode fazer |
| --- | --- | --- | --- |
| `u32 n` | `f(x)` | Uma cópia, ou a posse se o valor for um recurso | O que quiser: o valor é dela |
| `const ref u32 n` | `f(x)` | O valor de quem chamou, para ler | Só ler |
| `ref u32 n` | `f(&x)` | O valor de quem chamou, para ler e escrever | Ler e alterar |

Para números pequenos, passar por valor e passar com `const ref` dão no mesmo, e o costume é passar por valor. O `const ref` importa para o que é grande, como um array inteiro, e para o que não pode ser copiado, como um arquivo.

### Vários leitores ou um escritor

A terceira regra do começo do capítulo tem uma condição: vários podem ler ao mesmo tempo, mas quem escreve precisa estar sozinho. Enquanto um valor está emprestado para escrita, ninguém mais pode lê-lo nem escrevê-lo.

A função `keep` do Capítulo 5 copiava um texto para um espaço:

```c,grizzly
usize keep(ref u8[] space, str word) {
```

Tente usá-la para copiar um array para dentro dele mesmo:

**Não compila**

```c,grizzly
last_len = keep(&last, last[0..last_len]);
```

```console
error[E0501]: `last` is changed while a reference to it is still in use
 --> exemplo.grz:1:24
  |
1 | last_len = keep(&last, last[0..last_len]);
  |                        ^^^^^^^^^^^^^^^^^ a reference to `last` for reading
  note: `&last`, in the same call, lends `last` for writing
```

O primeiro argumento empresta `last` para escrita. O segundo empresta um pedaço do mesmo `last` para leitura, ao mesmo tempo. A função leria os bytes enquanto os sobrescreve.

Essa condição protege você de um defeito e, de quebra, deixa o programa mais rápido. Como o compilador sabe que um `ref` nunca se sobrepõe a outro parâmetro, ele informa isso ao compilador C, que pode organizar as instruções de formas que não seriam seguras de outro modo. Em C, essa garantia teria que ser prometida à mão, função por função, e sem ninguém para conferir.

## Slices

Você vem usando dois tipos sem uma apresentação formal: `str` e `u8[]`. Os dois são **slices**.

Um slice é um pedaço de um array que pertence a outro. Ele não guarda os elementos. Guarda duas informações: onde o pedaço começa e quantos elementos tem.

```c,grizzly
u32[5] primes = { 2, 3, 5, 7, 11 };
const u32[] middle = primes[1..4];
```

O tipo `u32[]`, com colchetes vazios, é um slice de `u32`, e o `const` diz que este só serve para ler. Aqui `middle` enxerga os elementos 3, 5 e 7, que continuam morando em `primes`. A faixa segue a regra de sempre: começa em 1 e termina antes de 4.

Um slice se usa como um array. Tem `.len()`, e cada elemento é alcançado com colchetes:

```c,grizzly
io.println("{}", middle.len());
io.println("{}", middle[0]);
```

Este trecho escreve 3 e depois 3: o tamanho do slice, e o primeiro elemento dele, que é o segundo de `primes`.

Para percorrer os elementos sem lidar com posições, o `for` aceita um slice ou um array no lugar da faixa:

```c,grizzly
for (p in primes) {
    io.println("{p}");
}
```

As posições de um slice são conferidas como as de um array. Uma faixa que passa do fim, como `primes[3..9]`, é um erro de compilação quando o compilador conhece os números, e um trap quando só os conhece ao rodar.

Uma posição, como em `primes[i]`, pode ser de qualquer tipo inteiro. As duas pontas de uma faixa são `usize`: com um `i` do tipo `i32`, escreva `primes[usize(i)..4]`.

Uma função que recebe um slice aceita um array inteiro, um pedaço de array ou outro slice. Foi por isso que `keep(&last, line)` funcionou com um `u8[64]`: o array virou um slice que cobre todos os seus elementos.

Um slice também serve para alterar os elementos, e aqui valem as regras que você já conhece. Um `const u32[]` só permite ler. Um `u32[]`, sem o `const`, permite também alterar, e é criado com `&`, a marca de quem entrega permissão de escrita: depois de `u32[] part = &primes[1..4];` e `part[0] = 13;`, o segundo elemento de `primes` é 13.

Num parâmetro, o slice segue a regra de todos os outros tipos. A função que só lê recebe `const u32[]`. A que altera recebe `ref u32[]`, com o `&` na chamada. Um parâmetro escrito só como `u32[]` não compila: o compilador pede que você escolha uma das duas formas.

Fora dos parâmetros, `const u32[]` é um tipo como outro qualquer. Ele pode ser o tipo de um campo, o argumento de um generic e o resultado de uma função, que devolve então um pedaço do que recebeu:

```c,grizzly
const u32[] tail(const u32[] values) {
    return values[1..values.len()];
}

void main() {
    u32[5] primes = { 2, 3, 5, 7, 11 };
    const u32[] rest = tail(primes);
    io.println("{}", rest.len());
}
```

O resultado aponta para `primes`, e por isso `primes` não pode ser alterado enquanto `rest` for usado. É a mesma regra de toda referência, e o Capítulo 18 mostra como uma função diz de qual parâmetro vem o slice que ela devolve.

### `str`

O tipo `str` é um slice de bytes só para leitura, com uma promessa a mais: os bytes sempre formam texto em UTF-8. Toda função que recebe um `str` pode contar com isso, sem conferir de novo.

Em UTF-8, uma letra ocupa de um a quatro bytes. As letras sem acento ocupam um, `ç` e `ã` ocupam dois, e uma letra do japonês ocupa três. `"ação"` tem quatro letras e seis bytes:

```text
posição    0    1    2    3    4    5
byte      61   c3   a7   c3   a3   6f
letra     a    ç---------ã---------o
```

O tamanho, as posições e o `for` de um `str` contam bytes, como em qualquer slice: `"ação".len()` é 6. Para andar de letra em letra existe `s.runes()`, que o Capítulo 22 mostra. Um pedaço de um `str` também é um `str`, e por isso não pode começar nem terminar no meio de uma letra. Quando o compilador conhece o texto e as posições, um corte assim não compila:

**Não compila**

```c,grizzly
import std.io;

void main() {
    str word = "ação";
    io.println("{}", word[0..2]);
}
```

```console
error[E0402]: position 2 is in the middle of a letter
 --> exemplo.grz:5:30
  |
5 |     io.println("{}", word[0..2]);
  |                              ^ `ç` takes bytes 1 to 2
  help: cut at 1, before the letter, or at 3, after it
```

Quando as posições só são conhecidas com o programa rodando, o mesmo corte é o trap `utf8`. A conferência olha um byte em cada ponta, e não o texto todo. Cortar numa posição que você encontrou procurando um espaço, uma vírgula ou um `=` está sempre certo, porque nenhum byte de uma letra acentuada é igual a uma letra sem acento. O Capítulo 16 traz funções prontas para essa busca.

Todo `str` é aceito onde se espera um `const u8[]`: texto também são bytes. O contrário não vale, porque bytes podem ser qualquer coisa:

**Não compila**

```c,grizzly
import std.io;

void main() {
    u8[4] bytes = { 0x61, 0xc3, 0xa7, 0xc3 };
    str word = bytes[0..3];
    io.println("{word}");
}
```

```console
error[E0202]: expected `str`, found `const u8[]`: bytes may not be text
 --> exemplo.grz:5:16
  |
5 |     str word = bytes[0..3];
  |                ^^^^^^^^^^^ a `str` is always valid UTF-8
  help: check the bytes with `str.from_utf8(...)`
```

Duas funções fazem essa passagem, e nenhuma copia nada: o `str` que elas devolvem olha para os mesmos bytes.

| Função | O que devolve | Use quando |
| --- | --- | --- |
| `str.from_utf8(bytes)` | O texto, ou o erro `ParseError.Invalid` | Os bytes deveriam ser um texto inteiro, e não ser é um erro. O Capítulo 12 mostra como tratar erros |
| `str.utf8_prefix(bytes)` | O começo dos bytes que forma texto, sem nenhuma letra pela metade | Os bytes chegaram em partes, ou foram cortados por falta de espaço |

No exemplo, `str.from_utf8(bytes)` devolve o erro, porque o último byte começa uma letra que não termina, e `str.utf8_prefix(bytes)` devolve `"aç"`.

Em C, um texto é uma fila de `char` sem promessa nenhuma, e um corte errado aparece longe dali, como um símbolo estranho na tela ou um arquivo que outro programa recusa. Go se comporta como o C nesse ponto. Rust faz a mesma promessa que Grizzly, mas só descobre o corte errado com o programa rodando, mesmo quando o texto é constante.

Um texto escrito entre aspas no programa, como `"Olá, mundo!"`, é um `str` que aponta para bytes guardados dentro do próprio executável. Esses bytes existem do começo ao fim do programa e nunca mudam, e por isso um `str` desses pode ser guardado em qualquer lugar sem preocupação. Era o caso de `str last = "";` no Capítulo 5, antes de `last` passar a apontar para o `buffer`.

### Slices e C

Em C, um array passado a uma função vira um ponteiro e perde o tamanho. A função recebe um endereço e precisa que alguém lhe diga, à parte, quantos elementos há ali. Se a informação vier errada, a função lê ou escreve fora do array.

Um slice de Grizzly carrega o tamanho consigo. Não há como os dois se separarem, e toda posição pode ser conferida.

## Referências

Até aqui você viu três coisas que dão acesso a um dado sem ser donas dele: um slice, um parâmetro `const ref` e um parâmetro `ref`. Grizzly tem um nome só para as três: **referência**. No Capítulo 5 chamamos isso de janela.

É a mesma ideia que outras linguagens chamam por esse nome: o `ref` do C#, a referência do Rust ou do C++, e o papel que o ponteiro faz em C. Uma referência não guarda o dado. Guarda o endereço de onde o dado está. Um slice é uma referência a um pedaço de array, e por isso guarda também o tamanho.

Veja o que existe na memória depois destas duas linhas:

```c,grizzly
u8[8] buffer = { 'b', 'o', 'm', ' ', 'd', 'i', 'a', 0 };
const u8[] word = buffer[4..7];
```

```text
buffer   (dono)         [ b ][ o ][ m ][   ][ d ][ i ][ a ][ 0 ]
                                              ^
word     (referência)   começa aqui ----------+    tamanho: 3
```

As letras existem uma única vez, dentro de `buffer`. A variável `word` tem só duas informações, onde começar e quantos bytes olhar, e é por isso que ela é barata: criar, copiar ou passar uma referência a uma função nunca copia os dados. Depois de `const u8[] other = word;` existem duas referências para as mesmas três letras.

Isso explica também o risco. Como `word` depende de `buffer`, ela só faz sentido enquanto `buffer` existir e enquanto aquelas letras não forem trocadas por baixo dela. Em C, cuidar disso é tarefa de quem programa. Em Grizzly, é tarefa do compilador.

Para isso ele acompanha, para cada referência, de onde ela veio. Esse lugar é a **origem** da referência: a origem de `word` é `buffer`. E ele garante duas coisas.

### Uma referência não vive mais que a origem

**Não compila**

```c,grizzly
str make_greeting() {
    u8[16] local = {};
    usize n = keep(&local, "Olá");
    return str.utf8_prefix(local[0..n]);
}
```

```console
error[E0504]: the returned reference points to `local`, a variable of `make_greeting` that ends when the function returns
 --> exemplo.grz:4:12
  |
4 |     return str.utf8_prefix(local[0..n]);
  |            ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ a slice of `local`
  note: the caller would get a reference to memory that no longer exists
  help: let the caller own the space: take it as a `ref` parameter and return a slice of it
```

O problema não está na chamada a `keep`. Ela só escreve em `local`, emprestada, e depois dela `local` continua existindo, com as letras dentro. O problema está no `return`. A variável `local` é de `make_greeting`, e o espaço dela é liberado quando a função termina. O `return` não devolve as letras: devolve uma janela, que diz onde começar e quantos bytes olhar. Quem chamasse a função receberia uma janela para um espaço que já não existe. Em C esse código compila e devolve um ponteiro para lixo. Em Grizzly vale a regra do título: uma referência não vive mais que a origem.

A saída é a mesma do Capítulo 5: quem precisa do dado depois da função deve ser o dono do lugar. A função recebe o espaço emprestado e escreve nele.

```c,grizzly
str make_greeting(ref u8[] space) {
    usize n = keep(&space, "Olá");
    return str.utf8_prefix(space[0..n]);
}
```

Agora a referência devolvida aponta para `space`, que pertence a quem chamou e continua existindo depois que a função termina. Foi exatamente o desenho de `io.read_line(&buffer)`.

### Enquanto uma referência está em uso, a origem não muda por fora

Esta é a regra que barrou o `probe`. Enquanto uma referência de leitura ainda vai ser usada, a origem fica **congelada**: pode ser lida, mas não alterada. Enquanto uma referência de escrita ainda vai ser usada, a origem fica **travada**: ninguém mais toca nela.

O ponto que torna a regra confortável é o "ainda vai ser usada". O bloqueio não dura até o fim do bloco. Ele termina no último uso da referência.

Para ver isso acontecer, crie um arquivo `exemplo.grz`, separado do `probe`:

```c,grizzly
import std.io;

void main() {
    u8[256] buffer = {};
    str line = io.read_line(&buffer);
    io.println("{} bytes", line.len());
    buffer[0] = 'x';
}
```

```console
$ grizzly run exemplo.grz
ola
3 bytes
```

O programa compila. A referência `line` é usada pela última vez no `println`, e na linha seguinte o `buffer` já está livre para ser alterado. Agora troque a ordem das duas últimas linhas da `main`, para que `line` seja usada depois da mudança:

**Não compila**

```c,grizzly
import std.io;

void main() {
    u8[256] buffer = {};
    str line = io.read_line(&buffer);
    buffer[0] = 'x';
    io.println("{} bytes", line.len());
}
```

```console
$ grizzly run exemplo.grz
error[E0501]: `buffer` is changed while a reference to it is still in use
 --> exemplo.grz:6:5
  |
6 |     buffer[0] = 'x';
  |     ^^^^^^^^^ `buffer` is changed here
  note: `line` has been a reference to `buffer` since line 5
  note: `line` is used again on line 7
```

É o mesmo erro que barrou o `probe` no Capítulo 5. Volte àquela mensagem e leia de novo, agora sabendo o nome de cada parte:

```console
error[E0501]: `buffer` is changed while a reference to it is still in use
 --> probe.grz:39:33
   |
39 |         str line = io.read_line(&buffer);
   |                                 ^^^^^^^ `buffer` is changed here
  note: `last` has been a reference to `buffer` since line 46
  note: `last` is used again on line 44
```

Cada parte tem nome agora. `last` era uma referência cuja origem era o `buffer`. Ela ainda ia ser usada, e portanto o `buffer` estava congelado. A chamada `io.read_line(&buffer)` pedia um empréstimo de escrita sobre uma origem congelada.

Mover também conta como mudar. Quando um valor vai para outro dono, a variável antiga deixa de valer, e nenhuma referência a ela pode estar em uso nesse momento.

### Dentro de uma linha

A regra vale também dentro de uma linha só. As partes de uma expressão são calculadas da esquerda para a direita, e cada uma espera as outras ficarem prontas. Este programa quer ler duas linhas e escrever as duas:

**Não compila**

```c,grizzly
import std.io;

void main() {
    u8[256] buffer = {};
    io.println("{} {}", io.read_line(&buffer), io.read_line(&buffer));
}
```

```console
$ grizzly run exemplo.grz
error[E0501]: `buffer` is changed while a reference to it is still in use
 --> exemplo.grz:5:61
  |
5 |     io.println("{} {}", io.read_line(&buffer), io.read_line(&buffer));
  |                                                             ^^^^^^^ `buffer` is changed here
  note: the reference was taken before it, in the same expression
```

O primeiro texto é uma referência ao `buffer`, e ainda não foi escrito quando a segunda leitura ocupa o mesmo espaço. Em C, um programa assim escreve a mesma linha duas vezes. A saída é dar um espaço a cada texto, ou escrever o primeiro antes de ler o segundo.

### De onde vem a referência que uma função devolve

Quando uma função devolve uma referência, o compilador precisa saber qual é a origem dela sem olhar dentro da função. A regra é direta: a referência devolvida tem como origem as referências e os empréstimos que a função recebeu como parâmetros.

```c,grizzly
str first_word(str text) {
```

O resultado de `first_word(line)` é tratado como uma referência a `line`, que por sua vez é uma referência ao `buffer`. É assim que a origem atravessa as chamadas de função sem que você anote nada.

Quando a função recebe mais de um, o compilador supõe o caso mais cauteloso, em que o resultado pode vir de qualquer um deles. O Capítulo 18 mostra como dizer que ele vem de um só.

### Um valor sem nome

A origem pode ser um valor que nenhuma variável guarda, como o array que uma função acaba de devolver. O compilador guarda esse valor para você, até o fim do bloco:

```c,grizzly
import std.io;

u32[4] primes() {
    return { 2, 3, 5, 7 };
}

void main() {
    const u32[] middle = primes()[1..3];
    for (p in middle) {
        io.println("{p}");
    }
}
```

```console
$ grizzly run exemplo.grz
3
5
```

O array de `primes()` acaba com a `main`, como acabaria uma variável declarada naquela linha. Se ele fosse um recurso, seria liberado ali. A referência segue a regra de sempre e não vive mais que ele:

**Não compila**

```c,grizzly
const u32[] inner() {
    return primes()[1..3];
}
```

```console
error[E0504]: the returned value refers to a value with no name, which ends when the function returns
 --> exemplo.grz:2:12
  |
2 |     return primes()[1..3];
  |            ^^^^^^^^^^^^^^ made here, only to be lent
  note: the caller would get a reference to memory that no longer exists
  help: return the value itself, and not a reference to it
```

### Uma referência a um valor, fora dos parâmetros

Um slice pode ser devolvido por uma função e guardado numa variável. Um `const ref` e um `ref` também podem, e servem quando o que interessa é um valor só, e não um pedaço de array:

```c,grizzly
import std.io;

struct Sensor {
    u32 count;
    u32 errors;
}

ref Sensor busiest(ref Sensor[] all) {
    usize best = 0;
    for (i in 0..all.len()) {
        if (all[i].count > all[best].count) {
            best = i;
        }
    }
    return &all[best];
}

void main() {
    Sensor[3] sensors = { { .count = 4 }, { .count = 9 }, { .count = 2 } };
    ref Sensor top = busiest(&sensors);
    top.errors += 1;
    top.count = 0;
    io.println("{} {}", sensors[1].count, sensors[1].errors);
}
```

```console
$ grizzly run exemplo.grz
0 1
```

`busiest` não devolve uma cópia do sensor. Devolve o lugar onde ele está, dentro do array de quem chamou, e `top` passa a ser esse lugar. Escrever em `top.count` é escrever em `sensors[1].count`, como acontece com um parâmetro `ref`.

As regras são as que você já conhece, aplicadas a mais lugares:

1. `const ref T` e `ref T` podem ser o resultado de uma função, o tipo de uma variável local e o campo de uma struct. Num elemento de array ou numa constante, não: ali continuam valendo os slices. A struct com um campo assim guarda uma referência, como a que guarda um slice, e segue as mesmas regras. O campo precisa receber um valor quando a struct é criada: não existe referência zero.
2. A origem de uma referência devolvida segue a regra da seção anterior: são as referências e os empréstimos que a função recebeu. Devolver uma referência a uma variável da própria função é o erro `E0504`, como para um slice.
3. O `&` marca quem escreve, como nos argumentos. `return &all[best];` devolve um `ref`, e `return all[best];` devolveria um `const ref`. Uma variável `ref Sensor s = &sensors[0];` também leva o `&`, e uma `const ref Sensor s = sensors[0];` não leva. Num campo é igual: `{ .sensor = &sensors[0] }`.
4. Uma variável referência, ou um campo, aponta para um lugar só, a vida inteira. `top = other;` não faz `top` apontar para outro sensor: copia `other` para dentro do lugar, como faria com um parâmetro `ref`.
5. Enquanto a referência ainda vai ser usada, a origem fica congelada, se a referência é `const ref`, ou travada, se é `ref`. E a referência não vive mais que a origem.
6. Nada sai de dentro de uma referência. `Sensor copy = top;` copia, porque um `Sensor` é feito de dados simples. Se ele guardasse um recurso, seria o erro `E0503`, como num parâmetro.

A regra 5 é a que pede atenção. Troque a ordem das linhas da `main`, para ler o array enquanto `top` ainda vai escrever nele:

**Não compila**

```c,grizzly
import std.io;

struct Sensor {
    u32 count;
    u32 errors;
}

ref Sensor busiest(ref Sensor[] all) {
    return &all[0];
}

void main() {
    Sensor[3] sensors = { { .count = 4 }, { .count = 9 }, { .count = 2 } };
    ref Sensor top = busiest(&sensors);
    io.println("{}", sensors[0].count);
    top.count = 0;
}
```

```console
$ grizzly run exemplo.grz
error[E0501]: `sensors` is read while a reference that changes it is still in use
 --> exemplo.grz:15:22
   |
15 |     io.println("{}", sensors[0].count);
   |                      ^^^^^^^^^^^^^^^^ `sensors` is read here
  note: `top` has been a reference to `sensors` since line 14
  note: `top` is used again on line 16
```

É o mesmo erro do `probe`, pelo mesmo motivo: quem escreve fica sozinho, até o último uso. Depois da última linha que usa `top`, o array volta a ser livre.

Uma referência a um valor que pode faltar, como o resultado de uma busca, é escrita `const ref? T` ou `ref? T`. O Capítulo 10 mostra como usá-la, e o Capítulo 16 mostra a busca num `Map` que devolve uma.

## O que você ganhou

Junte as peças e veja o que deixou de ser possível num programa Grizzly:

| Defeito em C | Por que não acontece |
| --- | --- |
| Usar um dado depois de liberado | O dado acaba com o dono, e uma referência não vive mais que a origem |
| Liberar duas vezes | Só existe um dono, e um recurso é movido, nunca copiado |
| Esquecer de liberar | O dono sempre chega ao fim do seu escopo |
| Ponteiro para um dado que mudou | A origem não muda enquanto uma referência a ela está em uso |
| Ler ou escrever fora de um array | Arrays e slices carregam o tamanho, e toda posição é conferida |
| Ler e escrever o mesmo dado ao mesmo tempo | Quem escreve está sempre sozinho |

Nada disso exigiu um coletor de lixo. No C gerado, um `const ref` e um `ref`, parâmetros, resultados ou variáveis, são ponteiros comuns, e um slice é um ponteiro com um tamanho ao lado.

### O que custa e o que não custa

É justo separar as duas coisas.

As regras de dono, de empréstimo e de referência são conferidas na compilação e desaparecem. O programa que roda não tem contadores, marcas nem verificações por causa delas.

Duas conferências acontecem enquanto o programa roda: a da posição num array ou slice, e a do overflow nas contas, que você viu no Capítulo 4. Cada uma é uma comparação. O compilador as remove sempre que consegue provar que não são necessárias, e há três situações em que ele sempre consegue. A primeira é quando uma condição anterior já garantiu a faixa, como um `if (i < primes.len())`. A segunda é quando a posição passou por uma máscara, como em `data[i & 63]` num array de 64 posições. A terceira é um `for (p in primes)`, que percorre os elementos sem posição nenhuma para errar. Para o overflow, uma conta dentro de `wrap(...)` não é conferida.

Quando uma dessas conferências falha, o resultado é um trap. Um trap chama uma função do programa. Num computador, a função padrão escreve a mensagem e encerra. Num microcontrolador é você quem a define, para reiniciar o equipamento ou levá-lo a um estado seguro. O Capítulo 12 trata disso.

O custo existe, é pequeno e está à vista. Em troca, um índice errado para o programa num ponto conhecido, em vez de corromper a memória em silêncio.

Quem conhece Rust reconheceu a maior parte destas ideias, e pode ter sentido falta de uma coisa: as anotações de tempo de vida. Em Grizzly o caso comum não precisa delas, porque a origem de uma referência é deduzida da assinatura da função.

## Resumo

- Todo valor tem um único dono, que é a variável que o guarda. Quando o dono chega ao fim do escopo, o valor acaba.
- Dados simples são copiados. Recursos, como um arquivo aberto, são movidos, e a variável antiga deixa de valer.
- `ref` empresta para ler e alterar, e a chamada marca isso com `&`. `const ref` empresta só para ler.
- Vários podem ler ao mesmo tempo, mas quem escreve fica sozinho.
- Um slice é um pedaço de um array alheio, com o tamanho junto. `str` é um slice de bytes que formam texto.
- Uma referência aponta para dados de outro dono. Ela não vive mais que a origem, e a origem não muda por fora enquanto a referência ainda vai ser usada. Isso vale também dentro de uma linha só.
- Uma função pode devolver um `const ref` ou um `ref`, e uma variável pode guardar um. O `&` marca quem escreve, e a variável aponta para o mesmo lugar a vida inteira.

As regras parecem muitas na primeira leitura, e ficam naturais com o uso. Quase sempre o compilador só confirma o que você já ia fazer. Quando ele reclama, costuma estar apontando um defeito que em C você levaria uma tarde para achar.

Até agora cada dado do programa viveu numa variável solta: um `buffer` aqui, um `last` e um `last_len` ali. No Capítulo 7 você vai juntar dados que andam juntos num tipo só, construindo uma fila circular, o `ring-buffer`.
