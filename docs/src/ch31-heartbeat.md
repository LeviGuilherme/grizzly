# Um programa, dois alvos

> **Onde estamos** · [Parte V: Até o metal](parte-5.md) · Capítulo 31 de 35 · prática
>
> **O projeto até aqui.** A porta serial da placa funciona ([Capítulo 29](ch29-uart-driver.md)), e o servidor de comandos roda só no computador ([Capítulo 27](ch27-counter-server.md)). Cada programa serve a um lugar só.
>
> **Neste capítulo.** Você escreve o `heartbeat`, o sinal de vida do aparelho: um programa só, que roda no computador e na placa. Ele é um estudo: o código dele não segue para os outros capítulos.
>
> **Depois.** O [Capítulo 32](ch32-compilacao.md) explica o que o compilador resolve antes de o programa rodar. No [Capítulo 33](ch33-biblioteca.md) as três peças do projeto funcionam juntas.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. A *placa* é a placa de desenvolvimento em que ele roda. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. Uma *porta serial* é a ligação por onde a placa e o computador trocam um byte de cada vez. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte V](parte-5.md).

O driver do Capítulo 29 só roda no microcontrolador, e os programas anteriores só rodam no computador. Na prática os dois mundos se misturam. A lógica de um equipamento é testada no computador, onde tudo é mais rápido, e depois roda no chip. É o caso do aparelho: os comandos foram escritos e testados no computador, e a placa só entrou no Capítulo 29. Uma biblioteca útil serve aos dois.

Nesta prática você vai escrever o `heartbeat`, o sinal de vida do aparelho: um programa que a cada segundo escreve há quanto tempo está ligado. É por ele que o condutor sabe que o aparelho continua do outro lado do fio. No computador ele escreve na tela. No ESP32-S3 do Capítulo 29, na porta serial. É um programa só, com um código-fonte só.

Em C isso se faz com o pré-processador, e os blocos `#ifdef` espalhados pelo código têm a fama que merecem. Grizzly não tem pré-processador. A ferramenta é o `if` que você conhece desde o Capítulo 4.

## O plano

Separe o programa em três partes, com a pergunta do Capítulo 28: o que é decisão, e o que é efeito?

| Parte | Módulo | Depende do alvo |
| --- | --- | --- |
| Montar o texto "ligado há 2 min 5 s" | `uptime.grz` | Não |
| Escrever uma linha em algum lugar | `output.grz`, `screen.grz`, `uart.grz` | Sim |
| Ligar as duas | `main.grz` | Só na partida |

Crie o pacote e diga para quais alvos ele é feito:

```console
$ grizzly new heartbeat
```

```toml
[package]
name = "heartbeat"
version = "0.1.0"
unsafe = true

[build]
targets = ["host", "esp32s3"]
```

`host` é o computador em que você está. O primeiro alvo da lista é o padrão de `grizzly run` e `grizzly build`, e os outros são escolhidos com `--target`. O `unsafe = true` é o do Capítulo 29: a porta serial vem com ele.

## A parte que não depende de nada

```c,grizzly
import std.text: Text;

pub void!text.Error describe(ref Text<32> out, u32 seconds) {
    u32 minutes = seconds / 60;
    u32 rest = seconds % 60;
    if (minutes == 0) {
        try out.format("ligado há {rest} s");
    } else {
        try out.format("ligado há {minutes} min {rest} s");
    }
}

@test
void!text.Error under_a_minute() {
    Text<32> line = {};
    try describe(&line, 59);
    assert(line == "ligado há 59 s");
}

@test
void!text.Error over_a_minute() {
    Text<32> line = {};
    try describe(&line, 125);
    assert(line == "ligado há 2 min 5 s");
}

@test
void!text.Error the_longest_line_fits() {
    Text<32> line = {};
    try describe(&line, u32.max);
}
```

O módulo recebe um número e monta um texto. Não sabe onde o texto vai parar, e por isso serve a qualquer alvo e é testado sem preparação nenhuma. O terceiro teste confere o pior caso: com o maior número de segundos possível, a linha ainda cabe em 32 bytes.

```console
$ grizzly test heartbeat
running 3 tests
  uptime.under_a_minute ... ok
  uptime.over_a_minute ... ok
  uptime.the_longest_line_fits ... ok
3 passed, 0 failed
```

Os testes rodam no computador, em menos de um segundo. O código que eles conferem é o mesmo que vai para o chip.

## Dois lugares para escrever

Uma interface diz o que o programa precisa de um lugar de saída. Ela fica em `output.grz`:

```c,grizzly
pub interface Output {
    void line(ref Self out, str text);
}
```

No computador, o lugar é a tela. Em `screen.grz`:

```c,grizzly
import std.io;
import output: Output;

pub struct Screen : Zero, Output {
    pub void line(ref Self screen, str text) {
        io.println("{text}");
    }
}
```

No microcontrolador, é a porta serial. Copie `uart.grz` e `board.grz` do Capítulo 29, e faça a `Uart` declarar a interface, com mais um método:

```c,grizzly
pub struct Uart : Output {
    ...

    pub void line(ref Self uart, str text) {
        uart.write(text);
        uart.write("\r\n");
    }
}
```

Cada alvo tem o seu módulo. `screen.grz` usa `std.io`, que não existe no microcontrolador. `uart.grz` usa `std.hardware`, que não existe num programa comum de computador. Nenhum dos dois contém um `if`.

## A escolha

O módulo `std.target` descreve o alvo para o qual o programa está sendo compilado, com constantes. A `main` escolhe com um `if` comum:

```c,grizzly
import std.hardware;
import std.target;
import std.task;
import std.text: Text;
import std.time;
import board;
import output: Output;
import screen: Screen;
import uart: Uart;
import uptime;

void main() {
    if (target.os == target.Os.None) {
        board.init();
        ref Uart serial = unsafe hardware.at(board.UART0);
        serial.init(board.CLOCK_HZ, 115_200);
        beat(&serial, u32.max);
        while (true) {
        }
    } else {
        Screen screen = {};
        beat(&screen, 5);
    }
}

void beat<O: Output>(ref O out, u32 count) {
    Text<32> line = {};
    for (seconds in 0..count) {
        try uptime.describe(&line, seconds) else {
            _ = line.set("?");
        }
        out.line(line);
        task.sleep(time.s(1));
    }
}
```

```console
$ grizzly run heartbeat
ligado há 0 s
ligado há 1 s
ligado há 2 s
ligado há 3 s
ligado há 4 s
```

```console
$ grizzly run heartbeat --target esp32s3
ligado há 0 s
ligado há 1 s
ligado há 2 s
...
```

`beat` é um molde, do Capítulo 18, e serve a qualquer `Output`. No computador ela recebe uma `Screen` e dá cinco batidas. No chip, recebe a porta serial e não para.

### O que acontece com o lado que não vale

`target.os` é uma constante, e a condição do `if` é conhecida na compilação. Quando é assim, o compilador fica com o lado verdadeiro e **deixa o outro de fora**. O lado descartado não gera código, e os módulos que só ele usava não entram no programa.

É por isso que a `main` pode citar `Screen` e `hardware.at` no mesmo arquivo. No programa para o chip, o ramo da tela não existe, e o módulo `screen`, com o seu `std.io`, fica de fora. No programa para o computador acontece o contrário.

Não há sintaxe nova. É o mesmo `if`, com as mesmas chaves, lido pelo mesmo editor e formatado do mesmo jeito. A regra vale para qualquer condição constante, e não só para as de `std.target`.

O lado descartado continua sendo lido. Ele precisa ser código bem formado, com chaves fechadas e nomes que existem. Só a conferência completa fica para a compilação em que ele vale.

### Conferir todos os alvos de uma vez

Isso deixa uma armadilha: um erro no ramo do chip só apareceria quando alguém compilasse para o chip. Por isso existe:

```console
$ grizzly check --all-targets
host ... ok
esp32s3 ... ok
```

O comando confere o programa uma vez para cada alvo da lista do `grizzly.toml`. Rode-o antes de guardar o código, e na integração contínua.

### O que não pode ficar no código comum

Tente escrever na tela de dentro de `beat`, que roda nos dois alvos:

**Não compila**

```c,grizzly
        out.line(line);
        io.println("batida {seconds}");
```

```console
$ grizzly check --all-targets
host ... ok
esp32s3 ...
error[E0305]: `std.io` does not exist for the target `esp32s3`
 --> main.grz:34:9
   |
34 |         io.println("batida {seconds}");
   |         ^^ used here
  note: this target has no operating system
  help: move the call into an `if (target.os != target.Os.None)` block
```

O programa para o computador está certo. O do chip não, e a mensagem diz para qual alvo o erro vale. Importar `std.io` não é o problema: um `import` cujos usos ficaram todos de fora é descartado junto. O problema é usar o módulo em código que aquele alvo mantém. Só o `io.Writer`, que um `show` recebe (Capítulo 18), existe em todo alvo, porque um `show` também escreve num texto.

## Para experimentar

- Escreva em `main.grz` uma constante `u32 BEATS` que vale 5 no computador e `u32.max` no chip, e use-a para ter uma chamada só a `beat`.
- Acrescente um terceiro `Output`, que guarda as linhas numa `List<Text<32>, 8>`, e use-o num teste de `beat`. Do que o teste precisa para não demorar cinco segundos?
- Mova o `if` para dentro de um módulo `console.grz`, com uma função `open` para cada alvo. O que melhora na `main`, e o que piora?
- Ponha um erro de tipo dentro do ramo do chip e rode só `grizzly build`. O que acontece? E com `grizzly check --all-targets`?

## O que você fez

Neste capítulo você:

- escreveu o sinal de vida do aparelho, que roda igual no computador e na placa;
- declarou dois alvos para um pacote, e rodou o mesmo programa nos dois;
- separou o código que não depende do alvo, e o testou no computador;
- escreveu uma interface com uma implementação por alvo, cada uma no seu módulo;
- escolheu entre elas com um `if` sobre uma constante de `std.target`;
- viu que o lado descartado de um `if` constante não entra no programa;
- conferiu todos os alvos de uma vez com `grizzly check --all-targets`.

O Capítulo 32 explica o que mais o compilador sabe fazer antes de o programa rodar: as constantes de `std.target`, as opções do seu próprio pacote, e as contas e conferências feitas na compilação.
