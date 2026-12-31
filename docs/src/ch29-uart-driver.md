# Um driver de UART

> **Onde estamos** · [Parte V: Até o metal](parte-5.md) · Capítulo 29 de 35 · prática
>
> **O projeto até aqui.** No computador, o condutor já opera o aparelho a pedido de um modelo de linguagem ([Capítulo 27](ch27-counter-server.md)). Nada rodou ainda na placa.
>
> **Neste capítulo.** Você escreve o `uart-driver`, o código que põe para funcionar a porta serial da placa. É por ela que os comandos vão chegar ao aparelho. Sem a placa, o programa roda num emulador.
>
> **Depois.** O [Capítulo 30](ch30-baixo-nivel.md) explica o `unsafe`, os registradores e as interrupções. No [Capítulo 33](ch33-biblioteca.md) o aparelho parte deste driver para atender a comandos.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. Um *pino* é um contato de metal da placa, onde se liga um fio do circuito. Uma *interrupção* é o aviso com que o chip para o programa, chama uma função dele e depois devolve o controle. Um *emulador* é um programa que imita a placa no computador. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte V](parte-5.md).

Chegou a hora de o aparelho ir para a placa. Até aqui os seus programas rodaram sobre um sistema operacional, que cuidou do teclado, da tela e dos arquivos. Num microcontrolador não há nada disso. O programa é a única coisa rodando, e para escrever uma letra ele precisa conversar diretamente com o chip.

Nesta prática você vai escrever um **driver**: o código que controla um periférico. O periférico é a UART, a porta serial, que envia e recebe bytes por dois fios. É o `println` do mundo embarcado, e costuma ser a primeira coisa que se põe para funcionar numa placa nova. Para o aparelho ela é mais do que isso: é por esses dois fios que os comandos do condutor chegam e as respostas voltam.

É também onde você encontra a palavra `unsafe` pela primeira vez. O Capítulo 30 explica tudo o que ela abrange.

## A placa

O exemplo usa um ESP32-S3, numa placa de desenvolvimento como a ESP32-S3-DevKitC, que é barata e fácil de achar. Ligue o cabo na entrada USB marcada como UART, que leva a porta serial 0 do chip até o computador. Você não precisa ter a placa: sem ela, o comando `grizzly` roda o programa num emulador.

Crie o pacote e diga para que chip ele é compilado, no `grizzly.toml`:

```console
$ grizzly new uart-driver
```

```toml
[package]
name = "uart-driver"
version = "0.1.0"
unsafe = true

[build]
target = "esp32s3"
```

Com um `target` no arquivo de projeto, `grizzly build` gera o programa para o chip, e `grizzly run` o roda no emulador. Com uma placa ligada ao computador, diga em que porta ela está, como em `grizzly run --port COM3`, e o comando grava o programa nela. Sem `--port`, nenhuma placa é tocada.

Na primeira vez, o comando pergunta se pode baixar o compilador C do chip e o emulador. O `unsafe = true` avisa que este pacote contém a palavra `unsafe`, que você vai encontrar daqui a pouco.

O nome em `target` indica um **pacote de alvo**. Os do ESP32-S3 e do Arduino Uno vêm com o Grizzly, como a biblioteca padrão. É o pacote de alvo que conhece o chip: o código de partida, a tabela de interrupções, a troca de tarefas e a forma de carregar o programa ou de emulá-lo. A linguagem e a biblioteca padrão não sabem nada sobre o ESP32-S3. O que você vai usar delas neste capítulo serve do mesmo jeito para um ESP32, para um chip RISC-V ou para o driver de uma placa de rede num computador.

A biblioteca padrão é a mesma em todo alvo, como o Capítulo 14 adiantou. Num alvo sem sistema operacional, os módulos que dependem de um, como `std.io` e `std.fs`, não estão disponíveis, e usá-los é um erro de compilação. Não há tela onde escrever. É essa falta que você vai resolver.

## O que é um registrador

Um periférico é controlado por **registradores**: posições de memória em endereços fixos, que não guardam dados do programa. Escrever num registrador é dar uma ordem ao chip, e ler é perguntar algo a ele. O manual do chip lista os endereços e o significado de cada bit.

Para a porta serial 0 do ESP32-S3, que o manual chama de UART0, os registradores começam no endereço `0x6000_0000`. São mais de trinta, e este capítulo usa quatro:

| Deslocamento | Nome no manual | Para que serve |
| --- | --- | --- |
| `0x00` | FIFO | Dado. Escrever põe um byte na fila de envio, e ler tira um byte da fila de recepção |
| `0x14` | CLKDIV | Velocidade, como um divisor do relógio da porta |
| `0x1C` | STATUS | Estado. Os bits 0 a 9 dizem quantos bytes recebidos esperam, e os bits 16 a 25 quantos esperam o envio |
| `0x78` | CLK_CONF | Relógio. Os bits 20 e 21 escolhem de onde ele vem |

A porta tem duas filas de 128 bytes dentro do chip, uma para cada sentido. O programa conversa com as filas, e o chip cuida de pôr e tirar os bits do fio.

Em C, o caminho habitual é transformar o número num ponteiro:

```c
*(volatile uint32_t *)0x60000000 = 'A';
```

A linha funciona, e não dá garantia nenhuma. O compilador aceita qualquer número ali. Um dígito trocado escreve em outro periférico, ou num pedaço da memória do programa, e nada avisa.

## Descrevendo o periférico

Em Grizzly, um periférico é uma struct comum, cujos campos são registradores. Os tipos vêm do módulo `std.hardware`, da biblioteca padrão. Crie `uart.grz`:

```c,grizzly
import std.hardware: ReadReg, Reg;

pub struct Uart {
    @at(0x00) Reg<u32> data;
    @at(0x14) Reg<u32> divider;
    @at(0x1C) ReadReg<u32> status;
    @at(0x78) Reg<u32> clock;
}
```

Um `Reg<u32>` é um registrador de 32 bits, com dois métodos: `read()` e `write(value)`. Um `ReadReg<u32>` só tem `read()`. Não há outra forma de mexer num registrador, e por isso cada acesso ao hardware aparece no código, com nome.

`@at` é um **atributo**: uma anotação que começa com `@` e diz ao compilador algo sobre o que vem a seguir. `@at(0x14)` põe o campo a 20 bytes do começo da struct. Você copia os deslocamentos do manual, sem depender da ordem dos campos nem contar os espaços entre eles. O compilador confere o que pode:

**Não compila**

```c,grizzly
import std.hardware: ReadReg, Reg;

pub struct Uart {
    @at(0x00) Reg<u32> data;
    @at(0x14) Reg<u32> divider;
    @at(0x14) ReadReg<u32> status;
    @at(0x78) Reg<u32> clock;
}
```

```console
error[E0802]: `status` overlaps `divider`: both are at offset 0x14
 --> uart.grz:6:9
  |
6 |     @at(0x14) ReadReg<u32> status;
  |         ^^^^ second field at this offset
  note: `divider` was placed at 0x14 on line 5
```

O atributo não é exclusivo de periféricos. Ele serve a qualquer struct cujo formato é ditado por algo de fora do programa, como o cabeçalho de um arquivo ou de um pacote de rede.

A struct descreve o formato de uma porta serial, e não diz onde ela está. O chip tem três portas iguais em endereços diferentes, e a mesma `Uart` serve para todas.

## Uma referência para um endereço

Falta ligar a descrição ao endereço. Uma `Uart` não pode ser criada como um valor comum: um registrador não tem valor zerado, e a porta serial não mora numa variável. O que o programa precisa é de uma referência para a `Uart` que já existe dentro do chip.

Quem entrega essa referência é a função `hardware.at`. Tente usá-la em `main.grz`:

**Não compila**

```c,grizzly
import std.hardware;
import uart: Uart;

void main() {
    ref Uart serial = hardware.at(0x6000_0000);

    while (true) {
    }
}
```

```console
error[E0801]: `hardware.at` is an unsafe function, and this call is not marked
 --> main.grz:5:23
  |
5 |     ref Uart serial = hardware.at(0x6000_0000);
  |                       ^^^^^^^^^^^ the compiler cannot check that a `Uart` lives at this address
  help: write `unsafe hardware.at(0x6000_0000)`, after checking the address in the chip's manual
```

O Capítulo 6 prometeu que toda referência aponta para um valor que existe. `hardware.at` é o lugar em que o compilador não consegue cumprir a promessa sozinho: ele não tem como saber o que há no endereço `0x6000_0000`. Essa informação vem do manual do chip, e só você pode conferi-la. A palavra `unsafe` é a sua assinatura: **eu conferi, e respondo por isso.**

```c,grizzly
    ref Uart serial = unsafe hardware.at(0x6000_0000);
```

Essa é a função do `unsafe` em Grizzly. Ele não desliga conferências. Ele marca os poucos lugares em que uma garantia vem de você, e não do compilador. Quando algo estranho acontecer na memória, são esses os lugares a reler.

Ao assinar esta linha você garante duas coisas: que naquele endereço há uma porta serial com esse formato, e que nenhum outro trecho do programa vai pedir uma referência para o mesmo endereço. Na segunda o compilador ajuda: quando o endereço é uma constante, como aqui, dois pedidos pelo mesmo endereço no programa são um erro de compilação.

### Uma referência numa variável

Quase todas as referências até aqui foram criadas com `&` e entregues na hora a uma função. `ref Uart serial` é uma variável local que guarda uma referência, como você viu no Capítulo 6. Ela segue as regras de um parâmetro `ref`: enquanto estiver em uso, é o único caminho para alterar o valor.

A partir desta linha, `serial` é uma referência como qualquer outra, e tudo o que você fizer com ela é conferido.

## O primeiro byte

O driver são métodos da struct, em `uart.grz`, sem nenhum `unsafe`:

```c,grizzly
import std.hardware: ReadReg, Reg;

const u32 FIFO_SIZE = 128;

const u8 RX_COUNT = 0;
const u8 TX_COUNT = 16;
const u8 COUNT_BITS = 10;

const u8 CLOCK_SOURCE = 20;
const u32 CRYSTAL = 3;

pub struct Uart {
    @at(0x00) Reg<u32> data;
    @at(0x14) Reg<u32> divider;
    @at(0x1C) ReadReg<u32> status;
    @at(0x78) Reg<u32> clock;

    pub void init(ref Self uart, u32 clock_hz, u32 rate) {
        u32 clock = uart.clock.read();
        clock = clock.with_field(CLOCK_SOURCE, 2, CRYSTAL);
        uart.clock.write(clock);

        uart.divider.write(clock_hz / rate);
    }

    pub void write_byte(ref Self uart, u8 byte) {
        while (uart.status.read().field(TX_COUNT, COUNT_BITS) >= FIFO_SIZE) {
        }
        uart.data.write(byte);
    }
}
```

As posições dos bits têm nome, em constantes, e os grupos de bits são lidos e alterados com os métodos do Capítulo 4, `field` e `with_field`.

`init` escolhe o cristal da placa como relógio da porta e grava o divisor que dá a velocidade pedida. A alteração do relógio tem uma forma que você vai ver sempre: ler, mudar os bits que interessam, gravar. Os outros bits do registrador têm outras funções, e precisam continuar como estavam. `write_byte` espera haver lugar na fila de envio, e então escreve o byte no registrador de dados. O `while` de corpo vazio é uma **espera ocupada**: o programa fica perguntando até a resposta mudar. Num computador isso seria desperdício. Aqui, por enquanto, não há mais nada para fazer.

Em C, um laço desses tem uma armadilha conhecida. Se o registrador não for declarado `volatile`, o compilador conclui que o valor não muda, lê uma vez só, e o laço nunca termina. Com `Reg` não existe essa escolha: toda chamada a `read()` é uma leitura de verdade.

O laço tem um defeito que fica para depois: se o chip nunca responder, ele gira para sempre. O Capítulo 30 mostra a espera com limite.

### Ligando a placa

Falta uma etapa que todo chip moderno exige. Para economizar energia, um periférico só funciona depois que o seu relógio é ligado, e cada pino serve a várias funções, das quais uma precisa ser escolhida. Um módulo `board.grz` cuida disso, com mais dois periféricos:

```c,grizzly
import std.hardware: Reg;

struct System {
    @at(0x18) Reg<u32> clock_enable;
}

struct PinMux {
    @at(0xB0) Reg<u32> pin_43;
    @at(0xB4) Reg<u32> pin_44;
}

const u8 UART0_CLOCK = 2;
const u8 PIN_FUNCTION = 12;
const u8 PIN_INPUT = 9;

pub const usize UART0 = 0x6000_0000;
pub const u32 CLOCK_HZ = 40_000_000;

pub void init() {
    ref System system = unsafe hardware.at(0x600C_0000);
    ref PinMux mux = unsafe hardware.at(0x6000_9000);

    u32 enable = system.clock_enable.read();
    enable = enable.with_bit(UART0_CLOCK, true);
    system.clock_enable.write(enable);

    u32 tx = mux.pin_43.read();
    tx = tx.with_field(PIN_FUNCTION, 3, 0);
    mux.pin_43.write(tx);

    u32 rx = mux.pin_44.read();
    rx = rx.with_field(PIN_FUNCTION, 3, 0);
    rx = rx.with_bit(PIN_INPUT, true);
    mux.pin_44.write(rx);
}
```

Destes dois periféricos o programa só usa um ou dois registradores de cada, e as structs descrevem só esses. `@at` dispensa declarar os outros.

`init` liga o relógio da porta serial, e entrega a ela os pinos 43 e 44, que nesta placa são o envio e a recepção. A função de um pino ocupa 3 bits a partir do bit 12 do registrador dele, e o valor 0 vem do manual. O pino de recepção também é marcado como entrada.

Neste chip, a porta 0 já nasce pronta, porque o programa gravado na fábrica a usa para as mensagens de partida. O módulo faz tudo assim mesmo: o programa não depende do que rodou antes dele, e as outras duas portas do chip pedem exatamente estes passos.

Agora a `main`:

```c,grizzly
import std.hardware;
import board;
import uart: Uart;

void main() {
    board.init();
    ref Uart serial = unsafe hardware.at(board.UART0);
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

O comando mostra no terminal o que sai pela porta serial, venha ela da placa ou do emulador. Uma letra parece pouco, e é o passo mais difícil de qualquer placa nova: relógio, pinos, velocidade e porta precisam estar todos certos para que ela apareça.

A `main` termina num laço sem fim. Num microcontrolador não existe para onde voltar, e o compilador exige que a `main` de um alvo sem sistema operacional nunca retorne. Pela mesma razão, ela não recebe argumentos nem devolve um erro.

Um trap também não tem para onde sair. No ESP32-S3 ele escreve o tipo, o arquivo e a linha na porta serial 0, e o chip para ali. No emulador, o `grizzly run` termina nessa hora.

## Textos

Um `str` é uma sequência de bytes, e enviá-lo é enviar um de cada vez. Acrescente dois métodos à struct:

```c,grizzly
    pub void write(ref Self uart, str text) {
        for (byte in text) {
            uart.write_byte(byte);
        }
    }

    pub u8? read_byte(ref Self uart) {
        if (uart.status.read().field(RX_COUNT, COUNT_BITS) == 0) {
            return none;
        }
        return u8.wrap(uart.data.read());
    }
```

`read_byte` não espera. Se há um byte na fila de recepção, ela o entrega, e se não há, devolve `none`. A decisão de esperar ou fazer outra coisa fica com quem chama. O registrador de dados tem 32 bits e o byte recebido está nos 8 de baixo, e `u8.wrap` fica com eles.

## Eco

Com envio e recepção, o programa pode responder ao que você digita:

```c,grizzly
import std.hardware;
import board;
import uart: Uart;

void main() {
    board.init();
    ref Uart serial = unsafe hardware.at(board.UART0);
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

O que você digita no terminal entra pela porta serial, o programa lê cada byte e o envia de volta, e é esse eco que aparece na tela.

O laço pergunta sem parar se chegou algo. Funciona, e tem dois problemas: o processador nunca descansa, e um byte que chegue enquanto o programa está ocupado com outra coisa pode se perder. A solução são as interrupções, em que o chip avisa o programa, e elas estão no Capítulo 30.

## O que os tipos impedem

O registrador de estado foi declarado como `ReadReg`. Tente escrever nele:

**Não compila**

```c,grizzly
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
  note: declared as `ReadReg<u32> status` on line 15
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

- Troque `TX_COUNT` de 16 para 30. O que o compilador diz? E com 15, o que acontece ao rodar?
- Troque `CLOCK_HZ` para `80_000_000`. O programa compila? O que aparece no terminal, e por quê?
- Tente criar uma porta serial com `Uart fake = {};`. Que erro aparece? É um que você viu no Capítulo 22.
- A UART1 do mesmo chip fica em `0x6001_0000`, e o relógio dela é o bit 5. O que é preciso escrever para usá-la? Quanto do driver você precisou repetir?
- Escreva o método `write_line`, que envia o texto e depois `"\r\n"`.
- Monte uma linha num `Text<32>` até chegar um `'\n'`, e responda com o tamanho dela. Você vai precisar de `format`, do Capítulo 16.

## O que você fez

Neste capítulo você:

- pôs para funcionar a porta serial por onde o aparelho vai receber os comandos;
- compilou um programa para um microcontrolador e o rodou na placa ou num emulador;
- descreveu um periférico como uma struct de registradores, com os deslocamentos dados por `@at`;
- obteve uma referência para um endereço com `unsafe hardware.at`, afirmando o que só o manual confirma;
- guardou uma referência numa variável local;
- leu e escreveu registradores com `read` e `write`, e bits com `bit`, `with_bit` e `with_field`;
- viu o compilador recusar campos sobrepostos e a escrita num registrador de leitura;
- escreveu um driver de porta serial sem nenhum `unsafe` fora das três linhas que afirmam endereços.

O Capítulo 30 explica o baixo nível por inteiro: o que mais o `unsafe` permite e o que ele continua proibindo, campos de bits com nome, o formato das structs na memória, as interrupções, e como chamar código C e ser chamado por ele.
