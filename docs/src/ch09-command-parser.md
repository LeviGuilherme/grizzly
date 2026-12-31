# Interpretando comandos

> **Onde estamos** · [Parte II: Memória e tipos](parte-2.md) · Capítulo 9 de 35 · prática
>
> **O projeto até aqui.** O aparelho lê uma linha e separa as palavras de um comando ([Capítulo 5](ch05-palavras.md)), e tem a fila em que os bytes vão esperar ([Capítulo 7](ch07-ring-buffer.md)). Ele ainda não entende o que as palavras pedem: aceita qualquer texto, como `read 4` e `write 5 1`, mostra a primeira palavra de cada linha e conta as palavras.
>
> **Neste capítulo.** O aparelho passa a entender comandos. Você escreve o `command-parser.grz`, que controla a saída de sinal com cinco deles: `on`, `off`, `toggle`, `level 40` e `status`. Qualquer outro texto é recusado.
>
> **Depois.** O [Capítulo 10](ch10-enums.md) explica o `enum`, o `switch` e o opcional que aparecem aqui. No [Capítulo 13](ch13-modulos-pratica.md) este arquivo é dividido em módulos, na pasta do aparelho.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`, que os capítulos anteriores ainda chamam de instrumento. A *placa* é a placa de desenvolvimento em que ele vai rodar. Um *pino* é um contato de metal da placa, onde se liga um fio do circuito. Uma *porta serial* é a ligação por onde a placa e o computador trocam um byte de cada vez. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte II](parte-2.md).

No [Capítulo 5](ch05-palavras.md) o aparelho reconheceu as palavras de um comando. Agora ele vai entendê-las. Nesta prática você escreve o `command-parser`, que lê comandos digitados e controla a primeira função do aparelho: a **saída de sinal**, um pino que pulsa numa proporção que você escolhe. Quem testa um circuito a usa para acionar um motor mais devagar ou um LED mais fraco. Os comandos ligam a saída, desligam e ajustam o nível, de 0 a 100%.

A saída ainda é imaginária, e mora numa struct: o programa roda no seu computador, e nenhum pino pulsa de verdade. O código, porém, é do tipo que existe em quase todo equipamento com uma porta serial, onde alguém digita `status` num terminal e o equipamento responde.

O programa vai esbarrar em duas perguntas que as structs não respondem:

- Como representar um valor que é **uma coisa ou outra**, como um comando que pode ser "ligar", "desligar" ou "ajustar o nível para 40"?
- Como representar um valor que **pode não existir**, como o comando correspondente a um texto que a pessoa digitou errado?

O [Capítulo 10](ch10-enums.md) explica as duas respostas em detalhe.

Crie o arquivo `command-parser.grz` na sua pasta de práticas.

## Uma lista fechada de comandos {#lista}

Comece pela saída e por três comandos. Um `enum` cria um tipo cujos valores são os de uma lista escrita por você, e só eles:

```c,grizzly
import std.io;

void main() {
    Wave wave = { .level = 100 };

    wave.apply(Command.On);
    wave.apply(Command.Status);
    wave.apply(Command.Off);
    wave.apply(Command.Status);
}

struct Wave {
    bool on;
    u8 level;

    void show(Wave wave) {
        if (wave.on) {
            io.println("ligada em {wave.level}%");
        } else {
            io.println("desligada");
        }
    }

    void apply(ref Wave wave, Command cmd) {
        switch (cmd) {
            case Command.On: wave.on = true;
            case Command.Off: wave.on = false;
            case Command.Status: wave.show();
        }
    }
}

enum Command {
    On,
    Off,
    Status,
}
```

```console
$ grizzly run command-parser.grz
ligada em 100%
desligada
```

A struct `Wave` é a saída de sinal: `on` diz se ela está ligada, e `level` guarda o nível, de 0 a 100. A `main` cria uma saída desligada, com o nível em 100, e aplica quatro comandos a ela.

Uma variável do tipo `Command` vale `Command.On`, `Command.Off` ou `Command.Status`, e nada além disso. Cada um desses valores se chama **variante**, e o [Capítulo 10](ch10-enums.md#enums) mostra tudo o que uma variante pode ter.

O `switch` olha para um valor e executa o `case` que corresponde a ele, e só esse. Depois dos dois-pontos vem uma única instrução, e em seguida o programa continua depois do `switch`. Quem vem do C pode esquecer o `break`: aqui um caso nunca cai no seguinte.

## O compilador confere a lista {#confere}

Acrescente um comando que inverte o estado da saída. Ponha `Toggle` na lista, depois de `Off`:

```c,grizzly
enum Command {
    On,
    Off,
    Toggle,
    Status,
}
```

**Não compila**

```console
$ grizzly run command-parser.grz
error[E0601]: this `switch` does not handle `Command.Toggle`
 --> command-parser.grz:25:9
   |
25 |         switch (cmd) {
   |         ^^^^^^ `Command.Toggle` has no `case`
  help: add `case Command.Toggle:`, or a `default:`
```

Você mudou só a lista, e o compilador apontou o lugar que ficou para trás. Um `switch` precisa tratar todos os valores possíveis. Num programa grande, com o mesmo `enum` usado em dez lugares, essa mensagem aparece dez vezes, uma para cada `switch` que precisa da sua atenção.

Acrescente o caso que falta:

```c,grizzly
            case Command.Toggle: wave.on = !wave.on;
```

## Do texto ao comando {#texto}

Os comandos vão chegar como texto digitado. Uma função precisa transformar `"on"` em `Command.On`. Mas a pessoa pode digitar qualquer coisa, e para a maior parte dos textos não existe comando nenhum. O que essa função devolve então?

Em C, o costume é reservar um valor especial para dizer "nada", como −1 ou um ponteiro nulo, e confiar que quem chama vai lembrar de conferir. Grizzly tem um tipo para isso. `Command?`, com um ponto de interrogação, é um **opcional**: um valor que ou é um `Command`, ou é `none`.

```c,grizzly
Command? parse(str line) {
    switch (line) {
        case "on": return Command.On;
        case "off": return Command.Off;
        case "toggle": return Command.Toggle;
        case "status": return Command.Status;
        default: return none;
    }
}
```

O `switch` também trabalha com texto. Como é impossível listar todos os textos do mundo, o `default` cuida de todos os que não foram citados, e é ele que torna este `switch` completo.

Um opcional não pode ser usado como se fosse o valor. Antes é preciso perguntar se há um valor ali, e a pergunta se escreve com `is some`. Troque a `main`:

```c,grizzly
void main() {
    Wave wave = { .level = 100 };
    u8[64] buffer = {};

    while (true) {
        str line = io.ask_str("> ", &buffer);
        if (line.len() == 0) {
            break;
        }
        if (parse(line) is some cmd) {
            wave.apply(cmd);
        } else {
            io.println("não entendi: {line}");
        }
    }
}
```

```console
$ grizzly run command-parser.grz
> status
desligada
> on
> status
ligada em 100%
> ligar
não entendi: ligar
> toggle
> status
desligada
> 
```

A linha `if (parse(line) is some cmd)` faz duas coisas. Ela pergunta se `parse` devolveu um comando. Se devolveu, cria a variável `cmd` com esse comando, que existe só dentro do bloco do `if`. No bloco do `else` não há `cmd`, porque não há comando.

É isso que separa um opcional de um valor especial de C. Não existe um jeito de chegar ao comando sem passar pela pergunta. Esquecer de conferir deixou de ser possível.

A função `io.ask_str` apareceu de passagem no [Capítulo 5](ch05-palavras.md): ela escreve a pergunta e lê a resposta para dentro do `buffer`. Uma linha vazia termina o programa.

## Um comando com um número dentro {#numero}

Falta ajustar o nível. O comando `level 40` é diferente dos outros: ele carrega um número. Uma variante de um `enum` pode levar dados consigo:

```c,grizzly
enum Command {
    On,
    Off,
    Toggle,
    Level(u8 percent),
    Status,
}
```

Agora um `Command` é `On`, ou `Off`, ou `Toggle`, ou `Status`, ou um `Level` acompanhado de um `u8`. O número só existe quando o comando é `Level`. Em C você teria um campo `percent` presente em todos os comandos, com um valor sem sentido em quatro deles.

Rode o programa e o compilador volta a apontar o `switch` de `apply`, que não trata a nova variante. O caso que falta mostra como chegar ao número:

```c,grizzly
            case Command.Level(percent): wave.level = percent;
```

O `case` confere se o comando é um `Level` e, se for, cria a variável `percent` com o número que veio dentro dele. Como no `is some`, o dado só fica ao seu alcance no lugar em que ele com certeza existe.

Resta ler `level 40` do texto. São duas tarefas: separar a primeira palavra do resto, e transformar o resto num número. A primeira é uma função que acha o fim da primeira palavra:

```c,grizzly
usize word_end(str text) {
    for (i in 0..text.len()) {
        if (text[i] == ' ') {
            return i;
        }
    }
    return text.len();
}
```

A segunda transforma texto em número, e também pode falhar: o texto pode estar vazio, ter letras ou passar de 100. Ela devolve um opcional:

```c,grizzly
u8? parse_percent(str text) {
    if (text.len() == 0 || text.len() > 3) {
        return none;
    }
    u32 value = 0;
    for (ch in text) {
        if (ch < '0' || ch > '9') {
            return none;
        }
        value = value * 10 + (ch - '0');
    }
    if (value > 100) {
        return none;
    }
    return u8(value);
}
```

Cada caractere é um número, como você viu no [Capítulo 4](ch04-conceitos-comuns.md), e `ch - '0'` transforma o código do caractere `'7'` no número 7. O limite de três caracteres garante que a conta nunca passa de 999.

Agora `parse` separa o nome do comando e decide:

```c,grizzly
Command? parse(str line) {
    usize end = word_end(line);
    str name = line[0..end];

    switch (name) {
        case "on": return Command.On;
        case "off": return Command.Off;
        case "toggle": return Command.Toggle;
        case "status": return Command.Status;
        case "level" {
            if (end == line.len()) {
                return none;
            }
            if (parse_percent(line[end + 1..line.len()]) is some percent) {
                return Command.Level(percent);
            }
            return none;
        }
        default: return none;
    }
}
```

O caso `"level"` precisa de mais de uma instrução, e por isso usa chaves no lugar dos dois-pontos. Se a linha acabou junto com a palavra, falta o número, e não há comando. Senão, o que vem depois do espaço é entregue a `parse_percent`. Só quando ela devolve um número é que nasce um `Command.Level` com ele dentro.

```console
$ grizzly run command-parser.grz
> on
> level 40
> status
ligada em 40%
> level 400
não entendi: level 400
> level
não entendi: level
> level alto
não entendi: level alto
> 
```

Repare no caminho que um erro de digitação percorre. `parse_percent` devolve `none`, `parse` devolve `none`, e a `main` cai no `else` e responde. Em nenhum ponto um valor inválido chegou à saída, e em nenhum ponto foi preciso inventar um número especial para dizer "deu errado".

## Para experimentar {#experimentar}

- Tire o `default` de `parse` e leia o que o compilador diz.
- Acrescente o comando `dim`, que diminui o nível em 10 e para em zero. O `sat` do [Capítulo 4](ch04-conceitos-comuns.md) ajuda.
- Na `main`, tente escrever `wave.apply(parse(line));`, sem o `is some`. O que o compilador responde?
- O programa não entende `level  40`, com dois espaços. Por quê? Conserte.
- Volte ao `ring-buffer` do [Capítulo 7](ch07-ring-buffer.md) e reescreva `pop` para devolver `u8?`, sem o parâmetro `ref`. Como fica o laço que esvazia a fila?

## O que você fez {#feito}

Neste capítulo você:

- ensinou ao aparelho os cinco comandos da saída de sinal;
- criou com `enum` um tipo cujos valores são uma lista fechada;
- escolheu o que fazer para cada valor com `switch`, e viu o compilador cobrar os casos esquecidos;
- usou `switch` com texto, com um `default` para o resto;
- devolveu "um comando, ou nada" com o opcional `Command?`, e chegou ao valor com `is some`;
- pôs um dado dentro de uma variante e o recuperou no `case`.

O [Capítulo 10](ch10-enums.md) explica o que há por trás: como um `enum` é guardado na memória, tudo o que um `case` sabe reconhecer e as outras formas de trabalhar com um opcional.
