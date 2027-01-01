# Lendo configurações

> **Onde estamos** · [Parte II: Memória e tipos](parte-2.md) · Capítulo 11 de 35 · prática
>
> **O projeto até aqui.** O aparelho entende cinco comandos ([Capítulo 9](ch09-command-parser.md)) e tem uma fila para os bytes ([Capítulo 7](ch07-ring-buffer.md)). O condutor, o programa que vai operá-lo, ainda não existe.
>
> **Neste capítulo.** Você começa o lado do condutor, com o `config-reader.grz`, que lê a configuração da porta serial e diz o que há de errado em cada linha. O programa é um estudo: o código dele não segue para os outros capítulos.
>
> **Depois.** O [Capítulo 12](ch12-erros.md) explica os erros e os traps que aparecem aqui. O condutor é escrito no [Capítulo 27](ch27-counter-server.md).
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. A *placa* é a placa de desenvolvimento em que o aparelho vai rodar. Uma *porta serial* é a ligação por onde a placa e o computador trocam um byte de cada vez. Uma *falha esperada* é causada pelo mundo de fora, como um texto digitado errado. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte II](parte-2.md).

No fim do Capítulo 10 ficou uma pergunta. Um opcional diz que um valor pode faltar, mas não diz por quê. Para um interpretador de comandos, "não entendi" bastava. Para um programa que lê um arquivo de configuração, não basta: quem errou a linha 14 quer saber o que há de errado nela.

Até aqui você trabalhou no aparelho. Esta prática começa a outra ponta do sistema, o condutor, que mais adiante se chama `ranger`. Antes de mandar o primeiro comando, ele precisa saber como falar com o aparelho: a que velocidade, com quantos bits por byte, com eco ou sem. Essas escolhas ficam num arquivo de configuração, escrito por uma pessoa.

Você vai escrever o `config-reader`, que lê linhas no formato `chave=valor` e monta com elas a configuração da porta serial que liga o condutor ao aparelho. O programa vai encontrar dois tipos de falha bem diferentes, e parte do trabalho é aprender a separá-los:

- a falha **esperada**, como um número digitado errado, que o programa precisa tratar e explicar;
- a falha que é **defeito do próprio programa**, que não deveria acontecer nunca.

O Capítulo 12 explica as duas em detalhe.

Crie o arquivo `config-reader.grz` na sua pasta de práticas.

## Um número, ou o motivo de não haver

Comece pela função que transforma texto em número. No Capítulo 9 ela devolvia um opcional. Agora ela devolve um `u32!ConfigError`: um `u32`, ou um erro do tipo `ConfigError`. O erro é um `enum` comum, que você mesmo declara:

```c,grizzly
import std.io;

void main() {
    show("115200");
    show("96oo");
    show("");
}

void show(str text) {
    switch (parse_number(text)) {
        case ok value: io.println("{text} -> {value}");
        case err _: io.println("{text} -> erro");
    }
}

u32!ConfigError parse_number(str text) {
    if (text.len() == 0) {
        return ConfigError.BadNumber;
    }
    u32 value = 0;
    for (ch in text) {
        if (ch < '0' || ch > '9') {
            return ConfigError.BadNumber;
        }
        value = value * 10 + (ch - '0');
    }
    return value;
}

enum ConfigError {
    BadNumber,
}
```

```console
$ grizzly run config-reader.grz
115200 -> 115200
96oo -> erro
 -> erro
```

O tipo `u32!ConfigError` se lê "um `u32`, ou então um `ConfigError`". A função devolve qualquer um dos dois com um `return` comum: `return value;` quando deu certo e `return ConfigError.BadNumber;` quando não deu.

Quem chama recebe um valor que precisa ser examinado antes de ser usado, como um opcional. O `switch` tem dois padrões para isso: `ok nome` corresponde ao resultado que deu certo e entrega o valor, e `err nome` corresponde ao erro e entrega o erro. Aqui o erro ainda não interessa, e o `_` o ignora.

## Uma falha de outro tipo

Teste um número grande demais. Acrescente à `main`:

```c,grizzly
    show("99999999999");
```

**Gera trap**

```console
$ grizzly run config-reader.grz
115200 -> 115200
96oo -> erro
 -> erro
trap: overflow at config-reader.grz:16
```

O programa parou com um trap na conta `value = value * 10 + (ch - '0')`, que passou do maior valor de um `u32`.

Compare as duas falhas. Em `"96oo"`, a função percebeu o problema, devolveu um erro e o programa seguiu em frente. Em `"99999999999"`, a função não previu o caso, e a conta estourou. A primeira é uma falha esperada, tratada pelo programa. A segunda é um defeito do programa: quem escreveu `parse_number` esqueceu que um texto pode ter dígitos demais.

Um trap é a rede de proteção para esse segundo tipo. Em C, a conta daria a volta em silêncio e a função devolveria um número errado como se fosse certo. Aqui o programa para no ponto exato do defeito, e a mensagem diz onde consertar.

O conserto é fazer do caso esquecido um caso previsto. No Capítulo 4 você conheceu `wrap` e `sat`, que escolhem o que acontece quando uma conta não cabe. A família tem uma terceira palavra, `checked`. Uma conta dentro de `checked(...)` não gera trap: ela devolve um opcional, que é `none` quando o resultado não cabe.

Acrescente uma variante ao `enum` e troque a linha da conta:

```c,grizzly
enum ConfigError {
    BadNumber,
    TooBig,
}
```

```c,grizzly
        value = checked(value * 10 + (ch - '0')) else {
            return ConfigError.TooBig;
        }
```

O `else` com bloco é o do Capítulo 10. Se a conta coube, o resultado vai para `value`. Se não coube, a função devolve o erro `TooBig`.

```console
$ grizzly run config-reader.grz
115200 -> 115200
96oo -> erro
 -> erro
99999999999 -> erro
```

A regra que sai daqui vale para o livro inteiro. O que vem de fora do programa, como o que a pessoa digita, pode estar errado, e isso se trata com um erro devolvido. O que só acontece se o programa estiver errado é um trap.

## Passando o erro adiante

Uma linha de configuração tem uma chave e um valor separados por `=`. O programa vai aceitar três chaves: `baud`, a velocidade, `bits`, de 5 a 8, e `echo`, que é `on` ou `off`.

Tratar uma linha envolve várias etapas, e cada uma pode falhar. Escrever um `switch` depois de cada chamada, só para devolver o erro a quem chamou, encheria a função de repetições. A palavra `try` faz exatamente isso em uma palavra:

```c,grizzly
usize!ConfigError find_equals(str line) {
    for (i in 0..line.len()) {
        if (line[i] == '=') {
            return i;
        }
    }
    return ConfigError.NoEquals;
}

void!ConfigError apply_line(ref Settings settings, str line) {
    usize at = try find_equals(line);
    str key = line[0..at];
    str value = line[at + 1..line.len()];

    switch (key) {
        case "baud": settings.baud = try parse_number(value);
        case "echo": settings.echo = try parse_switch(value);
        case "bits" {
            u32 bits = try parse_number(value);
            if (bits < 5 || bits > 8) {
                return ConfigError.OutOfRange(5, 8);
            }
            settings.bits = bits;
        }
        default: return ConfigError.UnknownKey;
    }
}
```

Leia `usize at = try find_equals(line);` assim: "tente achar o sinal de igual. Se deu certo, guarde a posição em `at` e continue. Se deu erro, devolva esse mesmo erro a quem me chamou, agora". Depois de um `try`, o valor é um `usize` comum, sem nada para examinar.

O caminho em que tudo dá certo fica escrito em linha reta, de cima para baixo. Os erros saem pela lateral, e cada saída está marcada com a palavra `try`. Em C, o mesmo código teria um `if` depois de cada chamada. Em linguagens com exceções, as saídas existiriam mas não apareceriam no texto.

Há mais duas coisas novas na função:

- O tipo `void!ConfigError` é o de uma função que não tem valor a devolver, mas pode falhar. Chegar ao fim dela é ter dado certo.
- A variante `OutOfRange(5, 8)` carrega dados. Um erro é um `enum` como qualquer outro, e pode levar consigo o que for útil para explicá-lo.

O `try` só pode ser usado numa função que também devolve um erro, e do mesmo tipo. É o que permite passá-lo adiante.

## O programa completo

Faltam a função que lê `on` e `off`, a que explica um erro para a pessoa, e a `main`. Este é o programa inteiro:

```c,grizzly
import std.io;

void main() {
    Settings settings = { .baud = 9600, .bits = 8 };
    u8[64] buffer = {};
    usize number = 0;

    while (true) {
        str line = io.read_line(&buffer);
        if (line.len() == 0) {
            break;
        }
        number += 1;
        if (apply_line(&settings, line) is err e) {
            report(number, e);
        }
    }

    io.println("baud={settings.baud} bits={settings.bits} echo={settings.echo}");
}

struct Settings {
    u32 baud;
    u32 bits;
    bool echo;
}

void!ConfigError apply_line(ref Settings settings, str line) {
    usize at = try find_equals(line);
    str key = line[0..at];
    str value = line[at + 1..line.len()];

    switch (key) {
        case "baud": settings.baud = try parse_number(value);
        case "echo": settings.echo = try parse_switch(value);
        case "bits" {
            u32 bits = try parse_number(value);
            if (bits < 5 || bits > 8) {
                return ConfigError.OutOfRange(5, 8);
            }
            settings.bits = bits;
        }
        default: return ConfigError.UnknownKey;
    }
}

enum ConfigError {
    BadNumber,
    TooBig,
    BadSwitch,
    NoEquals,
    UnknownKey,
    OutOfRange(u32 low, u32 high),
}

usize!ConfigError find_equals(str line) {
    for (i in 0..line.len()) {
        if (line[i] == '=') {
            return i;
        }
    }
    return ConfigError.NoEquals;
}

u32!ConfigError parse_number(str text) {
    if (text.len() == 0) {
        return ConfigError.BadNumber;
    }
    u32 value = 0;
    for (ch in text) {
        if (ch < '0' || ch > '9') {
            return ConfigError.BadNumber;
        }
        value = checked(value * 10 + (ch - '0')) else {
            return ConfigError.TooBig;
        }
    }
    return value;
}

bool!ConfigError parse_switch(str text) {
    switch (text) {
        case "on": return true;
        case "off": return false;
        default: return ConfigError.BadSwitch;
    }
}

void report(usize number, ConfigError e) {
    io.print("linha {number}: ");
    switch (e) {
        case ConfigError.BadNumber: io.println("número inválido");
        case ConfigError.TooBig: io.println("número grande demais");
        case ConfigError.BadSwitch: io.println("use on ou off");
        case ConfigError.NoEquals: io.println("falta o sinal de igual");
        case ConfigError.UnknownKey: io.println("chave desconhecida");
        case ConfigError.OutOfRange(low, high): io.println("use um valor de {low} a {high}");
    }
}
```

```console
$ grizzly run config-reader.grz
baud=115200
bits=9
linha 2: use um valor de 5 a 8
echo=on
velocidade=3
linha 4: chave desconhecida
baud=96oo
linha 5: número inválido
bits
linha 6: falta o sinal de igual

baud=115200 bits=8 echo=true
```

Acompanhe a linha `baud=96oo`. O texto `96oo` chega a `parse_number`, que devolve `ConfigError.BadNumber`. O `try` em `apply_line` devolve esse erro à `main`. A `main` não usa `try`: ela é o lugar em que o erro para de subir e é tratado. O `is err e` funciona como o `is some` dos opcionais. Se o resultado é um erro, a condição é verdadeira e `e` recebe o erro.

A função `report` usa um `switch` sobre o `enum` de erros. Como todo `switch`, ele precisa tratar todas as variantes. No dia em que alguém criar um erro novo, o compilador vai apontar `report` e lembrar que falta uma mensagem para ele.

Repare também no que acontece com a configuração. A linha `bits=9` foi recusada, e `bits` continuou com 8, o valor inicial. Nenhuma linha com erro alterou `settings`, porque em cada caso o `try` saiu da função antes da atribuição.

## E se eu esquecer o `try`?

Tire o `try` da linha do `baud`:

**Não compila**

```c,grizzly
        case "baud": settings.baud = parse_number(value);
```

```console
error[E0604]: `parse_number` may return a `ConfigError`, and it is not handled here
 --> config-reader.grz:57:38
   |
57 |         case "baud": settings.baud = parse_number(value);
   |                                      ^^^^^^^^^^^^^^^^^^^ the error is dropped here
  help: use `try` to pass the error on, or handle it with `try ... else`, `is` or `switch`
```

Um `u32!ConfigError` não é um `u32`, e não pode ser guardado num campo `u32`. Do mesmo modo, chamar `apply_line(&settings, line);` sem olhar o resultado é o erro `E0210` do Capítulo 7, o da resposta ignorada. Não existe um jeito de um erro se perder por distração.

## Para experimentar

- Acrescente a chave `stop`, que aceita 1 ou 2. Que partes do programa o compilador obriga você a rever?
- Faça o programa aceitar espaços em volta do sinal de igual, como em `baud = 9600`.
- Linhas que começam com `#` costumam ser comentários em arquivos de configuração. Faça `apply_line` ignorá-las. Isso é um erro ou um sucesso?
- Mude o campo `bits` de `Settings` para `u8`. O compilador vai recusar a atribuição em `apply_line`. Qual das conversões do Capítulo 4 é a certa ali, e por quê?
- Escreva `u32 parse_or(str text, u32 fallback)`, que devolve o número lido ou, em caso de erro, o valor de `fallback`. Um `try` pode ser seguido de `else`, como um opcional.

## O que você fez

Neste capítulo você:

- leu a configuração da porta serial que liga o condutor ao aparelho;
- declarou os erros do programa como um `enum`, um deles com dados;
- escreveu funções que devolvem um valor ou um erro, com `T!E`;
- passou erros adiante com `try` e os tratou num lugar só, com `is err`;
- viu um trap apontar um caso que o programa tinha esquecido, e o transformou num erro previsto com `checked`;
- viu o compilador recusar um erro deixado sem tratamento.

O Capítulo 12 organiza essas ideias: quando usar um trap e quando devolver um erro, o que acontece num trap, como provocar um de propósito e todas as formas de trabalhar com um `T!E`.
