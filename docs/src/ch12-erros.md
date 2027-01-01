# Tratando erros

> **Onde estamos** · [Parte II: Memória e tipos](parte-2.md) · Capítulo 12 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 11](ch11-config-reader.md) um número digitado errado virou um erro devolvido, e uma conta que não coube virou um trap.
>
> **Você precisa de:** os enums, o `switch` e os opcionais do [Capítulo 10](ch10-enums.md).
>
> **Neste capítulo.** Quando devolver um erro e quando parar num trap, o `try`, o `defer`, os contratos e a lista dos lugares em que um programa ainda pode parar.
>
> **Depois.** O [Capítulo 13](ch13-modulos-pratica.md) volta ao aparelho e o divide em módulos. O [Capítulo 26](ch26-concorrencia.md) mostra o que acontece com um trap numa tarefa.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Um *pool* é um conjunto de valores do mesmo tipo em que cada um tem um lugar que não muda, e um *handle* é o que o pool entrega para chegar a um deles. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte II](parte-2.md).

No Capítulo 11 o `config-reader` encontrou duas falhas de natureza diferente. Um número digitado errado virou um erro devolvido, e o programa seguiu. Uma conta que estourou virou um trap, e o programa parou. Este capítulo explica as duas ferramentas, quando usar cada uma, e por que Grizzly não tem exceções.

## Dois tipos de falha

Toda falha de um programa cai em um de dois grupos.

| | Falha esperada | Defeito do programa |
| --- | --- | --- |
| Exemplo | Texto digitado errado, arquivo que não existe, fila cheia | Posição fora do array, conta que não cabe, estado que não deveria existir |
| Quem causou | O mundo de fora | Quem escreveu o programa |
| O que fazer | Tratar e seguir em frente | Parar e consertar o código |
| Ferramenta | Um valor de erro, `T!E` | Um trap |

A pergunta que separa os dois é: um programa correto pode passar por isso? Um programa correto pode receber um texto inválido, e portanto precisa de um plano para ele. Um programa correto nunca lê a posição 9 de um array de 8, e se isso aconteceu, o programa não está correto. Não há plano razoável além de parar antes de fazer estrago.

Em C, as duas situações usam o mesmo mecanismo frágil. A falha esperada é um código de retorno, que pode ser ignorado. O defeito é um comportamento indefinido, que pode passar despercebido. Grizzly dá a cada uma a sua ferramenta, e nenhuma das duas pode ser ignorada por distração.

## Traps

Um **trap** interrompe o programa no ponto em que um defeito foi detectado. Você já viu vários:

| Trap | Quando acontece |
| --- | --- |
| `overflow` | Uma conta cujo resultado não cabe no tipo, fora de `wrap`, `sat` e `checked` |
| `bounds` | Uma posição fora de um array ou slice |
| `convert` | Uma conversão `T(x)` cujo valor não cabe em `T` |
| `div` | Uma divisão inteira por zero |
| `shift` | Um deslocamento de bits maior ou igual ao tamanho do tipo |
| `handle` | Usar o handle de um valor que já saiu de um pool, como você verá no Capítulo 23 |
| `empty` | Usar um lugar de onde o valor foi retirado, como você verá no Capítulo 24 |
| `stack` | Uma tarefa que precisou de mais pilha do que tem, como você verá no Capítulo 26 |
| `deadlock` | Tarefas que esperam umas pelas outras e nunca vão acordar, como você verá no Capítulo 26 |
| `poisoned` | Pegar uma trava que ficou marcada pela falha de outra tarefa, como você verá no Capítulo 26 |
| `contract` | Uma chamada que não cumpre o que a função exige, como você verá em "Contratos" |
| `panic` | Um pedido do próprio programa, como você verá a seguir |

Num computador, o trap escreve uma linha na saída de erros, com o tipo, o arquivo e a linha, e encerra o programa com o código de saída 101:

```console
trap: bounds at ring-buffer.grz:14
```

O valor de um trap está no que ele evita. O programa não continua rodando com um dado corrompido, e a mensagem aponta o lugar do defeito, e não o lugar em que as consequências apareceram, que em C costuma ser bem longe.

Um trap não é um erro para ser tratado. Não existe uma forma de "capturar" um trap e continuar, e isso é de propósito: depois de um defeito, o programa não sabe mais em que estado está.

### `panic`

Há defeitos que só o programa sabe reconhecer. Para eles existe `panic`, que provoca um trap com uma mensagem sua:

```c,grizzly
u8 digit_value(u8 ch) {
    if (ch < '0' || ch > '9') {
        panic("digit_value: not a digit");
    }
    return ch - '0';
}
```

```console
trap: panic at exemplo.grz:3: digit_value: not a digit
```

Esta função promete funcionar para dígitos. Quem a chama com uma letra tem um defeito, e o `panic` o denuncia na hora, em vez de devolver um número sem sentido.

Use `panic` para o que nunca deveria acontecer. Se a situação pode ocorrer num programa correto, o certo é devolver um erro. Uma boa forma de decidir é perguntar quem pode consertar a falha. Se é quem usa o programa, digitando de novo ou ligando o cabo, é um erro. Se é só quem programa, é um `panic`.

### O que acontece num trap

Um trap chama uma função, o **tratador de trap**. Num computador, o tratador padrão é o que escreve a mensagem e encerra. Num microcontrolador não há tela nem sistema operacional para onde voltar, e é o programa que define o tratador:

```c,grizzly
import std.trap;

void on_trap(trap.Info info) {
    led_on();
    while (true) {
    }
}
```

O tratador é a função `on_trap` do módulo principal. O nome é uma convenção, como `main`: assim como o programa começa pela `main`, um trap chama a `on_trap`, se ela existir. Ela recebe o tipo do trap, o arquivo e a linha, e decide o que fazer: acender um LED, gravar a causa numa memória que sobrevive ao reinício, reiniciar o equipamento ou levá-lo a um estado seguro.

| Campo de `trap.Info` | O que tem |
| --- | --- |
| `info.kind` | O tipo do trap, um `trap.Kind`, com uma variante para cada trap da tabela do Apêndice C: `Overflow`, `Bounds`, `Convert` e assim por diante |
| `info.file` | O nome do arquivo |
| `info.line` | O número da linha |

A única coisa que a `on_trap` não pode fazer é retornar. Uma que pode chegar ao fim não compila, com o erro `E0206`. Ela termina num laço sem fim, como a de cima, ou chama `trap.end()`, que encerra o programa como ele se encerraria sem o tratador.

Ela também existe num computador, onde é chamada depois de a mensagem ser escrita. Serve para gravar a falha num arquivo, por exemplo:

```c,grizzly
import std.io;
import std.trap;

void on_trap(trap.Info info) {
    if (info.kind == trap.Kind.Bounds) {
        io.println("uma posição errada, na linha {info.line}");
    }
    trap.end();
}

void main() {
    u8[4] data = {};
    usize i = data.len();
    data[i] = 1;
}
```

O resto do programa está parado enquanto ela roda, e por isso ela não pode esperar por uma tarefa, um canal ou uma trava: é o erro `E0803`. Se houver um trap dentro dela, o programa termina ali. Num grupo de `task.supervised`, do Capítulo 26, a falha de uma tarefa não para o programa, e não chama a `on_trap`.

Num computador com vários processadores, uma tarefa que está rodando em outro deles para na próxima vez em que for esperar ou ceder a vez, e não no mesmo instante. E quando o trap é o fim de uma pilha, pode não haver onde a `on_trap` rodar: nesse caso o programa escreve a mensagem e termina.

Guardar o nome de cada arquivo ocupa espaço, e num microcontrolador pequeno esse espaço faz falta. Nesse caso o compilador pode trocar o arquivo e a linha por um número, e gerar à parte a tabela que traduz cada número de volta. No lugar de `info.file` e `info.line`, a `trap.Info` desse chip tem `info.number`. O Capítulo 30 mostra como.

### Onde um programa ainda pode parar

O compilador prova que muitas conferências nunca vão falhar, e as tira do programa. As que sobram são os lugares em que um trap ainda é possível. Você pode pedir a lista com `grizzly check --traps`.

O comando recebe um arquivo ou uma pasta. O programa do Capítulo 11 é um arquivo só, e para ele o comando é `grizzly check --traps config-reader.grz`. Uma pasta precisa ter um `main.grz`: o compilador começa por ele e confere também os módulos que o programa importa. Um arquivo da pasta que nenhum módulo do programa importa não faz parte dele, e fica fora da lista. De dentro da pasta, um ponto basta: `grizzly check --traps .`. No exemplo, `config-reader` é uma pasta, com o mesmo leitor dividido em mais de um arquivo, como o Capítulo 13 vai ensinar:

```console
$ grizzly check --traps config-reader
config-reader/config.grz:31   overflow   value = value * 10 + digit;
config-reader/config.grz:58   bounds     u8 ch = line[i];
config-reader/main.grz:12     panic      panic("the built-in limit is not a number");

3 places can trap, 41 were proven safe
```

Cada linha traz o arquivo, a linha, o tipo de trap e o texto daquela linha do programa. A conta final diz quantas conferências o compilador provou que nunca falham e tirou do programa.

Cada linha é uma pergunta: este caso pode acontecer? Se pode, ele merece um erro, ou um teste. Se não pode, o compilador só precisa de ajuda para enxergar, com uma faixa mais precisa ou com um dos contratos do fim deste capítulo. Num programa que não pode parar, o objetivo é uma lista vazia.

## Erros como valores

Uma falha esperada é um valor, devolvido pela função como qualquer outro. O tipo `T!E` é um `T`, quando deu certo, ou um `E`, quando não deu.

```c,grizzly
enum ConfigError {
    BadNumber,
    TooBig,
}

u32!ConfigError parse_number(str text) {
```

O tipo do erro é declarado por você, quase sempre como um `enum`, com uma variante para cada coisa que pode dar errado. As variantes podem carregar dados. A assinatura da função conta a quem chama tudo o que precisa saber: o que ela devolve e de que jeitos pode falhar.

`void!E` é o tipo de uma função que não devolve valor, mas pode falhar.

Um `T!E` não é um `T`. Para chegar ao valor é preciso decidir o que fazer com o erro, e há quatro maneiras. Três delas começam com a palavra `try`, que marca no texto todo lugar em que um erro pode aparecer.

### `try`: passar adiante

```c,grizzly
u32 baud = try parse_number(value);
```

Se deu certo, o valor segue para `baud`. Se deu erro, a função atual retorna naquele ponto, devolvendo o mesmo erro a quem a chamou. É a escolha certa quando a função não sabe o que fazer com a falha e quem a chamou talvez saiba.

Um `try` vale para a expressão inteira que vem depois dele. Em `try fs.open(path).read_line(&buffer)`, há duas chamadas que podem falhar, e um `try` só: a que falhar primeiro faz a função retornar com o erro.

O `try` só vale numa função que também devolve um erro:

**Não compila**

```c,grizzly
void main() {
    u32 baud = try parse_number("9600");
}
```

```console
error[E0605]: `try` needs a function that returns `ConfigError`, and `main` returns `void`
 --> exemplo.grz:2:16
  |
2 |     u32 baud = try parse_number("9600");
  |                ^^^ `main` has nowhere to pass the error
  help: declare `void!ConfigError main()`, or handle the error with `try ... else`
```

### `try` com `else`: um valor no lugar

```c,grizzly
u32 baud = try parse_number(value) else 9600;
```

Leia como uma frase: tente ler o número, senão use 9600. Se deu erro, o erro para ali e o valor depois do `else` é usado. O `try` sozinho passa o erro adiante, e o `try` com `else` resolve o erro no lugar.

O `else` é o mesmo dos opcionais, com uma diferença na escrita: num opcional não há erro, e por isso não há `try`. Como lá, ele também aceita um bloco, que precisa sair dali:

```c,grizzly
u32 baud = try parse_number(value) else {
    io.println("velocidade inválida");
    return;
}
```

### `is` e `switch`: examinar

Quando o erro em si interessa, os padrões `ok` e `err` dão acesso às duas possibilidades:

```c,grizzly
if (apply_line(&settings, line) is err e) {
    report(number, e);
}
```

```c,grizzly
switch (parse_number(value)) {
    case ok baud: settings.baud = baud;
    case err ConfigError.TooBig: io.println("grande demais");
    case err _: io.println("número inválido");
}
```

O segundo exemplo mostra que um padrão pode ir fundo: `err ConfigError.TooBig` só corresponde a esse erro específico.

### `try` com `else` e `panic`: isto não falha

Às vezes você sabe que a chamada não tem como falhar, embora o tipo diga que pode:

```c,grizzly
u32 limit = try parse_number("115200") else {
    panic("the built-in limit is not a number");
}
```

O texto está escrito no programa, e se ele não for um número o defeito é do programa. A combinação de `try`, `else` e `panic` diz isso com todas as letras. Ela é melhor do que inventar um valor para um caso que não existe.

## Erros de tipos diferentes

Um programa de verdade tem mais de um tipo de erro. Ler um arquivo pode falhar com um `fs.Error`, e interpretar o conteúdo, com um `ConfigError`. Uma função que faz as duas coisas precisa devolver um tipo só.

A solução é dar ao erro de fora uma variante que carrega o erro de dentro:

```c,grizzly
enum ConfigError {
    BadNumber,
    TooBig,
    File(fs.Error cause),
}

void!ConfigError load(ref Settings settings, str path) {
    fs.File file = try fs.open(path);
    // ...
}
```

`fs.open` devolve um `fs.File!fs.Error`, e `load` devolve um `ConfigError`. O `try` faz a conversão sozinho: quando o tipo de erro da função tem exatamente uma variante que carrega o erro recebido, ele embrulha um no outro. Quem recebe um `ConfigError.File(cause)` sabe que a falha foi no arquivo, e ainda tem a causa original à mão.

Quando não há uma variante assim, o `try` não compila, e você converte à mão com `try ... else` ou `switch`.

### Os erros de um arquivo

O `fs.Error` tem quatro variantes:

| Variante | Quando |
| --- | --- |
| `fs.Error.NotFound` | Não há arquivo com esse caminho |
| `fs.Error.Denied` | O sistema não permite |
| `fs.Error.NotText` | A linha lida por `fs.read_line` não é texto em UTF-8 |
| `fs.Error.Other` | Qualquer outro motivo |

### Quando a linha não é texto

Um arquivo guarda bytes, e nada obriga esses bytes a formar um texto. Ele pode ser uma imagem, ou um texto antigo gravado noutra codificação, isto é, com outra regra para transformar letras em bytes. Em UTF-8, o `ç` ocupa dois bytes, `c3 a7`. Em Latin-1, uma codificação antiga, ele é um byte só, `e7`, que sozinho não é letra nenhuma em UTF-8.

`fs.read_line` devolve um `str`, e um `str` promete que os seus bytes são sempre UTF-8 válido, como você viu no Capítulo 6. Quando os bytes da linha não cumprem essa promessa, não há `str` que possa ser devolvido. O que volta é o erro `fs.Error.NotText`:

```c,grizzly
switch (fs.read_line(&file, &buffer)) {
    case ok line: io.println("{line}");
    case err fs.Error.NotText: io.println("a linha não é texto em UTF-8");
    case err _: io.println("não consegui ler o arquivo");
}
```

O erro vale só para aquela linha. O arquivo continua aberto, e a chamada seguinte de `fs.read_line` lê a próxima linha. Se o seu programa precisa dos bytes como eles estão, leia o arquivo com `file.read`, do Capítulo 21, que não exige texto.

Uma linha comprida demais não é um erro. Se ela não cabe no `buffer`, `fs.read_line` devolve o começo e descarta o resto. O corte nunca parte uma letra ao meio: num `buffer` de 4 bytes, a linha `ação` chega como `aç`, que ocupa 3, porque o `ã` precisa de dois bytes e só sobrou um.

### Quando o nome do arquivo não é texto

O caminho dado a `fs.open` e a `fs.create` também é um `str`, e por isso é sempre UTF-8 válido. Alguns sistemas, como o Linux, aceitam arquivos com um nome que não é. Essas duas funções não conseguem abrir um arquivo assim, porque não há `str` que escreva o nome dele. A regra é a mesma em todos os sistemas.

## Erros que chegam à `main`

A `main` também pode devolver um erro:

```c,grizzly
void!ConfigError main() {
    Settings settings = {};
    try load(&settings, "serial.conf");
    // ...
}
```

Se o erro chegar até o fim, o programa o escreve na saída de erros e termina com o código de saída 1:

```console
error: ConfigError.File(fs.Error.NotFound)
  at config.grz:52 in load
  at main.grz:9 in main
```

As linhas depois da primeira são o caminho do erro: cada `try` por onde ele passou, do lugar em que nasceu até a `main`. O caminho é registrado na compilação de desenvolvimento e não custa nada na otimizada, que escreve só a primeira linha.

É suficiente para programas pequenos e ferramentas. Num programa feito para outras pessoas, trate o erro na `main` e escreva uma mensagem que elas entendam.

## Limpeza garantida com `defer`

Um `try` pode sair da função em qualquer linha. O que acontece com o que a função tinha começado?

Para os valores que têm dono, nada de especial. Como você viu no Capítulo 6, um valor acaba quando o dono acaba, por qualquer caminho. O arquivo aberto em `load` é fechado tanto no fim normal da função quanto numa saída antecipada por `try`.

Mas nem toda providência é um valor com dono. Às vezes é preciso desligar o que foi ligado, ou retirar uma marca. Para isso existe `defer`, que quer dizer _adiar_. O comando escrito depois dele não roda na hora: ele fica guardado, e roda quando o bloco acaba.

```c,grizzly
import std.io;

void main() {
    io.println("abre a porta");
    defer io.println("fecha a porta");

    io.println("pega a caixa");
}
```

```console
$ grizzly run exemplo.grz
abre a porta
pega a caixa
fecha a porta
```

O `defer` é escrito logo depois daquilo que ele vai desfazer. As duas metades ficam juntas, e quem lê não precisa procurar a segunda no fim da função.

A vantagem aparece quando a função tem mais de uma saída:

```c,grizzly
void!ConfigError update(ref Wave wave, str line) {
    wave.busy = true;
    defer wave.busy = false;

    Command cmd = try parse_command(line);
    try wave.apply(cmd);
}
```

Esta função pode acabar de três jeitos: o primeiro `try` sai com um erro, o segundo sai com um erro, ou tudo dá certo e ela chega ao fim. Nos três, `wave.busy` volta a ser `false`. Sem o `defer`, essa linha teria de ser repetida em cada saída, e a que fosse esquecida deixaria a lâmpada ocupada para sempre.

### As regras do `defer`

- **Ele vale para o bloco em que foi escrito, e não para a função.** Dentro de um `for`, o comando roda no fim de cada volta, mesmo que ela acabe com `continue` ou `break`.
- **Ele só conta se o programa passou por ele.** Se a função retorna antes da linha do `defer`, não há nada agendado, e nada roda.
- **O último agendado é o primeiro a rodar.** Se você ligou a bomba e depois abriu a válvula, a válvula é fechada antes de a bomba ser desligada.
- **O comando inteiro fica para o fim.** Em `defer show(x);`, a função recebe o valor que `x` tiver no fim do bloco, e não o que tinha na linha do `defer`.
- **O valor de um `return` é calculado antes.** Em `return wave.count;`, um `defer` que muda `wave.count` não muda o que a função devolve.
- **Ele não pode sair do bloco.** Um `return`, um `try` que passa o erro adiante ou um `break` do laço de fora não compilam dentro de um `defer`.

Um trap não executa os `defer`: depois de um defeito, o programa para onde está. A exceção são as tarefas dos grupos supervisionados, do Capítulo 26.

## Contratos

Muitas funções só fazem sentido para parte dos valores que o tipo aceita. Uma porcentagem é um `u8`, mas 150 não é uma porcentagem. Em C essa regra mora num comentário, e quem chama pode nunca lê-lo.

Um **contrato** escreve a regra na assinatura, com a palavra `where`:

```c,grizzly
u8 double(u8 percent) where percent <= 100 {
    return percent * 2;
}
```

O contrato vale nas duas direções.

**Quem chama precisa cumpri-lo.** Quando o compilador conhece o valor, ele confere na compilação:

**Não compila**

```c,grizzly
void main() {
    u8 result = double(150);
}

u8 double(u8 percent) where percent <= 100 {
    return percent * 2;
}
```

```console
error[E0214]: `double` requires `percent <= 100`, and this is 150
 --> exemplo.grz:2:24
  |
2 |     u8 result = double(150);
  |                        ^^^ does not meet the contract
  note: the contract is declared at exemplo.grz:1
```

Quando o valor só é conhecido com o programa rodando, a conferência é feita na entrada da função. Se falhar, é um trap `contract`, e a mensagem aponta para a linha da chamada, que é onde está o defeito.

**Quem escreve a função pode contar com ele.** Dentro de `double`, o compilador sabe que `percent` vai até 100. A conta `percent * 2` vai até 200, cabe num `u8`, e a conferência de overflow some. Um contrato costuma tirar mais conferências do que põe.

A condição pode usar os parâmetros, constantes e funções que poderiam rodar na compilação, as do Capítulo 32. Várias condições são ligadas com `&&`.

Um contrato não substitui um erro. Ele é para o que só acontece se o programa estiver errado. Um valor digitado por uma pessoa ou lido de um arquivo pode estar fora da faixa sem que haja defeito nenhum, e para isso existe o `T!E`.

### Tipos com faixa

Quando a mesma regra acompanha um valor por todo o programa, ela pode fazer parte do tipo:

```c,grizzly
type Percent = u8 in 0..101;
type Hour = u8 in 0..24;
```

Um `Percent` é um `u8` que só guarda de 0 a 100. A regra é conferida uma vez, quando o valor nasce, e depois disso todo `Percent` do programa está na faixa.

**Não compila**

```c,grizzly
void main() {
    Percent done = 150;
}

type Percent = u8 in 0..101;
```

```console
error[E0214]: 150 is outside `Percent`, which holds 0 to 100
 --> exemplo.grz:2:20
  |
2 |     Percent done = 150;
  |                    ^^^ does not fit
```

| Operação | O que acontece |
| --- | --- |
| `Percent done = 50;` | Conferido na compilação |
| `Percent(x)` | Converte conferindo, como `u8(x)`. Fora da faixa, é um trap `convert` |
| `Percent.sat(x)` | Converte parando no limite da faixa |
| `u8 n = done;` | Aceito sem conversão, porque todo `Percent` cabe num `u8` |
| `done + 1` | A conta é feita em `u8`, e o resultado é um `u8` |

Com o tipo, a função do começo da seção dispensa o contrato, porque a assinatura já diz tudo:

```c,grizzly
u8 double(Percent percent) {
    return percent * 2;
}
```

As faixas rendem mais nas posições. Uma posição de um tipo com a faixa do array nunca está fora dele, e a conferência de `bounds` deixa de existir:

```c,grizzly
type Slot = usize in 0..8;

u32 read(const ref u32[8] table, Slot slot) {
    return table[slot];
}
```

Um tipo cuja faixa não inclui o zero não tem valor zero, e segue a regra do Capítulo 8: precisa sempre receber um valor, e as chaves vazias são recusadas.

O mesmo vale para um enum cuja primeira variante carrega um tipo assim, porque as chaves vazias dariam a ele essa variante, com um zero dentro. Ponha primeiro uma variante sem dados, e o enum volta a ter valor zero.

## Opcional, erro ou trap?

| Situação | Ferramenta | Exemplo |
| --- | --- | --- |
| Pode não haver valor, e não há o que explicar | `T?` | Retirar de uma fila vazia |
| Pode falhar, e o motivo importa | `T!E` | Ler uma configuração |
| Só acontece se o programa estiver errado | Trap | Posição fora do array |
| Quem chama é que estaria errado | Contrato, com `where` | Uma porcentagem acima de 100 |

Passar de uma para outra é simples. Um opcional vira erro com `else`, como você fez com `checked` no Capítulo 11:

```c,grizzly
value = checked(value * 10 + digit) else {
    return ConfigError.TooBig;
}
```

E qualquer uma vira trap com `else` e `panic`, quando a falha não deveria ser possível.

### `checked`: a conta que pode não caber

Uma conta que não cabe no tipo gera um trap, porque quase sempre é um defeito. Quando os números vêm de fora, porém, não caber é uma falha esperada: qualquer pessoa pode digitar um número grande demais. Para esse caso existe `checked`. Ele faz a conta e devolve um opcional, com o resultado se ele coube, ou `none` se não coube:

```c,grizzly
import std.io;

void main() {
    add(100, 50);
    add(250, 10);
}

void add(u8 level, u8 step) {
    if (checked(level + step) is some total) {
        io.println("{level} + {step} = {total}");
    } else {
        io.println("{level} + {step} não cabe num u8");
    }
}
```

```console
$ grizzly run exemplo.grz
100 + 50 = 150
250 + 10 não cabe num u8
```

Com ele, são quatro as formas de escrever a mesma conta. A diferença está só no que acontece quando o resultado não cabe:

| Conta | Com 250 e 10, num `u8` | Use quando |
| --- | --- | --- |
| `level + step` | Trap `overflow` | Não caber seria um defeito do programa |
| `wrap(level + step)` | 4 | Dar a volta faz parte da conta |
| `sat(level + step)` | 255 | Parar no limite resolve |
| `checked(level + step)` | `none` | Não caber pode acontecer, e o programa precisa decidir o que fazer |

O resultado de `checked` é um `u8?`, e não um `u8`. O compilador não deixa usá-lo sem tratar o `none`. Você pode examiná-lo com `is some`, como no exemplo, dar um valor com `else`, ou devolver um erro, como `parse_number` faz com `TooBig`.

Três detalhes ajudam a usá-lo bem:

- **Cada passo da conta é conferido, e não só o final.** Em `checked(a + b - c)`, se `a + b` não couber, o resultado é `none`, mesmo que a subtração trouxesse o valor de volta para a faixa.
- **Ele também serve para conversões.** `checked(u8(n))` é `none` quando `n` não cabe num `u8`.
- **Ele só cuida do que está escrito dentro dos parênteses, e só do que não cabe.** Uma divisão por zero ou uma posição fora do array continua sendo um trap. Uma conta feita dentro de uma função também: `checked(sum(a, b))` não protege a soma que `sum` faz por dentro.

## Por que não exceções

Muitas linguagens tratam erros com exceções: a função que falha "lança" um objeto, e a execução salta para o primeiro trecho, em qualquer nível acima, que se declarou disposto a recebê-lo. Grizzly não tem esse mecanismo, por três motivos.

- **O caminho do erro fica invisível.** Numa linguagem com exceções, qualquer chamada pode sair da função, e nada no texto avisa. Aqui, toda saída antecipada está marcada com `try` ou `return`.
- **A assinatura não conta a verdade.** Uma função que lança exceções não diz quais. `u32!ConfigError` diz.
- **O custo.** Exceções exigem tabelas e código de apoio para desfazer as chamadas, que ocupam espaço e tornam o tempo de execução difícil de prever. Num microcontrolador isso costuma ser proibitivo.

No C gerado, um `T!E` é uma struct pequena, com uma etiqueta e o valor ou o erro, devolvida como qualquer struct. Um `try` é um `if` seguido de `return`. É o código que um programador cuidadoso de C escreveria à mão, com a diferença de que aqui ele não pode esquecer nenhum.

## Resumo

- Uma falha esperada é um valor de erro. Um defeito do programa é um trap.
- Um trap para o programa no ponto do defeito, informa o tipo e o lugar, e não pode ser capturado. O tratador de trap é uma função que o programa pode definir.
- `panic` provoca um trap para um defeito que só o programa sabe reconhecer.
- `T!E` é um valor ou um erro. O tipo do erro é declarado por você.
- Sai-se de um `T!E` com `try`, que passa o erro adiante, com `try ... else`, que o resolve no lugar, ou examinando com `is` e `switch`.
- `try` converte o erro quando o tipo de fora tem uma variante que carrega o de dentro.
- `defer` agenda um comando para o fim do bloco, por qualquer saída.
- `checked(conta)` devolve um opcional, que é `none` quando o resultado não cabe no tipo.
- Um contrato, com `where`, escreve na assinatura o que a função exige de quem chama. Um tipo com faixa, como `type Percent = u8 in 0..101;`, leva a regra junto com o valor.
- `grizzly check --traps` lista os lugares em que o programa ainda pode parar.
- Não há exceções. Toda saída de uma função aparece escrita.

Os programas das últimas práticas cresceram. O `config-reader` já mistura, num arquivo só, a leitura de números, os erros, a configuração e a conversa com a pessoa. No Capítulo 13 você vai retomar o `command-parser` e dividi-lo em módulos.
