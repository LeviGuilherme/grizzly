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

Num alvo sem sistema operacional, o módulo `std.io` não existe. Não há tela onde escrever. É essa falta que você vai resolver.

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

Em Grizzly, um número não vira referência. O Capítulo 6 prometeu que toda referência aponta para um valor que existe, e essa promessa não sobreviveria. O que a linguagem oferece é uma declaração.

## Declarando o periférico

Crie `uart.grz` e descreva os registradores como o manual os descreve:

**Não compila**

```c
device Usart1 at 0x4001_3800 {
    ReadReg<u32> status at 0x00;
    Reg<u32> data at 0x04;
    Reg<u32> baud at 0x08;
    Reg<u32> control at 0x0C;
}
```

```console
error[E0801]: a `device` declaration must be marked `unsafe`
 --> uart.grz:1:1
  |
1 | device Usart1 at 0x4001_3800 {
  | ^^^^^^ the compiler cannot check that address 0x4001_3800 holds these registers
  help: write `unsafe device Usart1 at 0x4001_3800`, after checking the address in the chip's manual
```

O compilador não tem como saber o que há no endereço `0x4001_3800`. Essa informação vem do manual do chip, e só você pode conferi-la. A palavra `unsafe` é a sua assinatura: **eu conferi, e respondo por isso.**

```c
unsafe device Usart1 at 0x4001_3800 {
```

Essa é a função do `unsafe` em Grizzly. Ele não desliga conferências. Ele marca os poucos lugares em que uma garantia vem de você, e não do compilador. Quando algo estranho acontecer na memória, são esses os lugares a reler.

O resto da declaração o compilador confere. Cada registrador tem o seu deslocamento escrito, copiado do manual, e dois registradores no mesmo lugar são um erro:

**Não compila**

```c
unsafe device Usart1 at 0x4001_3800 {
    ReadReg<u32> status at 0x00;
    Reg<u32> data at 0x04;
    Reg<u32> baud at 0x04;
    Reg<u32> control at 0x0C;
}
```

```console
error[E0802]: `baud` overlaps `data`: both are at offset 0x04
 --> uart.grz:4:22
  |
4 |     Reg<u32> baud at 0x04;
  |                      ^^^^ second register at this offset
  note: `data` was declared at 0x04 on line 3
```

Um `Reg<u32>` é um registrador de 32 bits, com dois métodos: `read()` e `write(value)`. Um `ReadReg<u32>` só tem `read()`. Não há outra forma de mexer num registrador, e por isso cada acesso ao hardware aparece no código, com nome.

## O primeiro byte

Com o periférico declarado, o resto do driver é código comum, sem nenhum `unsafe`:

```c
unsafe device Usart1 at 0x4001_3800 {
    ReadReg<u32> status at 0x00;
    Reg<u32> data at 0x04;
    Reg<u32> baud at 0x08;
    Reg<u32> control at 0x0C;
}

const u8 RX_READY = 5;
const u8 TX_EMPTY = 7;

const u8 RX_ON = 2;
const u8 TX_ON = 3;
const u8 ENABLE = 13;

pub void init(u32 clock_hz, u32 rate) {
    Usart1.baud.write(clock_hz / rate);

    u32 control = 0;
    control = control.with_bit(RX_ON, true);
    control = control.with_bit(TX_ON, true);
    control = control.with_bit(ENABLE, true);
    Usart1.control.write(control);
}

pub void write_byte(u8 byte) {
    while (!Usart1.status.read().bit(TX_EMPTY)) {
    }
    Usart1.data.write(byte);
}
```

Os bits têm nome, em constantes, e são lidos e alterados com os métodos do Capítulo 4, `bit` e `with_bit`.

`init` grava a velocidade e liga a porta. `write_byte` espera o bit `TX_EMPTY` dizer que há lugar, e então escreve o byte no registrador de dados. O `while` de corpo vazio é uma **espera ocupada**: o programa fica perguntando até a resposta mudar. Num computador isso seria desperdício. Aqui, por enquanto, não há mais nada para fazer.

Em C, um laço desses tem uma armadilha conhecida. Se o registrador não for declarado `volatile`, o compilador conclui que o valor não muda, lê uma vez só, e o laço nunca termina. Com `Reg` não existe essa escolha: toda chamada a `read()` é uma leitura de verdade.

### Ligando a placa

Falta uma etapa que todo chip moderno exige. Para economizar energia, os periféricos nascem desligados, e os pinos nascem sem função. Um módulo `board.grz` cuida disso, com mais dois periféricos:

```c
unsafe device Rcc at 0x4002_1000 {
    Reg<u32> apb2_enable at 0x18;
}

unsafe device GpioA at 0x4001_0800 {
    Reg<u32> config_high at 0x04;
}

const u8 GPIOA_CLOCK = 2;
const u8 USART1_CLOCK = 14;

pub const u32 CLOCK_HZ = 8_000_000;

pub void init() {
    u32 enable = Rcc.apb2_enable.read();
    enable = enable.with_bit(GPIOA_CLOCK, true);
    enable = enable.with_bit(USART1_CLOCK, true);
    Rcc.apb2_enable.write(enable);

    u32 pins = GpioA.config_high.read();
    pins = pins.with_field(4, 4, 0b1011);
    GpioA.config_high.write(pins);
}
```

`init` liga o relógio da porta serial e o do grupo de pinos A, e configura o pino 9 como saída da porta serial. O pino 9 ocupa 4 bits a partir do bit 4 do registrador, e o valor `0b1011` vem do manual. É o `with_field` do Capítulo 4.

Repare na forma das duas alterações: ler, mudar os bits que interessam, gravar. Os outros bits do registrador pertencem a outros pinos e a outros periféricos, e precisam continuar como estavam.

Agora a `main`:

```c
import board;
import uart;

void main() {
    board.init();
    uart.init(board.CLOCK_HZ, 115_200);
    uart.write_byte('A');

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

Um `str` é uma sequência de bytes, e enviá-lo é enviar um de cada vez. Acrescente a `uart.grz`:

```c

pub void write(str text) {
    for (byte in text) {
        write_byte(byte);
    }
}

pub u8? read_byte() {
    if (!Usart1.status.read().bit(RX_READY)) {
        return none;
    }
    return u8.wrap(Usart1.data.read());
}
```

`read_byte` não espera. Se há um byte, ela o entrega, e se não há, devolve `none`. A decisão de esperar ou fazer outra coisa fica com quem chama. O registrador de dados tem 32 bits e o byte recebido está nos 8 de baixo, e `u8.wrap` fica com eles.

## Eco

Com envio e recepção, o programa pode responder ao que você digita:

```c
import board;
import uart;

void main() {
    board.init();
    uart.init(board.CLOCK_HZ, 115_200);
    uart.write("Grizzly pronto\n");

    while (true) {
        if (uart.read_byte() is some byte) {
            uart.write_byte(byte);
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

## O que o tipo impede

O registrador de estado foi declarado como `ReadReg`. Tente escrever nele:

**Não compila**

```c
pub void clear() {
    Usart1.status.write(0);
}
```

```console
error[E0205]: `status` is a `ReadReg<u32>`, which can only be read
 --> uart.grz:46:19
   |
46 |     Usart1.status.write(0);
   |                   ^^^^^ no `write` on a read-only register
  note: declared as `ReadReg<u32> status at 0x00` on line 2
```

O manual diz quais registradores aceitam escrita, e a declaração guarda essa informação. Um engano que em C só apareceria como um comportamento estranho do chip vira um erro de compilação.

Compare o que cada parte do programa garante:

| Parte | Quem garante |
| --- | --- |
| Os endereços `0x4001_3800`, `0x4002_1000` e `0x4001_0800` | Você, com `unsafe` |
| Os deslocamentos não se sobrepõem | O compilador |
| Só se lê de um registrador de leitura | O compilador |
| Os bits pedidos existem num `u32` | O compilador |
| O significado de cada bit | Você, pelos nomes das constantes |
| Todo o resto do programa | O compilador |

São três palavras `unsafe` no programa inteiro, uma por periférico, e cada uma está ao lado do endereço que ela afirma.

## Para experimentar

- Troque `TX_EMPTY` de 7 para 32. O que o compilador diz? E com 6, o que acontece ao rodar?
- Apague a chamada a `board.init()`. O programa compila? O que aparece no emulador, e numa placa de verdade?
- Escreva `uart.write_line(str text)`, que envia o texto e depois `"\r\n"`.
- Faça o eco devolver as letras em maiúsculas.
- Monte uma linha num `Text<32>` até chegar um `'\n'`, e responda com o tamanho dela. Você vai precisar de `format`, do Capítulo 16.
- Use o `parse` do Capítulo 9 para aceitar os comandos `on` e `off`, e imagine o que falta para acender um LED no pino 8 da porta C.

## O que você fez

Neste capítulo você:

- compilou um programa para um microcontrolador e o rodou num emulador;
- declarou um periférico com `unsafe device`, afirmando um endereço que só o manual confirma;
- leu e escreveu registradores com `read` e `write`, e bits com `bit`, `with_bit` e `with_field`;
- viu o compilador recusar registradores sobrepostos e a escrita num registrador de leitura;
- ligou o relógio e os pinos de um periférico;
- escreveu um driver de porta serial sem nenhum `unsafe` fora das declarações.

O Capítulo 30 explica o baixo nível por inteiro: o que mais o `unsafe` permite e o que ele continua proibindo, campos de bits com nome, o formato das structs na memória, as interrupções, e como chamar código C e ser chamado por ele.
