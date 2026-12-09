# Um driver de UART

Até aqui os seus programas rodaram sobre um sistema operacional, que cuidou do teclado, da tela e dos arquivos. Num microcontrolador não há nada disso. O programa é a única coisa rodando, e para escrever uma letra ele precisa conversar diretamente com o chip.

Nesta prática você vai escrever um **driver**: o código que controla um periférico. O periférico é a UART, a porta serial, que envia e recebe bytes por dois fios. É o `println` do mundo embarcado, e costuma ser a primeira coisa que se põe para funcionar numa placa nova.

É também onde você encontra a palavra `unsafe` pela primeira vez. O Capítulo 30 explica tudo o que ela abrange.

## A placa

O exemplo usa um microcontrolador STM32F100, de uma família muito comum, com núcleo ARM Cortex-M3. Você não precisa ter a placa: o comando `grizzly` roda o programa num emulador.

Crie o pacote e diga para que chip ele é compilado, no `grizzly.toml`:

```console
$ grizzly new uart-driver
```

```toml
[package]
name = "uart-driver"
version = "0.1.0"

[build]
target = "stm32f100rb"
```

Com um `target` no arquivo de projeto, `grizzly build` gera o programa para o chip, e `grizzly run` o carrega na placa, se houver uma conectada, ou no emulador.

O nome em `target` indica um **pacote de alvo**, que o comando `grizzly` baixa como qualquer dependência. É ele que conhece o chip: o código de partida, a tabela de interrupções, a troca de tarefas e a forma de carregar o programa ou de emulá-lo. A linguagem e a biblioteca padrão não sabem nada sobre o STM32. O que você vai usar delas neste capítulo serve do mesmo jeito para um ESP32, para um chip RISC-V ou para o driver de uma placa de rede num computador.

A biblioteca padrão é a mesma em todo alvo, como o Capítulo 14 adiantou. Num alvo sem sistema operacional, os módulos que dependem de um, como `std.io` e `std.fs`, não estão disponíveis, e importá-los é um erro de compilação. Não há tela onde escrever. É essa falta que você vai resolver.

## O que é um registrador

Um periférico é controlado por **registradores**: posições de memória em endereços fixos, que não guardam dados do programa. Escrever num registrador é dar uma ordem ao chip, e ler é perguntar algo a ele. O manual do chip lista os endereços e o significado de cada bit.

Para a porta serial USART1 do STM32F100, o manual diz que os registradores começam no endereço `0x4001_3800`:

| Deslocamento | Nome no manual | Para que serve |
| --- | --- | --- |
| `0x00` | SR | Estado. O bit 5 diz que chegou um byte, e o bit 7 que há lugar para enviar |
| `0x04` | DR | Dado. Escrever envia um byte, e ler entrega o byte recebido |
| `0x08` | BRR | Velocidade, como um divisor do relógio do chip |
| `0x0C` | CR1 | Controle. O bit 13 liga a porta, o 3 liga o envio e o 2 a recepção |

Em C, o caminho habitual é transformar o número num ponteiro:

```c
*(volatile uint32_t *)0x40013804 = 'A';
```

A linha funciona, e não dá garantia nenhuma. O compilador aceita qualquer número ali. Um dígito trocado escreve em outro periférico, ou num pedaço da memória do programa, e nada avisa.

## Descrevendo o periférico

Em Grizzly, um periférico é uma struct comum, cujos campos são registradores. Os tipos vêm do módulo `std.hardware`, da biblioteca padrão. Crie `uart.grz`:

```c
import std.hardware: ReadReg, Reg;

pub struct Usart {
    @at(0x00) ReadReg<u32> status;
    @at(0x04) Reg<u32> data;
    @at(0x08) Reg<u32> baud;
    @at(0x0C) Reg<u32> control;
}
```

Um `Reg<u32>` é um registrador de 32 bits, com dois métodos: `read()` e `write(value)`. Um `ReadReg<u32>` só tem `read()`. Não há outra forma de mexer num registrador, e por isso cada acesso ao hardware aparece no código, com nome.

`@at` é um **atributo**: uma anotação que começa com `@` e diz ao compilador algo sobre o que vem a seguir. `@at(0x08)` põe o campo a 8 bytes do começo da struct. Você copia os deslocamentos do manual, sem depender da ordem dos campos nem contar os espaços entre eles. O compilador confere o que pode:

**Não compila**

```c
import std.hardware: ReadReg, Reg;

pub struct Usart {
    @at(0x00) ReadReg<u32> status;
    @at(0x04) Reg<u32> data;
    @at(0x04) Reg<u32> baud;
    @at(0x0C) Reg<u32> control;
}
```

```console
error[E0802]: `baud` overlaps `data`: both are at offset 0x04
 --> uart.grz:6:9
  |
6 |     @at(0x04) Reg<u32> baud;
  |         ^^^^ second field at this offset
  note: `data` was placed at 0x04 on line 5
```

O atributo não é exclusivo de periféricos. Ele serve a qualquer struct cujo formato é ditado por algo de fora do programa, como o cabeçalho de um arquivo ou de um pacote de rede.

A struct descreve o formato de uma porta serial, e não diz onde ela está. O chip tem três portas iguais em endereços diferentes, e a mesma `Usart` serve para todas.

## Uma referência para um endereço

Falta ligar a descrição ao endereço. Uma `Usart` não pode ser criada como um valor comum: um registrador não tem valor zerado, e a porta serial não mora numa variável. O que o programa precisa é de uma referência para a `Usart` que já existe dentro do chip.

Quem entrega essa referência é a função `hardware.at`. Tente usá-la em `main.grz`:

**Não compila**

```c
import std.hardware;
import uart: Usart;

void main() {
    ref Usart serial = hardware.at(0x4001_3800);

    while (true) {
    }
}
```

```console
error[E0801]: `hardware.at` is an unsafe function, and this call is not marked
 --> main.grz:5:24
  |
5 |     ref Usart serial = hardware.at(0x4001_3800);
  |                        ^^^^^^^^^^^ the compiler cannot check that a `Usart` lives at this address
  help: write `unsafe hardware.at(0x4001_3800)`, after checking the address in the chip's manual
```

O Capítulo 6 prometeu que toda referência aponta para um valor que existe. `hardware.at` é o lugar em que o compilador não consegue cumprir a promessa sozinho: ele não tem como saber o que há no endereço `0x4001_3800`. Essa informação vem do manual do chip, e só você pode conferi-la. A palavra `unsafe` é a sua assinatura: **eu conferi, e respondo por isso.**

```c
    ref Usart serial = unsafe hardware.at(0x4001_3800);
```

Essa é a função do `unsafe` em Grizzly. Ele não desliga conferências. Ele marca os poucos lugares em que uma garantia vem de você, e não do compilador. Quando algo estranho acontecer na memória, são esses os lugares a reler.

Ao assinar esta linha você garante duas coisas: que naquele endereço há uma porta serial com esse formato, e que nenhum outro trecho do programa vai pedir uma referência para o mesmo endereço. Na segunda o compilador ajuda: quando o endereço é uma constante, como aqui, dois pedidos pelo mesmo endereço no programa são um erro de compilação.

### Uma referência numa variável

Esta linha traz mais uma novidade. Até aqui, toda referência era criada com `&` e entregue na hora a uma função. `ref Usart serial` é uma variável local que guarda uma referência. Ela segue as regras de um parâmetro `ref`: enquanto estiver em uso, é o único caminho para alterar o valor.

A partir desta linha, `serial` é uma referência como qualquer outra, e tudo o que você fizer com ela é conferido.

## O primeiro byte

O driver são métodos da struct, em `uart.grz`, sem nenhum `unsafe`:

```c
import std.hardware: ReadReg, Reg;

const u8 RX_READY = 5;
const u8 TX_EMPTY = 7;

const u8 RX_ON = 2;
const u8 TX_ON = 3;
const u8 ENABLE = 13;

pub struct Usart {
    @at(0x00) ReadReg<u32> status;
    @at(0x04) Reg<u32> data;
    @at(0x08) Reg<u32> baud;
    @at(0x0C) Reg<u32> control;

    pub void init(ref Self uart, u32 clock_hz, u32 rate) {
        uart.baud.write(clock_hz / rate);

        u32 control = 0;
        control = control.with_bit(RX_ON, true);
        control = control.with_bit(TX_ON, true);
        control = control.with_bit(ENABLE, true);
        uart.control.write(control);
    }

    pub void write_byte(ref Self uart, u8 byte) {
        while (!uart.status.read().bit(TX_EMPTY)) {
        }
        uart.data.write(byte);
    }
}
```

Os bits têm nome, em constantes, e são lidos e alterados com os métodos do Capítulo 4, `bit` e `with_bit`.

`init` grava a velocidade e liga a porta. `write_byte` espera o bit `TX_EMPTY` dizer que há lugar, e então escreve o byte no registrador de dados. O `while` de corpo vazio é uma **espera ocupada**: o programa fica perguntando até a resposta mudar. Num computador isso seria desperdício. Aqui, por enquanto, não há mais nada para fazer.

Em C, um laço desses tem uma armadilha conhecida. Se o registrador não for declarado `volatile`, o compilador conclui que o valor não muda, lê uma vez só, e o laço nunca termina. Com `Reg` não existe essa escolha: toda chamada a `read()` é uma leitura de verdade.

O laço tem um defeito que fica para depois: se o chip nunca responder, ele gira para sempre. O Capítulo 30 mostra a espera com limite.

### Ligando a placa

Falta uma etapa que todo chip moderno exige. Para economizar energia, os periféricos nascem desligados, e os pinos nascem sem função. Um módulo `board.grz` cuida disso, com mais dois periféricos:

```c
import std.hardware: Reg;

struct Rcc {
    @at(0x18) Reg<u32> apb2_enable;
}

struct Port {
    @at(0x04) Reg<u32> config_high;
}

const u8 PORT_A_CLOCK = 2;
const u8 USART1_CLOCK = 14;

pub const usize USART1 = 0x4001_3800;
pub const u32 CLOCK_HZ = 8_000_000;

pub void init() {
    ref Rcc rcc = unsafe hardware.at(0x4002_1000);
    ref Port port_a = unsafe hardware.at(0x4001_0800);

    u32 enable = rcc.apb2_enable.read();
    enable = enable.with_bit(PORT_A_CLOCK, true);
    enable = enable.with_bit(USART1_CLOCK, true);
    rcc.apb2_enable.write(enable);

    u32 pins = port_a.config_high.read();
    pins = pins.with_field(4, 4, 0b1011);
    port_a.config_high.write(pins);
}
```

Destes dois periféricos o programa só usa um registrador de cada, e as structs descrevem só esses. `@at` dispensa declarar os outros.

`init` liga o relógio da porta serial e o do grupo de pinos A, e configura o pino 9 como saída da porta serial. O pino 9 ocupa 4 bits a partir do bit 4 do registrador, e o valor `0b1011` vem do manual. É o `with_field` do Capítulo 4.

Repare na forma das duas alterações: ler, mudar os bits que interessam, gravar. Os outros bits do registrador pertencem a outros pinos e a outros periféricos, e precisam continuar como estavam.

Agora a `main`:

```c
import std.hardware;
import board;
import uart: Usart;

void main() {
    board.init();
    ref Usart serial = unsafe hardware.at(board.USART1);
    serial.init(board.CLOCK_HZ, 115_200);
    serial.write_byte('A');

    while (true) {
    }
}
```

```console
$ grizzly run uart-driver
A
```

O emulador mostra no terminal o que sai pela porta serial. Uma letra parece pouco, e é o passo mais difícil de qualquer placa nova: relógio, pinos, velocidade e porta precisam estar todos certos para que ela apareça.

A `main` termina num laço sem fim. Num microcontrolador não existe para onde voltar, e o compilador exige que a `main` de um alvo sem sistema operacional nunca retorne.

## Textos

Um `str` é uma sequência de bytes, e enviá-lo é enviar um de cada vez. Acrescente dois métodos à struct:

```c
    pub void write(ref Self uart, str text) {
        for (byte in text) {
            uart.write_byte(byte);
        }
    }

    pub u8? read_byte(ref Self uart) {
        if (!uart.status.read().bit(RX_READY)) {
            return none;
        }
        return u8.wrap(uart.data.read());
    }
```

`read_byte` não espera. Se há um byte, ela o entrega, e se não há, devolve `none`. A decisão de esperar ou fazer outra coisa fica com quem chama. O registrador de dados tem 32 bits e o byte recebido está nos 8 de baixo, e `u8.wrap` fica com eles.

## Eco

Com envio e recepção, o programa pode responder ao que você digita:

```c
import std.hardware;
import board;
import uart: Usart;

void main() {
    board.init();
    ref Usart serial = unsafe hardware.at(board.USART1);
    serial.init(board.CLOCK_HZ, 115_200);
    serial.write("Grizzly pronto\n");

    while (true) {
        if (serial.read_byte() is some byte) {
            serial.write_byte(byte);
        }
    }
}
```

```console
$ grizzly run uart-driver
Grizzly pronto
olá
```

O que você digita no terminal entra pela porta serial do emulador, o programa lê cada byte e o envia de volta, e é esse eco que aparece na tela.

O laço pergunta sem parar se chegou algo. Funciona, e tem dois problemas: o processador nunca descansa, e um byte que chegue enquanto o programa está ocupado com outra coisa pode se perder. A solução são as interrupções, em que o chip avisa o programa, e elas estão no Capítulo 30.

## O que os tipos impedem

O registrador de estado foi declarado como `ReadReg`. Tente escrever nele:

**Não compila**

```c
    pub void clear(ref Self uart) {
        uart.status.write(0);
    }
```

```console
error[E0205]: `status` is a `ReadReg<u32>`, which can only be read
 --> uart.grz:46:21
   |
46 |         uart.status.write(0);
   |                     ^^^^^ no `write` on a read-only register
  note: declared as `ReadReg<u32> status` on line 11
```

O manual diz quais registradores aceitam escrita, e a declaração guarda essa informação. Um engano que em C só apareceria como um comportamento estranho do chip vira um erro de compilação.

Há uma segunda garantia, que você não precisou pedir. `serial` é uma referência de escrita, e as regras do Capítulo 6 valem para ela. Duas tarefas não conseguem escrever na mesma porta ao mesmo tempo, pela mesma razão que não conseguem alterar a mesma variável.

Compare o que cada parte do programa garante:

| Parte | Quem garante |
| --- | --- |
| O que há em cada um dos três endereços | Você, com `unsafe` |
| Cada endereço é pedido uma vez só | O compilador |
| Os campos não se sobrepõem | O compilador |
| Só se lê de um registrador de leitura | O compilador |
| Os bits pedidos existem num `u32` | O compilador |
| Um periférico tem um caminho de escrita só | O compilador |
| O significado de cada bit e de cada deslocamento | Você, copiando do manual |
| Todo o resto do programa | O compilador |

São três palavras `unsafe` no programa inteiro, uma por periférico, e cada uma está ao lado do endereço que ela afirma.

## Na prática, o pacote do chip faz isto por você

Você descreveu três periféricos à mão para ver como a peça funciona. Num projeto de verdade, as descrições vêm prontas. Os fabricantes publicam um arquivo com todos os registradores de cada chip, e os pacotes de alvo trazem as structs geradas a partir dele, com os endereços, os campos de bits e os números das interrupções.

Com um pacote assim, os `unsafe` ficam dentro dele, assinados por quem o mantém e listados por `grizzly check --unsafe`, e o seu programa pede cada periférico por nome. O driver que você escreveu continua igual: ele é feito de métodos sobre uma struct de registradores, venha ela de onde vier.

## Para experimentar

- Troque `TX_EMPTY` de 7 para 32. O que o compilador diz? E com 6, o que acontece ao rodar?
- Apague a chamada a `board.init()`. O programa compila? O que aparece no emulador, e numa placa de verdade?
- Tente criar uma porta serial com `Usart fake = {};`. Que erro aparece? É um que você viu no Capítulo 22.
- A USART2 do mesmo chip fica em `0x4000_4400`. O que é preciso escrever para usá-la? Quanto do driver você precisou repetir?
- Escreva o método `write_line`, que envia o texto e depois `"\r\n"`.
- Monte uma linha num `Text<32>` até chegar um `'\n'`, e responda com o tamanho dela. Você vai precisar de `format`, do Capítulo 16.

## O que você fez

Neste capítulo você:

- compilou um programa para um microcontrolador e o rodou num emulador;
- descreveu um periférico como uma struct de registradores, com os deslocamentos dados por `@at`;
- obteve uma referência para um endereço com `unsafe hardware.at`, afirmando o que só o manual confirma;
- guardou uma referência numa variável local;
- leu e escreveu registradores com `read` e `write`, e bits com `bit`, `with_bit` e `with_field`;
- viu o compilador recusar campos sobrepostos e a escrita num registrador de leitura;
- escreveu um driver de porta serial sem nenhum `unsafe` fora das três linhas que afirmam endereços.

O Capítulo 30 explica o baixo nível por inteiro: o que mais o `unsafe` permite e o que ele continua proibindo, campos de bits com nome, o formato das structs na memória, as interrupções, e como chamar código C e ser chamado por ele.
