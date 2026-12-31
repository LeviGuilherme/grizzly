# Dividindo o programa em módulos

> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 13 de 35 · prática
>
> **O projeto até aqui.** O aparelho está em arquivos soltos: a fila dos bytes ([Capítulo 7](ch07-ring-buffer.md)) e os cinco comandos da saída de sinal ([Capítulo 9](ch09-command-parser.md)).
>
> **Neste capítulo.** Você reúne os dois na pasta `probe` e divide o `command-parser.grz` em módulos, um para cada assunto. O programa faz o mesmo que antes. A pasta é um estudo: no [Capítulo 27](ch27-counter-server.md) o aparelho é escrito de novo, também em módulos.
>
> **Depois.** O [Capítulo 14](ch14-modulos.md) explica os módulos e os pacotes. No [Capítulo 17](ch17-generic-queue.md) a fila é escrita de novo, para qualquer tipo, e começa o protocolo.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. A *saída de sinal* é um pino que pulsa numa proporção que você escolhe, de 0 a 100%. Um *pino* é um contato de metal da placa, onde se liga um fio do circuito. A *placa* é a placa de desenvolvimento em que ele vai rodar. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. O *protocolo* é a biblioteca `wire`, com o código que o aparelho e o condutor têm em comum. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte III](parte-3.md).

O aparelho está espalhado por arquivos soltos. O maior deles, o `command-parser` do Capítulo 9, cabe num arquivo, mas já mistura três assuntos: a saída de sinal, os comandos e a leitura de texto. Num programa de verdade cada um deles cresce, e um arquivo só vira um lugar em que tudo enxerga tudo e qualquer mudança pode quebrar qualquer coisa.

Nesta prática você não vai escrever nenhuma função nova. Vai pegar o programa que já funciona e dividi-lo em **módulos**, cada um com o seu assunto e com uma fronteira clara entre o que oferece aos outros e o que guarda para si. O Capítulo 14 explica as regras em detalhe.

## De um arquivo para uma pasta

Até aqui cada programa era um arquivo. Um programa com vários módulos é uma pasta, e o arquivo por onde ele começa se chama `main.grz`.

Crie a pasta `probe` na sua pasta de práticas, com o nome do aparelho, e mova para dentro dela o arquivo `command-parser.grz` do Capítulo 9, com o nome novo:

```text
probe/
└── main.grz
```

O `probe.grz` do Capítulo 5 pode ficar onde está. O que ele ensinou, separar as palavras de um comando, já vive na função `word_end`.

Para rodar, você passa a pasta no lugar do arquivo:

```console
$ grizzly run probe
> status
desligada
> 
```

Nada mudou no programa. O compilador recebeu uma pasta, procurou o `main.grz` dentro dela e começou por ali.

## O primeiro módulo

Você sabe desde o Capítulo 2 que cada arquivo `.grz` é um módulo. Criar um módulo é criar um arquivo. Comece pela saída: crie `wave.grz` ao lado de `main.grz` e mova para lá a struct `Wave`, com os métodos `show` e `apply`.

```c,grizzly
import std.io;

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
        // ...
    }
}
```

No começo de `main.grz`, importe o tipo:

```c,grizzly
import std.io;
import wave: Wave;
```

Um `import` traz um módulo, como `std.io`. Depois de dois pontos vêm os itens do módulo que você quer usar direto pelo nome, sem o módulo na frente. Aqui é o tipo `Wave`.

Rode o programa:

**Não compila**

```console
$ grizzly run probe
error[E0302]: `Wave` is private to the module `wave`
 --> main.grz:2:14
  |
2 | import wave: Wave;
  |              ^^^^ not marked with `pub`
  help: add `pub` to `struct Wave` in `wave.grz`

error[E0103]: unknown type `Command`
 --> wave.grz:15:31
   |
15 |     void apply(ref Wave wave, Command cmd) {
   |                               ^^^^^^^ no type with this name is visible in `wave.grz`
```

São dois erros. O segundo aparece porque o tipo `Command` ficou na `main`, e será resolvido daqui a pouco, quando os comandos ganharem o seu módulo. O primeiro mostra a regra central dos módulos. Tudo o que um módulo declara é **privado**: só o próprio módulo enxerga. Para oferecer algo aos outros, você marca a declaração com `pub`, de público:

```c,grizzly
pub struct Wave {
    pub bool on;
    pub u8 level;

    pub void show(Wave wave) {
        // ...
    }

    pub void apply(ref Wave wave, Command cmd) {
        // ...
    }
}
```

O primeiro erro some. Repare que cada campo e cada método também foi marcado. O `pub` na struct torna o tipo visível, e o `pub` de dentro torna visível cada parte dele. A `main` escreve `{ .level = 100 }`, e para isso precisa enxergar `level`.

## O módulo dos comandos

Crie `command.grz` e mova para lá o `enum Command` e as três funções que tratam de texto: `word_end`, `parse_percent` e `parse`. Marque com `pub` só o que alguém de fora precisa:

```c,grizzly
pub enum Command {
    On,
    Off,
    Toggle,
    Level(u8 percent),
    Status,
}

usize word_end(str text) {
    // ...
}

u8? parse_percent(str text) {
    // ...
}

pub Command? parse(str line) {
    // ...
}
```

O corpo das funções é o mesmo do Capítulo 9. O que mudou é quem pode chamá-las. De fora, o módulo `command` oferece duas coisas: o tipo `Command` e a função `parse`. As funções `word_end` e `parse_percent` são detalhes de como `parse` trabalha, e ficaram privadas.

Essa escolha tem consequência prática. Enquanto uma função é privada, você pode mudá-la, trocar o nome dela ou apagá-la sabendo que nenhum outro arquivo depende dela. O que é público é uma promessa feita ao resto do programa.

## Um módulo que usa outro

Falta o erro que ficou em `wave.grz`. O método `apply` precisa do tipo `Command`, que agora mora em outro módulo. Um módulo importa outro do mesmo jeito que a `main` faz:

```c,grizzly
import std.io;
import command: Command;

pub struct Wave {
    pub bool on;
    pub u8 level;

    pub void show(Wave wave) {
        if (wave.on) {
            io.println("ligada em {wave.level}%");
        } else {
            io.println("desligada");
        }
    }

    pub void apply(ref Wave wave, Command cmd) {
        switch (cmd) {
            case Command.On: wave.on = true;
            case Command.Off: wave.on = false;
            case Command.Toggle: wave.on = !wave.on;
            case Command.Level(percent): wave.level = percent;
            case Command.Status: wave.show();
        }
    }
}
```

Com isso a `main` ficou só com o que é dela, a conversa com a pessoa:

```c,grizzly
import std.io;
import command;
import wave: Wave;

void main() {
    Wave output = { .level = 100 };
    u8[64] buffer = {};

    while (true) {
        str line = io.ask_str("> ", &buffer);
        if (line.len() == 0) {
            break;
        }
        if (command.parse(line) is some cmd) {
            output.apply(cmd);
        } else {
            io.println("não entendi: {line}");
        }
    }
}
```

Duas formas de usar um módulo aparecem aqui. `import command;` traz o módulo, e os itens dele são alcançados com o nome do módulo na frente, como em `command.parse(line)`. `import wave: Wave;` traz também o tipo `Wave`, que passa a ser usado diretamente.

Repare em `output.apply(cmd)`. A `main` não importou nada chamado `apply`, e a chamada funciona. Um método faz parte do tipo: quem importa `Wave` recebe junto os métodos públicos dela.

## Uma pasta dentro da pasta

As funções `word_end` e `parse_percent` não têm nada de específico dos comandos. Elas tratam de texto, e outro programa poderia aproveitá-las. Módulos de uso geral costumam ganhar uma pasta própria. Crie a pasta `util` e, dentro dela, o arquivo `text.grz`, com as duas funções, agora públicas:

```c,grizzly
pub usize word_end(str text) {
    for (i in 0..text.len()) {
        if (text[i] == ' ') {
            return i;
        }
    }
    return text.len();
}

pub u8? parse_percent(str text) {
    // ...
}
```

Em `command.grz`, apague as duas funções e importe o módulo novo. O caminho do `import` segue o caminho das pastas, com um ponto no lugar da barra:

```c,grizzly
import util.text;

pub enum Command {
    On,
    Off,
    Toggle,
    Level(u8 percent),
    Status,
}

pub Command? parse(str line) {
    usize end = text.word_end(line);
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
            if (text.parse_percent(line[end + 1..line.len()]) is some percent) {
                return Command.Level(percent);
            }
            return none;
        }
        default: return none;
    }
}
```

O programa terminou assim:

```text
probe/
├── main.grz
├── command.grz
├── wave.grz
└── util/
    └── text.grz
```

```console
$ grizzly run probe
> on
> level 40
> status
ligada em 40%
> level 400
não entendi: level 400
> 
```

O comportamento é idêntico ao do Capítulo 9. O que mudou é a forma. Cada arquivo trata de um assunto, e a primeira linha de cada um diz de quem ele depende: a `main` conhece os comandos e a saída, a saída conhece os comandos, os comandos conhecem o módulo de texto, e o módulo de texto não conhece ninguém.

## A fronteira funciona

Para ver a fronteira em ação, tire o `pub` da função `parse`, em `command.grz`:

**Não compila**

```console
$ grizzly run probe
error[E0302]: `parse` is private to the module `command`
 --> main.grz:14:21
   |
14 |         if (command.parse(line) is some cmd) {
   |                     ^^^^^ not marked with `pub`
  help: add `pub` to `parse` in `command.grz`
```

A mensagem aponta o uso, em `main.grz`, e não a declaração. O módulo `command` continua correto por si só. Quem ficou errado foi o arquivo que contava com algo que deixou de ser oferecido.

Se você conhece C, compare com o que seria necessário lá: um arquivo de cabeçalho para cada módulo, com as declarações repetidas à mão, um `#include` em cada lugar, a palavra `static` em cada função privada, e proteções contra incluir o mesmo cabeçalho duas vezes. Aqui há um arquivo por módulo, e uma palavra, `pub`, para o que é público.

## A fila entra na pasta

Falta trazer a fila do Capítulo 7, que vai guardar os bytes dos comandos quando o aparelho for para a placa. Copie o `ring-buffer.grz` para dentro da pasta com o nome `ring.grz`, apague a `main` dele e marque o que é público:

```c,grizzly
import std.io;

pub struct Ring {
    u8[8] data;
    usize head;
    usize count;

    pub bool push(ref Ring ring, u8 value) {
        // ...
    }

    pub bool pop(ref Ring ring, ref u8 value) {
        // ...
    }

    pub void show(const ref Ring ring) {
        // ...
    }
}
```

Desta vez os campos ficaram sem `pub`, de propósito. A fila só funciona se `head` e `count` forem alterados pelos métodos, e nenhum outro módulo tem motivo para tocar neles. O Capítulo 14 volta a essa escolha.

```text
probe/
├── main.grz
├── command.grz
├── ring.grz
├── wave.grz
└── util/
    └── text.grz
```

Olhe a pasta com os olhos do sistema inteiro. A saída de sinal e a fila são do aparelho. Já a forma dos comandos, em `command.grz` e `util/text.grz`, é o que o aparelho e o condutor precisam ter em comum. É o começo do protocolo, o `wire`, e mais adiante ele sai daqui para um pacote próprio, que os dois lados usam.

## Para experimentar

- Erre o nome de um módulo, como em `import comand;`, e leia o que o compilador diz.
- Tire o `pub` do método `show`. O programa ainda compila? Por quê?
- Na `main`, troque `import wave: Wave;` por `import wave;`. O que mais precisa mudar no arquivo?
- Peça o C gerado com `grizzly emit-c probe`. Como ficaram os nomes das funções de cada módulo?
- Crie o módulo `util/number.grz` e mova `parse_percent` para lá. Quantos arquivos você precisou alterar?

## O que você fez

Neste capítulo você:

- transformou o aparelho, de arquivos soltos, numa pasta com um `main.grz`;
- criou módulos, um por arquivo, e um deles dentro de uma subpasta;
- importou um módulo inteiro e um item de um módulo;
- separou o que é público, com `pub`, do que é privado;
- viu o compilador barrar o uso de um item privado.

O Capítulo 14 explica as regras completas: como os caminhos de `import` são resolvidos, o que pode ser público, como dois módulos podem depender um do outro, e como um programa usa módulos escritos por outras pessoas.
