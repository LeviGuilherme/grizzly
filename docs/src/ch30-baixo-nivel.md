# Baixo nível

> **Onde estamos** · [Parte V: Até o metal](parte-5.md) · Capítulo 30 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 29](ch29-uart-driver.md) você escreveu o driver da porta serial, com uma struct de registradores e três palavras `unsafe`.
>
> **Você precisa de:** as structs do [Capítulo 8](ch08-structs.md), as referências do [Capítulo 6](ch06-dono-unico.md) e as tarefas do [Capítulo 26](ch26-concorrencia.md).
>
> **Neste capítulo.** O `unsafe`, os ponteiros crus, os bits com nome, o formato de uma struct, as interrupções e a convivência com código C.
>
> **Depois.** O [Capítulo 31](ch31-heartbeat.md) escreve um programa que roda no computador e na placa, e o [Capítulo 33](ch33-biblioteca.md) usa o driver no aparelho pronto.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. A *placa* é a placa de desenvolvimento em que ele roda. Um *pino* é um contato de metal da placa, onde se liga um fio do circuito. Uma *porta serial* é a ligação por onde a placa e o computador trocam um byte de cada vez. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. O *sinal de vida* é a linha que o aparelho escreve a cada segundo, para mostrar que continua ligado. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte V](parte-5.md).

No Capítulo 29 você escreveu um driver com três palavras `unsafe`, uma struct de registradores e uma referência para um endereço fixo. Este capítulo explica o que há por trás: o que o `unsafe` é, as ferramentas para descrever bits e formatos de memória, as interrupções, e a convivência com código C.

Quase nada aqui é palavra da linguagem. Os registradores, os ponteiros e as interrupções são tipos e funções da biblioteca padrão. A linguagem contribui com duas coisas: a palavra `unsafe` e os atributos.

## Três camadas

Programar hardware envolve coisas que valem para qualquer máquina e coisas que só valem para um chip. Grizzly as mantém separadas:

| Camada | O que tem | Vale para |
| --- | --- | --- |
| A linguagem | `unsafe`, os atributos de formato, `@export`, `import c` | Todo hardware |
| A biblioteca padrão | `std.hardware`, com `Reg<T>` e `hardware.at`, e `std.pointer`, com `Ptr<T>` | Todo hardware com registradores mapeados em memória |
| O pacote de alvo | Partida, tabela de interrupções, troca de tarefas, descrição dos periféricos | Um chip, ou uma família |

Registradores mapeados em memória são a forma como quase todo hardware atual é controlado: os microcontroladores ARM e RISC-V, o ESP32, e também as placas de rede e de vídeo de um computador. Para uma placa de rede o endereço não é uma constante, vem do sistema ao rodar, e `hardware.at` o aceita do mesmo jeito.

Duas coisas ficam de fora da biblioteca padrão, de propósito. As portas de entrada e saída dos processadores x86, que não são memória, são funções do pacote de alvo desses processadores. E as instruções que só existem num processador, como as que trocam de uma tarefa para outra, são escritas em assembly ou em C, em arquivos à parte, e chamadas como qualquer função C. A linguagem não tem assembly embutido.

Como Grizzly gera C, um pacote de alvo pode existir para qualquer chip que tenha um compilador C.

Um programa comum de computador não pode usar `std.hardware`. O sistema operacional não permite que ele alcance endereços do hardware, e a tentativa terminaria com o programa encerrado. O módulo só existe em alvos sem sistema operacional e em alvos para escrever drivers e núcleos, e usá-lo fora deles é um erro de compilação.

## `unsafe`

Em todo o livro, o compilador conferiu as garantias sozinho. Existem alguns poucos fatos que ele não tem como conferir, porque estão fora do programa: o que há num endereço do chip, o que uma função escrita em C faz com um ponteiro. `unsafe` é como você afirma um fato desses.

A palavra vai antes de uma expressão, como o `try`:

```c,grizzly
    ref Uart serial = unsafe hardware.at(0x6000_0000);
```

Um `unsafe` na frente de uma expressão que não precisa dele é um erro, para que a palavra só apareça onde há algo a conferir. Ela permite exatamente três coisas:

| Com `unsafe` você pode | Exemplo |
| --- | --- |
| Chamar uma função declarada `unsafe` | `unsafe hardware.at(address)` |
| Ler e escrever por um ponteiro cru | `unsafe pointer.read()` |
| Chamar uma função C | `unsafe crc32_update(0, data, len)` |

E não desliga nada. Dentro de uma expressão `unsafe`, as contas continuam conferidas, as posições de arrays continuam conferidas, as regras das referências continuam valendo. Quem vem do Rust conhece a ideia. Quem vem do C pode pensar assim: em C o programa inteiro é `unsafe`, e aqui são algumas linhas, que dá para listar.

Uma função sua pode exigir a assinatura de quem a chama. Basta declará-la `unsafe` e dizer, num comentário, o que precisa ser verdade:

```c,grizzly
// O endereço precisa conter um valor do tipo T, e ser pedido uma vez só.
pub unsafe ref T at<T>(usize address) {
    ...
}
```

O desenho recomendado é o do Capítulo 29: uma linha `unsafe` no ponto em que o fato é afirmado, e código comum em volta. Uma função que usa `unsafe` por dentro e garante sozinha que tudo está certo não precisa ser `unsafe` para quem a chama.

### Onde estão os `unsafe` de um programa

```console
$ grizzly check --unsafe uart-driver
board.grz:20   unsafe hardware.at(0x600C_0000)
board.grz:21   unsafe hardware.at(0x6000_9000)
main.grz:7     unsafe hardware.at(board.UART0)

3 unsafe expressions in 1 package
```

A lista inclui as dependências. Um pacote só pode conter `unsafe` se declarar isso no seu `grizzly.toml`, com `unsafe = true` na seção `[package]`. Sem a declaração, o primeiro `unsafe` é o erro `E0801`. Um programa de um arquivo só não tem onde declarar, e não precisa. A lista mostra quais pacotes do seu programa fizeram essa declaração. Uma biblioteca de formatação de texto que passe a ter `unsafe` numa versão nova aparece ali.

Os testes têm um modo que acompanha cada ponteiro cru e acusa o uso errado no momento em que acontece:

```console
$ grizzly test uart-driver --checked
```

## Ponteiros crus

Uma referência tem garantias: aponta para um valor que existe, e respeita as duas regras. Um **ponteiro cru** é só um endereço com um tipo. Ele existe para os casos em que as garantias não podem ser provadas, e é um tipo da biblioteca, `Ptr<T>`, do módulo `std.pointer`.

| Operação | O que faz | Exige `unsafe` |
| --- | --- | --- |
| `Ptr.to(&place)` | Um ponteiro para uma variável, ou para o começo de um slice | Não |
| `Ptr.to(place)` | O mesmo, só para ler: um `Ptr<const T>` | Não |
| `Ptr.at(address)` | Um ponteiro para um endereço | Não |
| `p.address()` | O endereço, como `usize` | Não |
| `p.offset(n)` | Um ponteiro `n` elementos adiante | Não |
| `p.cast<U>()` | O mesmo endereço, como um `Ptr<U>` | Não |
| `p.read()` | O valor apontado | Sim |
| `p.write(value)` | Grava no lugar apontado | Sim |

Criar e mover um ponteiro é inofensivo. O risco está em seguir o ponteiro, e é só ali que a assinatura é exigida.

O `&` diz o mesmo que numa chamada: quem o recebe pode alterar o lugar. Um `Ptr<const T>` não tem `write`, e um `Ptr<T>` serve onde se pede um `Ptr<const T>`.

```c,grizzly
import std.io;
import std.pointer: Ptr;

void main() {
    u32[3] numbers = { 10, 20, 30 };
    Ptr<u32> first = Ptr.to(&numbers);
    unsafe first.offset(2).write(99);
    io.println("{} {}", unsafe first.read(), numbers[2]);
}
```

```console
$ grizzly run pointer.grz
10 99
```

Um ponteiro não é um empréstimo. O compilador deixa de acompanhar o lugar a partir dali, e cabe a quem escreve `unsafe` saber que a variável ainda existe, que o endereço está dentro dela e que ninguém mais a altera ao mesmo tempo. `first.offset(3)` é uma conta como as outras, e o que não pode é ler o que está lá.

Um `Ptr<T>` nunca é nulo. Um ponteiro que pode faltar é um `Ptr<T>?`, e o compilador exige a conferência antes do uso, como para qualquer opcional. O ponteiro nulo do C chega a Grizzly como `none`, e o `Ptr<T>?` ocupa o mesmo que um endereço. `Ptr.at(0)` é um trap `contract`, e um `offset` que passa do último endereço é um trap `overflow`.

Você raramente vai escrever `Ptr` num programa. Ele aparece em três lugares: na conversa com código C, dentro da biblioteca, onde as coleções e os alocadores são construídos, e em drivers que recebem endereços do hardware.

## Bits com nome

No Capítulo 29, as posições dos bits eram constantes soltas, usadas com `field` e `with_field`. Funciona, e deixa um engano possível: usar a constante de um registrador em outro. Um registrador de bits pode ser descrito como uma struct:

```c,grizzly
@as(u32)
struct Status {
    @bits(0, 10) u16 rx_count;
    @bits(16, 10) u16 tx_count;
}

@as(u32)
struct Interrupts {
    @bits(0, 1) bool rx_full;
    @bits(8, 1) bool rx_timeout;
}

pub struct Uart {
    @at(0x00) Reg<u32> data;
    @at(0x0C) Reg<Interrupts> interrupt_enable;
    @at(0x10) Reg<Interrupts> interrupt_clear;
    @at(0x14) Reg<u32> divider;
    @at(0x1C) ReadReg<Status> status;
    @at(0x24) Reg<u32> control;
    @at(0x78) Reg<u32> clock;
}
```

`@as(u32)` diz que a struct inteira é guardada como um `u32`. `@bits(start, width)` põe um campo numa faixa de bits, com a mesma ordem de argumentos do método `field` do Capítulo 4: `@bits(8, 1)` é um `bool` no bit 8, e `@bits(16, 10) u16 tx_count` são dez bits a partir do bit 16. Os bits não citados ficam em zero. Por isso o registrador do relógio e o de controle continuam um `u32` alterado com `with_field`: os outros bits deles precisam ser mantidos.

Uma struct `@as` pode ser guardada num `u8`, `u16`, `u32` ou `u64`, e todo campo dela tem `@bits`. Um campo é um inteiro, um `bool`, um tipo com faixa ou um enum sem dados.

Com isso o driver deixa de ter números soltos:

```c,grizzly
    pub void enable_rx_interrupt(ref Self uart) {
        u32 control = uart.control.read();
        control = control.with_field(0, 10, 1);
        uart.control.write(control);
        uart.interrupt_enable.write({ .rx_full = true, .rx_timeout = true });
    }

    pub void clear_interrupts(ref Self uart) {
        uart.interrupt_clear.write({ .rx_full = true, .rx_timeout = true });
    }

    pub void write_byte(ref Self uart, u8 byte) {
        while (uart.status.read().tx_count >= FIFO_SIZE) {
        }
        uart.data.write(byte);
    }
```

Os dez bits de baixo do registrador de controle dizem quantos bytes precisam chegar para que a porta avise, e o driver pede um aviso a cada byte. `clear_interrupts` diz ao chip que o aviso foi atendido. Os dois métodos servem à seção das interrupções, mais adiante.

O compilador confere que os campos cabem e não se sobrepõem:

**Não compila**

```c,grizzly
@as(u8)
struct Mode {
    @bits(0, 4) u8 speed;
    @bits(3, 2) u8 parity;
}
```

```console
error[E0802]: `parity` overlaps `speed`: both use bit 3
 --> exemplo.grz:4:5
  |
4 |     @bits(3, 2) u8 parity;
  |     ^^^^^^^^^^^ bits 3 and 4
  note: `speed` uses bits 0 to 3, on line 3
```

Um campo de bits tem a faixa da sua largura, como os tipos com faixa do Capítulo 12. Um campo `u8` de três bits só guarda de 0 a 7, e o compilador sabe disso sem que você declare:

**Não compila**

```c,grizzly
void main() {
    Mode mode = { .speed = 9 };
}

@as(u8)
struct Mode {
    @bits(0, 3) u8 speed;
    @bits(3, 2) u8 parity;
}
```

```console
error[E0214]: 9 is outside `speed`, which holds 0 to 7
 --> exemplo.grz:2:28
  |
2 |     Mode mode = { .speed = 9 };
  |                            ^ does not fit in 3 bits
  note: `speed` is declared with `@bits(0, 3)`, on line 7
```

| Operação | O que acontece |
| --- | --- |
| `mode.speed = 5;` | Conferido na compilação |
| `mode.speed = n;`, com `n` um `u8` | Não compila: a conversão precisa ser escrita, como entre dois tipos inteiros |
| `u8 n = mode.speed;` | Aceito, porque todo valor do campo cabe num `u8` |

Por isso Grizzly não tem tipos como `u3` ou `u5`. A largura pertence ao campo, que é onde ela existe de verdade, e as contas continuam sendo feitas nos tipos inteiros comuns.

Para guardar um valor que só se conhece com o programa rodando, dê um nome à faixa e use-o como tipo do campo:

```c,grizzly
type Speed = u8 in 0..8;

@as(u8)
struct Mode {
    @bits(0, 3) Speed speed;
    @bits(3, 2) u8 parity;
}
```

Agora a conversão tem como ser escrita. `mode.speed = Speed(n);` converte conferindo, e um valor fora da faixa é um trap `convert`. `Speed.sat(n)` para no limite.

O mesmo vale para um enum: o número de cada variante precisa caber no campo. O compilador confere que a faixa do tipo cabe nos bits do campo:

**Não compila**

```c,grizzly
type Percent = u8 in 0..101;

@as(u8)
struct Dimmer {
    @bits(0, 4) Percent level;
}
```

```console
error[E0804]: `Percent` holds 0 to 100, and 4 bits hold 0 to 15
 --> exemplo.grz:5:17
  |
5 |     @bits(0, 4) Percent level;
  |                 ^^^^^^^ does not fit in the field
  help: give the field 7 bits, or use a type with a smaller range
```

Um registrador guarda o que o chip quiser, inclusive um número que o tipo do campo não tem. Por isso uma struct lida de um registrador não aceita, também com o erro `E0804`, um tipo que não cobre todos os valores dos bits, como um enum de três variantes em dois bits. Guarde o número, e peça a variante com `Color.from(n)`, que devolve `none` para o valor que o manual não descreve.

Um campo de bits não tem endereço próprio, porque divide os bytes com os vizinhos. Por isso não existe referência para ele: `&mode.speed` é o erro `E0802`. Leia o campo numa variável e entregue a variável.

Em C existem campos de bits, e os programadores de hardware os evitam, porque a ordem dos bits depende do compilador. Aqui cada campo diz a sua posição, e ela é a mesma em todo lugar.

## O formato de uma struct

Enquanto uma struct só é usada pelo programa, o formato dela na memória não interessa. Ele passa a interessar quando o valor atravessa uma fronteira: um registrador, um arquivo, a rede, uma função C.

Por padrão, uma struct tem o formato que o C daria à mesma declaração: os campos na ordem escrita, cada um alinhado ao seu tamanho, com espaços vazios entre eles quando preciso. É o que permite passar structs entre as duas linguagens.

| Atributo | O que faz |
| --- | --- |
| `@packed` na struct | Tira os espaços entre os campos |
| `@align(n)` na struct ou num campo | Exige um alinhamento maior. O `n` é uma potência de dois |
| `@at(offset)` num campo | Põe o campo numa posição exata, que precisa respeitar o alinhamento dele. Um campo sem `@at` vem logo depois do anterior |
| `@as(T)` na struct | Guarda a struct num inteiro |
| `@bits(start, width)` num campo | Põe o campo numa faixa de bits de uma struct `@as` |

Todo tipo tem duas constantes, ao lado de `min` e `max`: `T.size` e `T.align`, em bytes.

```c,grizzly
@packed
struct Header {
    u8 kind;
    u32 length;
}

const usize HEADER_BYTES = Header.size;     // 5, e não 8
```

Um campo de uma struct `@packed` pode ficar num endereço que o tipo dele não aceita, como o `length` acima. Ler e gravar o campo continua funcionando, em todo processador. Uma referência para ele seria um endereço que o resto do programa não espera, e é o erro `E0802`.

Um formato vindo de fora tem também uma ordem de bytes. Os inteiros têm métodos para as duas: `value.to_be()` e `value.to_le()` convertem para a ordem de rede e para a contrária, e `u32.from_be(value)` e `u32.from_le(value)` fazem o caminho de volta. No processador em que a ordem já é a pedida, não geram código. Existem em todo inteiro de 16 bits ou mais.

## Interrupções

O eco do Capítulo 29 perguntava sem parar se havia chegado um byte. Uma **interrupção** inverte a relação: o chip para o que o programa está fazendo, chama uma função sua, e depois devolve o controle.

O Capítulo 26 já disse como Grizzly enxerga isso: um tratador de interrupção é uma tarefa que pode rodar a qualquer momento. As regras são as das tarefas, e as ferramentas também.

Um tratador é um valor que declara `task.Handler`, entregue a um grupo:

```c,grizzly
struct SerialHandler : task.Handler {
    ref Uart uart;
    Sender<u8> received;

    void handle(ref Self handler) {
        if (handler.uart.read_byte() is some byte) {
            handler.uart.write_byte(byte);
            _ = handler.received.try_send(byte);
        }
        handler.uart.clear_interrupts();
    }
}
```

```c,grizzly
void main() {
    board.init();
    ref Uart serial = unsafe hardware.at(board.UART0);
    serial.init(board.CLOCK_HZ, 115_200);
    serial.enable_rx_interrupt();

    u8[512] space = {};
    mem.Arena arena = mem.arena(&space);
    Channel<u8, 64> bytes = {};
    SerialHandler handler = { .uart = &serial, .received = bytes.sender() };

    task.Group workers = task.group_in(arena);
    workers.interrupt(esp32s3.Irq.Uart0, handler);

    ref Gpio pins = unsafe hardware.at(board.GPIO);
    Receiver<u8> input = bytes.receiver();
    while (true) {
        if (input.receive() is some byte && byte == '\n') {
            pins.toggle(board.LED_PIN);
        }
    }
}
```

O programa faz o eco de cada byte dentro do tratador, e a `main` inverte um LED a cada linha recebida. O LED é um comum, ligado a um pino livre da placa, que `board.LED_PIN` indica. O tipo `Gpio` vem do pacote de alvo, com `import esp32s3: Gpio;`, e o endereço dele, `esp32s3.GPIO`, também: `board.grz` ganha a linha `pub const usize GPIO = esp32s3.GPIO;`.

O tratador termina com `clear_interrupts`. O chip mantém o aviso de pé até o programa dizer que o atendeu. Sem essa linha, o tratador seria chamado de novo assim que retornasse, para sempre.

`workers.interrupt` é da biblioteca padrão, e funciona igual em todo alvo. O que muda de um chip para outro é o primeiro argumento. `esp32s3.Irq.Uart0` vem do pacote de alvo, que sabe como aquele chip leva a interrupção até o tratador. Um número de interrupção que o chip não tem não pode ser escrito.

Um grupo com um tratador não termina sozinho, porque a interrupção pode vir a qualquer hora. `workers.stop()` desliga a interrupção, e o `join` devolve o tratador ao fim. Cada interrupção tem um tratador só: entregar um segundo enquanto o primeiro está lá é o trap `contract`.

Acompanhe quem é dono de quê, como no Capítulo 28. A referência `serial` foi entregue ao tratador, e a `main` não pode mais usá-la: a porta serial tem um dono só. O LED fica com a `main`. Entre os dois há um canal. É o desenho do `counter-server`, e o compilador o confere do mesmo jeito.

`input.receive()` espera, e esperar num microcontrolador é pôr o processador para dormir até a próxima interrupção. O laço que girava sem parar no Capítulo 29 virou um programa que consome energia só quando há trabalho.

### Quando ninguém tem o que fazer

O sono do processador não precisa ser pedido. O escalonador sabe quando todas as tarefas estão esperando, por um canal, por um temporizador ou por uma interrupção. Nesse momento ele chama a função de espera do pacote de alvo, que para o processador até a próxima interrupção. Um programa escrito com tarefas e canais já gasta o mínimo, sem uma linha a mais.

Para contar o tempo, a biblioteca ocupa um temporizador do chip: o `SYSTIMER` no ESP32-S3 e o temporizador 1 no Arduino Uno. Um programa que não usa tarefas nem tempo fica com ele livre.

Se todas as tarefas esperam, nenhuma delas espera por um tempo e nenhum tratador está ligado, nada mais pode acontecer. É o trap `deadlock` do Capítulo 26, também no chip.

O que a biblioteca padrão não decide é o sono profundo, que desliga relógios e periféricos e demora a acordar. Cada chip tem os seus modos, com custos diferentes, e é o pacote de alvo que os oferece. A escolha de quando usá-los é do programa, porque só ele sabe quanto tempo pode demorar para responder. Os dois pacotes que vêm com o Grizzly ainda não trazem o sono profundo.

### Um tratador nunca espera

Enquanto o tratador roda, o resto do programa está parado. Se ele esperasse por algo que só o resto do programa pode fazer, o equipamento travaria. O compilador sabe quais funções podem esperar, da mesma forma que sabe quais alteram cada pool, e recusa a chamada, mesmo quando a espera está várias funções adiante:

**Não compila**

```c,grizzly
struct SerialHandler : task.Handler {
    ref Uart uart;
    Sender<u8> received;

    void handle(ref Self handler) {
        if (handler.uart.read_byte() is some byte) {
            handler.uart.write_byte(byte);
            _ = handler.received.send(byte);
        }
    }
}
```

```console
error[E0803]: `send` can wait, and an interrupt handler must never wait
 --> main.grz:8:34
  |
8 |             _ = handler.received.send(byte);
  |                                  ^^^^ waits while the channel is full
  note: `handle` runs with the rest of the program stopped, so nothing could make room
  help: use `try_send`, and decide what to do with a byte that does not fit
```

`try_send` não espera. Se o canal está cheio, ele devolve o byte, e o `_ =` deixa escrito que este programa escolheu descartá-lo.

### Dados divididos com um tratador

O canal resolve a maior parte dos casos. Para o resto valem as ferramentas do Capítulo 26, com uma diferença:

| Ferramenta | Num tratador |
| --- | --- |
| Canal, com `try_send` e `try_receive` | Sim |
| `Atomic<T>` | Sim |
| `Mutex<T>` | Não: `lock` pode esperar |
| `Critical<T>` | Sim |

`Critical<T>`, de `std.sync`, é a trava para dados divididos com um tratador. O método `lock` desliga as interrupções, roda a closure e as religa. Fora de um tratador isso impede que ele rode no meio da alteração, e dentro de um tratador não há o que desligar:

```c,grizzly
import std.sync: Critical;

struct Totals : Zero {
    u32 bytes;
    u32 lines;
}

Critical<Totals> totals = {};

void count(u8 byte) {
    totals.lock(now => {
        now.bytes += 1;
        if (byte == '\n') {
            now.lines += 1;
        }
    });
}
```

`count` pode ser chamada pelo tratador e pela `main`, e ninguém vê um total sem o outro. Mantenha a closure curta: enquanto ela roda, o equipamento não responde a nada. Uma closure que pode esperar é o mesmo erro `E0803`. `Critical` só existe num chip. Num computador não há interrupções a desligar, e a trava é o `Mutex`.

## Esperas com limite

O driver do Capítulo 29 esperava o chip com um laço sem fim:

```c,grizzly
        while (uart.status.read().tx_count >= FIFO_SIZE) {
        }
```

Se o chip nunca responder, por um fio solto ou um relógio que não foi ligado, o equipamento para ali para sempre, sem trap e sem mensagem. Hardware falha, e um programa robusto tem uma resposta para isso.

`hardware.wait_until` espera por uma condição até um limite de tempo, e diz se ela aconteceu:

```c,grizzly
    pub void!Error write_byte(ref Self uart, u8 byte) {
        if (!hardware.wait_until(() => uart.status.read().tx_count < FIFO_SIZE, time.ms(10))) {
            return Error.Timeout;
        }
        uart.data.write(byte);
    }
```

A falha do chip virou um erro como qualquer outro, que quem chama é obrigado a tratar. Enquanto a condição não acontece, as outras tarefas rodam. Por isso `wait_until` é uma espera, e um tratador não pode chamar esta versão de `write_byte`.

A última defesa é o **cão de guarda**, um temporizador do chip que reinicia o equipamento se o programa parar de dar sinal de vida. Os pacotes de alvo o oferecem, e todo equipamento que funciona sem alguém por perto deveria usá-lo:

```c,grizzly
    ref Watchdog dog = unsafe hardware.at(esp32s3.WATCHDOG);
    dog.start(time.s(5));
    while (true) {
        work();
        dog.feed();
    }
```

Se `work` demorar mais de cinco segundos, o chip reinicia. O limite é arredondado para o próximo valor que o chip consegue contar. No Arduino Uno o maior é de 8 segundos, e pedir mais é o trap `contract`.

## Memória entregue ao hardware

Para transferir muitos dados, um chip costuma ter um controlador que copia sozinho de um periférico para a memória, sem ocupar o processador. O programa entrega um buffer, segue fazendo outra coisa, e é avisado no fim. Em C, esse é um dos defeitos mais comuns em drivers: o programa lê o buffer, ou o devolve, enquanto o chip ainda escreve nele.

Em Grizzly esse engano não compila, e não foi preciso regra nova. Bastam duas que você já conhece: a referência de escrita, do Capítulo 6, e `Linear`, do Capítulo 24.

**Não compila**

```c,grizzly
u8!hardware.Error first_byte(ref Dma dma) {
    u8[512] buffer = {};
    hardware.Loan loan = dma.receive(&buffer);
    u8 first = buffer[0];
    _ = try loan.wait(time.ms(100));
    return first;
}
```

```console
error[E0501]: `buffer` is read while a reference that changes it is still in use
 --> exemplo.grz:4:16
  |
4 |     u8 first = buffer[0];
  |                ^^^^^^^^^ `buffer` is read here
  note: `loan` has been a reference to `buffer` since line 3
  note: `loan` is used again on line 5
```

`hardware.Loan` é um empréstimo ao hardware. Ele guarda a referência de escrita para o buffer, e enquanto existir ninguém mais lê nem altera o buffer. E ele declara `Linear`: não pode ser esquecido, e só termina de duas formas.

| Operação | O que faz |
| --- | --- |
| `loan.wait(limit)` | Espera a transferência terminar e diz quantos bytes vieram. Se o limite passar, cancela e devolve um erro |
| `loan.cancel()` | Manda o chip parar, e só retorna quando ele parou |

Nas duas, quando o empréstimo acaba o chip já não toca na memória, e o buffer volta a ser seu. A leitura de `buffer[0]` é aceita depois do `wait`.

O tipo `Loan` é da biblioteca padrão e serve a qualquer chip. A função que inicia a transferência, como `dma.receive`, vem do pacote de alvo, que conhece o controlador.

### Escrevendo o driver de um controlador

Quem escreve essa função entrega à biblioteca duas coisas: o buffer, e um valor que sabe conversar com o controlador. Esse valor declara `hardware.Transfer`:

| Função de `hardware.Transfer` | O que responde |
| --- | --- |
| `bool done(ref Self transfer)` | A transferência terminou? |
| `usize count(ref Self transfer)` | Quantos bytes chegaram à memória |
| `void stop(ref Self transfer)` | Manda parar, e só retorna quando o controlador parou |

```c,grizzly
    pub hardware.Loan receive(ref Self dma, ref u8[] buffer) {
        ...
        return unsafe hardware.lend(&buffer, &dma);
    }
```

`hardware.lend` é `unsafe` porque só o manual diz que `stop` para mesmo o controlador. O empréstimo guarda também a referência para o `dma`, e por isso uma segunda transferência não começa antes de a primeira terminar.

O pacote `esp32s3` traz um `Dma` com a operação mais simples, a cópia de um lugar da memória para outro: `dma.copy(from, &to)`.

## Contas em vetores

Os processadores atuais fazem a mesma conta sobre vários números de uma vez. Em C isso se alcança com funções próprias de cada processador, e o código deixa de servir aos outros. O módulo `std.vector` oferece a ideia de forma portátil:

```c,grizzly
import std.vector: Vector;

f32 dot(const f32[] a, const f32[] b) where a.len() == b.len() {
    Vector<f32, 8> total = {};
    usize i = 0;
    while (i + 8 <= a.len()) {
        total += Vector<f32, 8>.load(a[i..i + 8]) * Vector<f32, 8>.load(b[i..i + 8]);
        i += 8;
    }
    f32 sum = total.sum();
    for (k in i..a.len()) {
        sum += a[k] * b[k];
    }
    return sum;
}
```

Um `Vector<T, N>` são `N` números do tipo `T`, e as contas entre dois vetores são feitas posição a posição. `T` é um inteiro ou um número com vírgula, e `N` é 2, 4, 8, 16, 32 ou 64. Num processador com instruções de vetor, cada conta é uma instrução, ou umas poucas. Num que não as tem, é um laço comum. O resultado é o mesmo nos dois.

| Operação | O que faz |
| --- | --- |
| `Vector<T, N>.load(slice)` | Lê os `N` elementos de um slice. Outro tamanho é um trap `contract` |
| `Vector<T, N>.of(x)` | Repete `x` em todas as posições |
| `v.store(&slice)` | Escreve o vetor num slice de `N` elementos |
| `v[i]` | O número de uma posição |
| `a + b`, `a - b`, `a * b` | A conta em cada posição |
| `a.min(b)`, `a.max(b)` | O menor ou o maior de cada posição |
| `a.mul_add(b, c)` | `a * b + c` em cada posição, com um arredondamento só. Só para `f32` e `f64` |
| `a == b` | Se todas as posições são iguais |
| `v.sum()` | A soma das posições |
| `a.dot(b)` | A soma dos produtos |

As conferências continuam valendo dentro dos vetores, e `wrap` e `sat` servem a eles como servem aos números:

```c,grizzly
import std.io;
import std.vector: Vector;

void main() {
    u8[4] pixels = { 10, 100, 200, 250 };
    Vector<u8, 4> light = Vector<u8, 4>.load(pixels);
    Vector<u8, 4> step = Vector<u8, 4>.of(20);
    Vector<u8, 4> brighter = sat(light + step);
    Vector<u8, 4> around = wrap(light + step);
    io.println("{} {}", brighter[2], brighter[3]);
    io.println("{} {}", around[2], around[3]);
}
```

```console
$ grizzly run light.grz
220 255
220 14
```

Sem o `sat` e sem o `wrap`, a última posição não cabe num `u8`, e a conta é um trap `overflow`, na linha dela.

Somar os produtos de dois slices é a conta mais comum de todas, e ela já vem pronta: `vector.dot(a, b)` aceita `const f32[]`, `const i8[]` e `const i16[]`. Para os inteiros o resultado é um `i64`, em que a soma sempre cabe. No ESP32-S3, a de `i8` usa as instruções de vetor do chip.

### O mesmo resultado em todo processador

A soma de números com vírgula muda um pouco com a ordem, porque cada conta arredonda. Por isso a ordem é parte da regra. `sum` soma a primeira metade do vetor com a segunda, posição a posição, e repete até sobrar um número. É a ordem que um processador com vetores faz depressa, e um que não os tem faz a mesma.

Alguns processadores também têm uma instrução que faz `a * b + c` com um arredondamento só, no lugar de dois. Ela é mais precisa, e um compilador C pode escolhê-la sozinho. O último dígito passa então a depender do computador em que o programa foi compilado. Aqui isso não acontece: cada operação escrita arredonda uma vez. Quem quer a conta com um arredondamento só pede por ela, com `mul_add`, e a recebe em qualquer processador, mesmo num que precise fazê-la em vários passos.

### Um processador mais novo

Um programa compilado para x86_64 roda em qualquer computador dessa família, e por isso só usa as instruções que todos têm. As de vetor cresceram bastante depois. Quando você sabe onde o programa vai rodar, pode escolher:

```console
$ grizzly build --release --cpu x86-64-v3
```

Os nomes são os do compilador C, e `native` é o processador do computador em que você está. O programa confere o processador ao começar. Num que não serve, ele diz o que falta e termina, no lugar de parar no meio com uma instrução desconhecida.

## Números compactos

Uma rede neural pequena tem alguns milhares de números, e uma grande tem bilhões. O que os guarda em quatro bytes cada um gasta memória que não precisa: as contas dão quase o mesmo resultado com dois bytes, com um, ou com meio. O módulo `std.quant` tem os tipos para isso.

```c,grizzly
import std.io;
import std.quant: F16, Packed;

type Weight = i8 in -8..8;

void main() {
    F16 half = F16.of(0.1);
    io.println("{}", half.f32());

    Packed<Weight, 6> weights = {};
    weights.set(0, -8);
    weights.set(5, 7);
    io.println("{} {} {}", weights.get(0), weights.get(1), weights.get(5));
    io.println("{} bytes", Packed<Weight, 6>.size);
}
```

```console
$ grizzly run weights.grz
0.0999756
-8 0 7
3 bytes
```

| Tipo | O que guarda |
| --- | --- |
| `F16` | Um número com vírgula em dois bytes, com uns três dígitos, até 65504 |
| `Bf16` | Um número com vírgula em dois bytes, com uns dois dígitos e a faixa de um `f32` |
| `Packed<T, N>` | `N` valores de um tipo com faixa, cada um em 1, 2, 4 ou 8 bits, os que a faixa pede |

`F16` e `Bf16` só guardam. Para fazer uma conta, converta para `f32` com `f32()`, que é exato, e volte com `of`, que arredonda para o mais próximo. Somar dois `F16` é o erro `E0201`. Assim fica escrito em que precisão a conta é feita.

`quant.widen(from, &to)` e `quant.narrow(from, &to)` convertem um slice inteiro de uma vez, e `unpack` faz o mesmo com um `Packed`.

Numa rede com pesos de 8 bits, a soma dos produtos cresce até um `i32`, e precisa voltar a 8 bits para entrar na camada seguinte. `quant.scale(sum, multiplier, shift)` multiplica, divide por `2` elevado a `shift` e arredonda, só com inteiros, e para no limite de um `i8`:

```c,grizzly
import std.io;
import std.quant;
import std.vector;

const i8[8] WEIGHTS = { 12, -7, 33, 0, 5, -128, 64, 9 };

void main() {
    i8[8] input = { 100, 20, -3, 7, 0, 1, 50, 127 };
    i32 sum = i32(vector.dot(WEIGHTS, input));
    io.println("{} {}", sum, quant.scale(sum, 77, 12));
}
```

```console
$ grizzly run layer.grz
5176 97
```

## Pacotes com restrições

Um programa que controla um freio ou um marca-passo segue regras mais duras do que as da linguagem. As normas dessas áreas proíbem, por exemplo, a recursão e a memória pedida com o programa rodando. Em C, essas regras são conferidas por ferramentas à parte.

Aqui, o pacote declara o que proíbe a si mesmo, e o compilador confere:

```toml
[package]
name = "brake-controller"
version = "1.0.0"
forbid = ["recursion", "allocator", "trap"]
```

| Restrição | O que o pacote deixa de poder fazer | O que se ganha |
| --- | --- | --- |
| `recursion` | Uma função chamar a si mesma, direta ou indiretamente | A pilha é sempre calculada |
| `allocator` | Usar um alocador | Toda a memória é conhecida na compilação |
| `float` | Usar `f32` e `f64` | O programa serve a chips sem essas contas |
| `panic` | Chamar `panic` | Nenhuma parada pedida pelo próprio código |
| `trap` | Ter um lugar em que um trap seja possível | O programa não para |

A última é a mais forte. Com ela, o pacote só compila se a lista de `grizzly check --traps`, do Capítulo 12, estiver vazia. Cada conta, cada posição e cada conversão precisa ser provada, com os tipos com faixa e os contratos, ou tratada com `checked`, `wrap` ou `sat`. Dá trabalho, e é o trabalho que esse tipo de programa exige de qualquer forma.

Usar o que foi proibido é o erro `E0905`, e a mensagem diz qual restrição do arquivo de projeto foi quebrada.

`trap` olha também para dentro do que é chamado. Uma função da biblioteca ou de uma dependência que possa parar conta como um trap possível, na linha em que o seu pacote a chama. Uma chamada por uma `fn` ou por um `dyn` também conta, porque ali o compilador não sabe qual função vai rodar. O fim da pilha é a exceção: quem cuida dele é `recursion`, com o tamanho da pilha calculado.

As restrições valem para o código do pacote, e não para os testes dele. `grizzly doc` mostra as que cada dependência declarou, e você escolhe as suas com esse dado.

Esses setores têm mais uma exigência: o compilador precisa ser certificado, e os certificados são compiladores C. É o que costuma manter linguagens novas fora deles. Grizzly entra pelo caminho que já existe. O C que ele gera é legível, segue um conjunto fixo e pequeno de construções, e pode ser compilado pelo compilador C certificado que a empresa já usa, escolhido com a variável `CC`.

### Uma função sem traps

Nem todo programa precisa de `trap` no pacote inteiro. Às vezes a exigência é de uma função só: um laço que roda milhões de vezes, ou o código que desliga um motor. Para ela existe o atributo `@no_traps`:

```c,grizzly
import std.io;

@no_traps
u32 total(const u8[] samples) {
    u32 sum = 0;
    for (sample in samples) {
        sum += sample;
    }
    return sum;
}

void main() {
    u8[4] samples = { 10, 20, 30, 40 };
    io.println("{}", total(samples));
}
```

**Não compila**

```console
$ grizzly check total.grz
error[E0905]: `total` is `@no_traps`, and it may trap here
 --> total.grz:7:9
  |
7 |         sum += sample;
  |         ^^^^^^^^^^^^^^ the trap `overflow` is possible
```

O slice pode ter bytes demais para a soma caber num `u32`. O conserto é escolher o que acontece nesse caso, com `sat` ou `wrap`, ou provar que ele não existe. Um contrato basta: com `where samples.len() <= 1024`, a função compila, e quem chama é que precisa cumprir o limite.

A regra é a mesma de `forbid = ["trap"]`, e vale para o que a função chama. Uma função de C não tem traps, mas pode chamar uma sua que tenha `@export`, e então contam os traps dessa. Se um dia alguém mudar uma dessas funções e uma conferência voltar, a compilação falha e mostra o caminho até ela. O programa gerado é o mesmo com e sem o atributo: ele só confere.

Numa interface, `@no_traps` obriga cada implementação, e com isso a chamada por um `dyn` passa a ser aceita.

## Um pacote de alvo por dentro

Os Capítulos 29 e 31 usaram um pacote de alvo pronto. Para um chip que ainda não tem um, você escreve o seu. É um pacote como os outros, com uma seção a mais no arquivo de projeto:

```text
esp32s3/
├── grizzly.toml
├── start.c
├── memory.ld
└── src/
    ├── lib.grz
    ├── irq.grz
    ├── gpio.grz
    └── uart.grz
```

```toml
[package]
name = "esp32s3"
version = "1.0.0"

[target]
arch = "xtensa"
cpu = "esp32s3"
os = "none"
pointer_bits = 32
c_flags = ["-mlongcalls"]
c_sources = ["start.c"]
link_script = "memory.ld"
run = "tools/flash"
```

| Peça | O que é |
| --- | --- |
| `[target]` | O que o compilador C precisa saber do processador, e o que `std.target` informa ao programa |
| `start.c` | A partida: prepara a memória, desliga os cães de guarda que o chip liga sozinho e chama o programa, que para ela é a função `grz_board_main`. É C ou assembly, porque roda antes de existir pilha |
| `memory.ld` | O mapa de memória do chip: onde fica o código, e onde ficam os dados. Ele define dois símbolos, `grz_stack_low` e `grz_stack_top`, entre os quais fica a pilha da `main` |
| `run` | O programa que `grizzly run` chama para gravar na placa ou para emular |
| `irq.grz` | A lista das interrupções do chip |
| `uart.grz` e os outros | As structs de registradores dos periféricos, como a do Capítulo 29, e o endereço de cada um |

Os campos `arch`, `cpu`, `os`, `pointer_bits` e `link_script` são obrigatórios, e `os` vale sempre `"none"`. Os valores de `arch` são os nomes de `target.Arch` em letras minúsculas: `arm32`, `arm64`, `riscv32`, `riscv64`, `x64` e `xtensa`. O `avr` do Arduino Uno fica de fora, porque um chip com endereços de 16 bits precisa de mais do que um pacote descreve. Um pacote sem `run` compila, e o `grizzly run` avisa que não sabe onde rodar.

Os pinos de uso geral têm o mesmo tratamento. O pacote traz o tipo `Gpio`, que a seção das interrupções usou para inverter um LED:

| Operação | O que faz |
| --- | --- |
| `pins.output(pin)` | Faz do pino uma saída |
| `pins.input(pin, pull)` | Faz do pino uma entrada. `Pull.Up` e `Pull.Down` ligam o resistor interno que define o valor de um pino solto, e `Pull.None` o deixa sem nenhum |
| `pins.set(pin, value)` | Põe a saída em nível alto, com `true`, ou baixo, com `false` |
| `pins.get(pin)` | Lê o pino, e devolve um `bool` |
| `pins.toggle(pin)` | Inverte a saída |

O chip do Arduino Uno só tem o resistor que liga o pino ao nível alto, e no pacote dele `Pull.Down` não existe.

Um número de pino que o chip não tem é um trap `bounds`, e não uma escrita num registrador vizinho.

A lista de interrupções é um enum com os números que o fabricante definiu:

```c,grizzly
pub enum Irq : u8 {
    Gpio = 16,
    Uart0 = 27,
    Uart1 = 28,
}
```

É por isso que `workers.interrupt` não aceita uma interrupção que o chip não tem: ela não está no enum.

Falta o contrato com a biblioteca padrão. As tarefas, o tempo e as esperas são os mesmos em todo alvo, e para isso a biblioteca pede algumas funções ao pacote. O `lib.grz` declara uma struct de nome `Chip`, com as interfaces de `std.hardware` que o pacote cumpre:

| Interface | Quem precisa dela | As funções |
| --- | --- | --- |
| `hardware.Chip` | Todo programa | `write` escreve os bytes de uma mensagem, e `end` encerra o programa, ou para o chip |
| `hardware.Scheduler` | Um programa com tempo ou tarefas | `now` diz quanto tempo passou, `alarm` marca a próxima interrupção do relógio e `rest` espera por uma interrupção. `stack` prepara a pilha de uma tarefa nova, e `turn` pede a troca da tarefa que está rodando |
| `hardware.Interrupts` | Um programa com tratadores | `listen` liga uma interrupção do chip, e `mute` a desliga |

```c,grizzly
import std.hardware;

pub struct Chip : hardware.Chip {
    pub void write(ref Self chip, const u8[] bytes) {
        ...
    }

    pub void end(ref Self chip, u8 code) {
        ...
    }
}
```

Estas são as funções das outras duas, como `std.hardware` as declara:

```c,grizzly
pub interface Scheduler {
    u64 now(ref Self chip);
    void alarm(ref Self chip, u64 instant);
    void rest(ref Self chip);
    usize stack(ref Self chip, ref u8[] memory, usize start);
    void turn(ref Self chip);
}

pub interface Interrupts {
    void listen(ref Self chip, u8 number);
    void mute(ref Self chip, u8 number);
}
```

O instante de `now` e de `alarm` é em nanossegundos, contados de um momento qualquer. `stack` recebe a memória da pilha nova e o endereço da função em que a tarefa começa, e devolve o endereço do topo, depois de escrever ali o que a volta de uma interrupção espera encontrar.

A biblioteca guarda um valor de `Chip`, que começa com todos os campos em zero, e chama essas funções com as interrupções desligadas. Nenhuma delas pode esperar: `task.sleep` ou `receive` dentro de `Chip` é o erro `E0803`.

Um pacote pode começar só com a primeira. Um programa que usa tarefas num chip cujo pacote não tem `hardware.Scheduler` é o erro `E0305`, com o nome do que falta.

A troca de tarefas em si são poucas instruções do processador, que o `start.c` escreve em assembly. Cada interrupção chega a ele, que guarda os registradores na pilha de quem foi interrompido e chama a função `grz_interrupt`, da biblioteca, com o número da interrupção e o endereço dessa pilha. Ela roda o tratador e devolve a pilha com que o processador deve continuar, que pode ser a de outra tarefa.

Com isso, tudo o que este livro mostrou sobre tarefas, canais e travas funciona no chip novo, sem mudar a biblioteca. Como Grizzly gera C, o único requisito do chip é ter um compilador C. O Clang que vem com o Grizzly conhece os processadores ARM e RISC-V, além dos do computador.

Falta uma última coisa em alguns chips. Um processador de 32 bits pode não ter a instrução que divide um `u64`, e um sem unidade de ponto flutuante não soma dois `f32`. O compilador C chama então uma função com um nome combinado, como `__aeabi_uldivmod` no ARM, e quem a traz é o pacote, num arquivo de `c_sources`. Só um programa que faz a conta precisa dela, e o `grizzly build` diz o nome da que faltou.

O programa que usa o chip declara o pacote como uma dependência, e o nome dela é o alvo:

```toml
[build]
target = "lm3s6965"

[dependencies]
lm3s6965 = { path = "../lm3s6965" }
```

O `grizzly run` chama o programa do campo `run` com o caminho do executável, e mostra o que ele escreve. No Windows, ele procura primeiro um arquivo com o mesmo nome e o fim `.exe`, `.cmd` ou `.bat`, e o mesmo pacote serve nos três sistemas.

Um chip com mais de um processador, como o ESP32-S3, que tem dois, por enquanto roda o programa num só, e os demais ficam parados. As regras do Capítulo 26 já valem para o caso em que as tarefas de um grupo se dividem entre todos.

### Chips pequenos

Um chip de 8 bits como o do Arduino Uno tem 2 KB de memória de trabalho e 32 KB para o programa. A linguagem é a mesma nele. O que muda é o que o pacote de alvo escolhe, para que as garantias caibam:

| O que ocuparia espaço | O que um alvo pequeno faz |
| --- | --- |
| O texto das mensagens de trap | O trap para o chip e guarda só um número na memória. No emulador, o `grizzly run` lê o número e mostra o tipo, o arquivo e a linha. A função `on_trap` recebe o tipo e esse número |
| O escalonador e as pilhas das tarefas | Só entra no programa o que é usado. Sem tarefas, não há escalonador, e os tratadores de interrupção rodam na pilha da `main` |
| As pilhas | Cada uma tem o tamanho exato, com o lugar para o maior tratador, que roda na pilha de quem foi interrompido. Em 2 KB cabem a `main` e duas ou três tarefas |
| Constantes e tabelas | Ficam na memória de programa, e não na de trabalho. Uma constante que o programa entrega como slice ou como texto, e não só lê por posição, ocupa também a de trabalho |
| Endereços e tamanhos | `usize` tem 16 bits, e `target.pointer_bits` informa isso |
| Contas em tipos grandes | Nada. Os tipos têm o tamanho no nome, e num chip desses você escolhe `u8` e `u16` |

As conferências de posição e de estouro ficam, como em todo alvo. Na maior parte dos laços o compilador prova que elas não são necessárias e as dispensa, e as que sobram custam uma comparação cada.

Para um chip assim, `forbid` é um bom aliado. Um pacote que proíbe alocador e recursão tem o tamanho da pilha conhecido na compilação, e o comando avisa se ela não cabe na memória do chip.

## Convivendo com C

Nenhum programa de sistema começa do zero. Há bibliotecas do fabricante do chip, pilhas de rede, décadas de código testado. Como Grizzly gera C, a ligação é direta.

### Chamando C

Um cabeçalho C é importado com a forma de sempre, com `c` e o nome do arquivo no lugar do caminho do módulo:

```c,grizzly
import c "crc.h" as crc: crc32_update;
```

O compilador lê o cabeçalho e torna as declarações disponíveis. Não se escreve tradução à mão, que em outras linguagens é uma fonte de enganos por si só. Quem lê é o Clang que vem com o Grizzly, para o alvo da compilação: um `long` tem o tamanho que tem naquele chip ou naquele sistema.

O arquivo é procurado na pasta do módulo, depois nas pastas do campo `c_include`, e por fim onde o compilador C procura os do sistema. Sem a lista de nomes, tudo o que o cabeçalho declara é usado pelo nome do módulo, como `crc.crc32_update`.

Toda chamada é `unsafe`:

**Não compila**

```c,grizzly
import std.pointer: Ptr;
import c "crc.h" as crc: crc32_update;

pub u32 checksum(const u8[] data) {
    return crc32_update(0, Ptr.to(data), data.len());
}
```

```console
error[E0801]: `crc32_update` is a C function, and this call is not marked
 --> checksum.grz:5:12
  |
5 |     return crc32_update(0, Ptr.to(data), data.len());
  |            ^^^^^^^^^^^^ the compiler cannot check what a C function does with its arguments
  help: write `unsafe crc32_update(...)`, after reading what the function requires
```

```c,grizzly
pub u32 checksum(const u8[] data) {
    return unsafe crc32_update(0, Ptr.to(data), data.len());
}
```

Esta é a forma que vale a pena repetir: uma função pequena e segura em volta da chamada. `checksum` recebe um slice, que carrega o próprio tamanho, e entrega à função C o ponteiro e o tamanho certos. O resto do programa chama `checksum` sem `unsafe` e sem chance de passar um tamanho errado.

Todo ponteiro que vem do C chega como `Ptr<T>?`. O cabeçalho não diz se um ponteiro pode ser nulo, e o compilador não supõe que não. Um valor devolvido por uma função C precisa ser conferido antes do uso, como qualquer opcional.

| Em C | Em Grizzly |
| --- | --- |
| `uint8_t`, `int32_t`, ... | `u8`, `i32`, ... |
| `char` | `u8` |
| `int`, `long`, `size_t` | `c.int`, `c.long`, `usize` |
| `T *` | `Ptr<T>?` |
| `const T *` | `Ptr<const T>?` |
| `void *` | `Ptr<void>?` |
| `struct` | Uma struct com os mesmos campos |
| Uma `struct` sem os campos no cabeçalho | Um tipo que só existe atrás de um ponteiro |
| `union` | Um tipo com o tamanho certo, lido com `cast` |
| `enum` | Constantes do tipo `c.int` |
| `#define MAX 10` | Uma constante, quando o valor é um número ou um texto |
| Uma função | Uma função `unsafe` |
| Uma função com `...` | O mesmo, e depois dos parâmetros vêm números, `bool` e ponteiros |
| Uma variável | Um `Ptr` para ela |

`c.int`, `c.uint`, `c.long` e `c.ulong` são do módulo `std.c`, e cada um é outro nome para o tipo que tem aquele tamanho no alvo. Num computador, `c.int` é o `i32`. No Arduino Uno, é o `i16`. Um nome do C que em Grizzly é uma palavra da linguagem, como `ref`, ganha um traço no fim: `ref_`.

Algumas coisas do C não têm uma forma em Grizzly: campos de bits, `long double`, números complexos e macros com parâmetros. Um cabeçalho que as tem é importado assim mesmo, e o erro `E0805` só aparece se o programa usa uma delas. Para essas, escreva uma função em C que faça o serviço, e chame a função.

### Os arquivos do projeto

Os arquivos C do pacote são listados no `grizzly.toml`, e compilados junto:

```toml
[build]
c_sources = ["vendor/crc.c"]
c_include = ["vendor"]
c_flags = ["-DCRC_SMALL"]
libraries = ["m"]
```

| Campo | O que é |
| --- | --- |
| `c_sources` | Os arquivos C que são compilados com o pacote |
| `c_include` | As pastas onde os cabeçalhos são procurados |
| `c_flags` | Opções para o compilador C, só para estes arquivos e cabeçalhos |
| `libraries` | Bibliotecas do sistema, pelo nome: `m` para a `libm` |

Uma dependência compila o próprio C com as próprias opções, e por isso duas delas não atrapalham uma à outra. Os arquivos ficam dentro do pacote, e `c_flags` só aceita opções que definem nomes, ligam avisos, otimizam ou escolhem o processador. Qualquer outra é o erro `E0306`, porque há opções que fazem o compilador C rodar um programa, e baixar uma dependência não pode dar a ela esse poder.

Se a função está no cabeçalho e em nenhum arquivo, o erro diz qual nome falta, em qual `import` ele está, e lembra dos dois campos que resolvem: `c_sources` e `libraries`.

### Descrevendo o que o cabeçalho não diz

Um cabeçalho C informa os tipos e deixa de fora o que mais importa para a segurança: que um ponteiro e um número formam juntos um buffer, que um ponteiro nunca é nulo, quem deve liberar o que uma função devolve. Essa informação mora no manual da biblioteca, e na cabeça de quem a usa.

Ela pode ser escrita uma vez, num arquivo ao lado do cabeçalho, com o mesmo nome e a terminação `.bind.toml`:

```toml
# crc.bind.toml

[crc32_update]
data = "slice(len)"

[crc_open]
return = "owned(crc_close)"

[crc_name]
return = "text, not_null"
```

| Descrição | O que afirma | O que a função passa a receber ou devolver |
| --- | --- | --- |
| `slice(len)` | O ponteiro e o parâmetro `len` formam um buffer | Um slice no lugar dos dois, `const T[]` se o C tem `const` |
| `not_null` | O ponteiro nunca é nulo | Num parâmetro, `ref T` ou `const ref T`. No resultado, `Ptr<T>`, sem o opcional |
| `text` | O ponteiro é um texto terminado em zero | `str` |
| `owned(f)` | Quem recebe o valor precisa entregá-lo a `f` | Um recurso com `Drop`, que chama `f` |

O que uma descrição afirma é conferido quando dá para conferir. Um tamanho que não cabe no tipo de `len` é um trap `convert`. Um nulo que chega onde o arquivo disse `not_null`, ou um `text` que não é UTF-8 válido, é um trap `contract`. Um texto que o programa entrega ao C ganha uma cópia com o zero no fim, que existe durante a chamada, e um texto devolvido pelo C precisa existir até o fim do programa.

O recurso de um `owned` tem o nome do tipo do C com `_owned` no fim. Se `crc_open` devolve um `crc_state *`, o programa recebe um `crc_state_owned?`, opcional porque o arquivo não disse `not_null`. As outras funções que pedem um `crc_state *`, com `not_null`, recebem o recurso por referência, e assim ninguém usa um valor que já foi liberado.

Com a descrição, o compilador gera a função segura, e o `import` a entrega pronta:

```c,grizzly
import c "crc.h" as crc: crc32_update;

pub u32 checksum(const u8[] data) {
    return crc32_update(0, data);
}
```

Não há `unsafe` na chamada. A afirmação mudou de lugar: cada linha do arquivo de descrição é uma assinatura sua, do mesmo valor de um `unsafe`, e aparece em `grizzly check --unsafe`. A diferença é que ela é feita uma vez por função, e não uma vez por chamada, e quem usa a biblioteca não tem como passar um tamanho errado ou esquecer de liberar.

Uma função sem descrição continua disponível, como função `unsafe`, e também uma em que sobrou um ponteiro sem descrição. Uma descrição de uma função ou de um parâmetro que o cabeçalho não tem é o erro `E0306`, na linha dela. É o que avisa quando uma versão nova da biblioteca mudou a função.

Vale saber o limite. A descrição torna segura a fronteira, e não o interior. Um defeito dentro da biblioteca C continua sendo um defeito de C. As conferências de Grizzly dependem de informações que o código C não tem, sobre donos, tamanhos e tempos de vida, e por isso nenhuma ferramenta transforma sozinha uma biblioteca C em código conferido. O que os testes oferecem é rodar o C com os detectores de erro de memória ligados, como no Capítulo 20.

### Sendo chamado por C

O caminho contrário usa um atributo. `@export` dá a uma função o nome que o C vai enxergar:

```c,grizzly
@export("grz_checksum")
pub u32 checksum_for_c(Ptr<u8> data, usize len) {
    ...
}
```

O nome precisa ser um nome válido em C, e um só no programa inteiro. Uma struct que só aparece ali pode ficar privada, porque quem a usa é o C.

Uma função exportada só usa, nos parâmetros e no resultado, o que o C entende: números, `bool`, `Ptr<T>`, `Ptr<T>?` e structs feitas deles. Slices, opcionais de structs e erros não atravessam a fronteira, e o compilador avisa:

**Não compila**

```c,grizzly
@export("grz_checksum")
pub u32 checksum(const u8[] data) {
    ...
}
```

```console
error[E0805]: `const u8[]` does not exist in C
 --> checksum.grz:2:18
  |
2 | pub u32 checksum(const u8[] data) {
  |                  ^^^^^^^^^^^^^^^
  help: receive a `Ptr<const u8>` and a `usize`
```

Um nulo que o C entrega a um parâmetro `Ptr<T>` é um trap `contract`. Se o nulo é um valor esperado, o parâmetro é um `Ptr<T>?`.

O nome de uma função exportada também serve onde uma função C pede um ponteiro para função. É o caso de `qsort`, que chama de volta quem sabe comparar:

```c,grizzly
import std.c;
import std.io;
import std.pointer: Ptr;
import c "stdlib.h" as stdlib;

void main() {
    u32[4] numbers = { 30, 10, 40, 20 };
    unsafe stdlib.qsort(Ptr.to(&numbers).cast<void>(), numbers.len(), u32.size, by_value);
    io.println("{} {} {} {}", numbers[0], numbers[1], numbers[2], numbers[3]);
}

@export("by_value")
pub c.int by_value(Ptr<const void> a, Ptr<const void> b) {
    u32 left = unsafe a.cast<const u32>().read();
    u32 right = unsafe b.cast<const u32>().read();
    if (left == right) {
        return 0;
    }
    if (left < right) {
        return -1;
    }
    return 1;
}
```

```console
$ grizzly run sort.grz
10 20 30 40
```

A `by_value` tem os tipos que o C usa na chamada. Dar outra função é o erro `E0201`, e dar uma que não é exportada, ou uma closure, é o `E0805`.

O C está no meio da própria chamada enquanto a função exportada roda, e isso traz três regras. Ela não pode esperar por uma tarefa, um canal ou um tempo, como a `on_trap` do Capítulo 12: é o erro `E0803`. E um trap dentro dela encerra o programa inteiro, mesmo numa tarefa de um grupo de `task.supervised`, porque não há como tirar o C do meio do que ele fazia. A terceira é sobre threads: algumas bibliotecas em C criam as suas, e chamam de volta a partir delas. O que o seu programa guarda não é protegido contra uma thread que ele não conhece, e por isso essa chamada é um trap `contract`.

### Uma biblioteca para outros programas

`grizzly build --lib`, num pacote com `src/lib.grz`, escreve três arquivos na pasta `build`:

| Arquivo | Para quem |
| --- | --- |
| `checksum.h` | O cabeçalho, com as funções exportadas e a documentação de cada uma |
| `libchecksum.a`, ou `checksum.lib` no Windows | Um projeto em C, que a junta ao programa |
| `libchecksum.so`, `.dylib` no macOS ou `checksum.dll` no Windows | Python e as outras linguagens, que a abrem enquanto rodam |

É assim que Grizzly entra num projeto C que já existe: um módulo de cada vez, a começar pelo que mais dá defeito. No Makefile, a biblioteca entra como qualquer outra. Em Python, bastam duas linhas:

```python
import ctypes

lib = ctypes.CDLL("build/libchecksum.so")
print(lib.grz_checksum(b"hello", ctypes.c_size_t(5)))
```

Só os nomes exportados são visíveis de fora. Um pacote sem nenhum `@export` não tem o que oferecer, e o comando termina com um erro.

Para um chip, o comando gera o cabeçalho e o `.a`, em `build/esp32s3` ou na pasta com o nome do seu chip. Quem dá a partida no chip é o programa em C, e é ele quem sabe para onde vai uma mensagem. Por isso, ali um trap para o chip em silêncio, a não ser que o programa defina as duas funções que o cabeçalho declara no final: `grz_board_write`, que recebe os bytes da mensagem, e `grz_board_halt`, que decide o que fazer depois dela. No ATmega328P, em que um trap é só um número, existe apenas a segunda.

Uma biblioteca vive no processo de outro programa, e três regras vêm daí:

- **Um trap encerra o processo inteiro**, depois da mensagem, como num programa seu. Continuar com uma conferência que falhou seria pior. A função `on_trap`, em `src/lib.grz`, roda antes. Uma falha que quem chama pode tratar deve ser um valor devolvido, e não um trap.
- **Uma thread de cada vez.** Uma segunda que entra na biblioteca enquanto a primeira está dentro é um trap `contract`. Se o programa em C tem várias threads, a trava fica com ele.
- **Sem tarefas.** O escalonador do Capítulo 26 pertence à `main`, e uma biblioteca não tem uma. Usar `std.task`, `std.sync` ou `std.time` nela é o erro `E0305`.

## Resumo

- A linguagem e a biblioteca padrão servem a todo hardware. O que é de um chip fica no pacote de alvo, que também ajusta o tamanho das garantias a chips pequenos.
- `unsafe` vai antes de uma expressão e é a sua assinatura para um fato que o compilador não pode conferir. Ele permite chamar funções `unsafe`, seguir ponteiros crus e chamar C, e não desliga nenhuma conferência.
- `grizzly check --unsafe` lista todos os `unsafe` do programa e das dependências, e um pacote precisa declarar que os contém.
- `Ptr<T>` é o ponteiro cru, da biblioteca. Nunca é nulo, e só ler e escrever por ele exige `unsafe`.
- `@as` e `@bits` descrevem campos de bits com posição fixa. Cada campo tem a faixa da sua largura, e por isso não há tipos como `u3`. `@packed`, `@align` e `@at` controlam o formato de uma struct, e `T.size` e `T.align` o informam.
- Um tratador de interrupção é um valor com `task.Handler`, entregue a um grupo. Ele segue as regras das tarefas e nunca pode esperar. Quando todas as tarefas esperam, o processador dorme.
- `Critical<T>` protege dados divididos com um tratador.
- Uma espera por hardware tem limite, com `hardware.wait_until`, e o cão de guarda é a última defesa.
- `hardware.Loan` empresta um buffer ao chip. Enquanto o empréstimo existe o buffer não pode ser usado, e ele precisa terminar em `wait` ou `cancel`.
- Um pacote de alvo traz a partida, o mapa de memória, as interrupções e os periféricos de um chip, e cumpre as interfaces que a biblioteca pede a um chip, a começar por `hardware.Chip`.
- `std.vector` faz a mesma conta sobre vários números de uma vez, com o mesmo resultado em todo processador. `--cpu` compila para um processador mais novo.
- `std.quant` guarda números em 16 bits ou menos, e as contas são feitas em tipos maiores.
- `forbid` no arquivo de projeto proíbe ao pacote recursão, alocador, números com vírgula, `panic` ou qualquer trap, e o compilador confere. `@no_traps` faz isso numa função.
- `import c "arquivo.h"` lê um cabeçalho C, e as funções dele são `unsafe`. Um arquivo `.bind.toml` descreve o que o cabeçalho não diz, e o compilador gera funções seguras.
- `@export` oferece uma função ao C, também como a função que o C chama de volta. `grizzly build --lib` gera a biblioteca e o cabeçalho, para C e para as outras linguagens.

O Capítulo 31 volta à prática: um mesmo programa que roda no computador e no microcontrolador, com as partes que mudam de um para o outro escolhidas na compilação.
