# Baixo nível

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

```c
    ref Usart serial = unsafe hardware.at(0x4001_3800);
```

Ela permite exatamente três coisas:

| Com `unsafe` você pode | Exemplo |
| --- | --- |
| Chamar uma função declarada `unsafe` | `unsafe hardware.at(address)` |
| Ler e escrever por um ponteiro cru | `unsafe pointer.read()` |
| Chamar uma função C | `unsafe crc32_update(0, data, len)` |

E não desliga nada. Dentro de uma expressão `unsafe`, as contas continuam conferidas, as posições de arrays continuam conferidas, as regras das referências continuam valendo. Quem vem do Rust conhece a ideia. Quem vem do C pode pensar assim: em C o programa inteiro é `unsafe`, e aqui são algumas linhas, que dá para listar.

Uma função sua pode exigir a assinatura de quem a chama. Basta declará-la `unsafe` e dizer, num comentário, o que precisa ser verdade:

```c
// O endereço precisa conter um valor do tipo T, e ser pedido uma vez só.
pub unsafe ref T at<T>(usize address) {
    ...
}
```

O desenho recomendado é o do Capítulo 29: uma linha `unsafe` no ponto em que o fato é afirmado, e código comum em volta. Uma função que usa `unsafe` por dentro e garante sozinha que tudo está certo não precisa ser `unsafe` para quem a chama.

### Onde estão os `unsafe` de um programa

```console
$ grizzly check --unsafe uart-driver
board.grz:18   unsafe hardware.at(0x4002_1000)
board.grz:19   unsafe hardware.at(0x4001_0800)
main.grz:7     unsafe hardware.at(board.USART1)

3 unsafe expressions in 1 package
```

A lista inclui as dependências. Um pacote só pode conter `unsafe` se declarar isso no seu `grizzly.toml`, com `unsafe = true` na seção `[package]`, e a lista mostra quais pacotes do seu programa fizeram essa declaração. Uma biblioteca de formatação de texto que passe a ter `unsafe` numa versão nova aparece ali.

Os testes têm um modo que acompanha cada ponteiro cru e acusa o uso errado no momento em que acontece:

```console
$ grizzly test uart-driver --checked
```

## Ponteiros crus

Uma referência tem garantias: aponta para um valor que existe, e respeita as duas regras. Um **ponteiro cru** é só um endereço com um tipo. Ele existe para os casos em que as garantias não podem ser provadas, e é um tipo da biblioteca, `Ptr<T>`, do módulo `std.pointer`.

| Operação | O que faz | Exige `unsafe` |
| --- | --- | --- |
| `Ptr.to(place)` | Um ponteiro para uma variável, ou para o começo de um slice | Não |
| `Ptr.at(address)` | Um ponteiro para um endereço | Não |
| `p.address()` | O endereço, como `usize` | Não |
| `p.offset(n)` | Um ponteiro `n` elementos adiante | Não |
| `p.read()` | O valor apontado | Sim |
| `p.write(value)` | Grava no lugar apontado | Sim |

Criar e mover um ponteiro é inofensivo. O risco está em seguir o ponteiro, e é só ali que a assinatura é exigida.

Um `Ptr<T>` nunca é nulo. Um ponteiro que pode faltar é um `Ptr<T>?`, e o compilador exige a conferência antes do uso, como para qualquer opcional. O ponteiro nulo do C chega a Grizzly como `none`.

Você raramente vai escrever `Ptr` num programa. Ele aparece em três lugares: na conversa com código C, dentro da biblioteca, onde as coleções e os alocadores são construídos, e em drivers que recebem endereços do hardware.

## Bits com nome

No Capítulo 29, os bits dos registradores eram constantes soltas, usadas com `bit` e `with_bit`. Funciona, e deixa um engano possível: usar a constante de um registrador em outro. Um registrador de bits pode ser descrito como uma struct:

```c
@as(u32)
struct Status {
    @bits(5, 1) bool rx_ready;
    @bits(7, 1) bool tx_empty;
}

@as(u32)
struct Control {
    @bits(2, 1) bool rx_on;
    @bits(3, 1) bool tx_on;
    @bits(5, 1) bool rx_interrupt;
    @bits(13, 1) bool enable;
}

pub struct Usart {
    @at(0x00) ReadReg<Status> status;
    @at(0x04) Reg<u32> data;
    @at(0x08) Reg<u32> baud;
    @at(0x0C) Reg<Control> control;
}
```

`@as(u32)` diz que a struct inteira é guardada como um `u32`. `@bits(start, width)` põe um campo numa faixa de bits, com a mesma ordem de argumentos do método `field` do Capítulo 4: `@bits(5, 1)` é um `bool` no bit 5, e `@bits(4, 3) u8 mode` são três bits a partir do bit 4. Os bits não citados ficam em zero.

Com isso o driver deixa de ter números soltos:

```c
    pub void init(ref Self uart, u32 clock_hz, u32 rate) {
        uart.baud.write(clock_hz / rate);
        uart.control.write({ .rx_on = true, .tx_on = true, .enable = true });
    }

    pub void write_byte(ref Self uart, u8 byte) {
        while (!uart.status.read().tx_empty) {
        }
        uart.data.write(byte);
    }
```

O compilador confere que os campos cabem e não se sobrepõem:

**Não compila**

```c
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

Um valor que não cabe num campo é tratado como em qualquer conversão: erro de compilação quando o valor é conhecido, trap `convert` quando não é.

Em C existem campos de bits, e os programadores de hardware os evitam, porque a ordem dos bits depende do compilador. Aqui cada campo diz a sua posição, e ela é a mesma em todo lugar.

## O formato de uma struct

Enquanto uma struct só é usada pelo programa, o formato dela na memória não interessa. Ele passa a interessar quando o valor atravessa uma fronteira: um registrador, um arquivo, a rede, uma função C.

Por padrão, uma struct tem o formato que o C daria à mesma declaração: os campos na ordem escrita, cada um alinhado ao seu tamanho, com espaços vazios entre eles quando preciso. É o que permite passar structs entre as duas linguagens.

| Atributo | O que faz |
| --- | --- |
| `@packed` na struct | Tira os espaços entre os campos |
| `@align(n)` na struct ou num campo | Exige um alinhamento maior |
| `@at(offset)` num campo | Põe o campo numa posição exata |
| `@as(T)` na struct | Guarda a struct num inteiro |
| `@bits(start, width)` num campo | Põe o campo numa faixa de bits de uma struct `@as` |

Todo tipo tem duas constantes, ao lado de `min` e `max`: `T.size` e `T.align`, em bytes.

```c
@packed
struct Header {
    u8 kind;
    u32 length;
}

const usize HEADER_BYTES = Header.size;     // 5, e não 8
```

Um formato vindo de fora tem também uma ordem de bytes. Os inteiros têm métodos para as duas: `value.to_be()` e `value.to_le()` convertem para a ordem de rede e para a contrária, e `u32.from_be(value)` e `u32.from_le(value)` fazem o caminho de volta. No processador em que a ordem já é a pedida, não geram código.

## Interrupções

O eco do Capítulo 29 perguntava sem parar se havia chegado um byte. Uma **interrupção** inverte a relação: o chip para o que o programa está fazendo, chama uma função sua, e depois devolve o controle.

O Capítulo 26 já disse como Grizzly enxerga isso: um tratador de interrupção é uma tarefa que pode rodar a qualquer momento. As regras são as das tarefas, e as ferramentas também.

Um tratador é um valor que declara `task.Handler`, entregue a um grupo:

```c
struct SerialHandler : task.Handler {
    ref Usart uart;
    Sender<u8> received;

    void handle(ref Self handler) {
        if (handler.uart.read_byte() is some byte) {
            handler.uart.write_byte(byte);
            _ = handler.received.try_send(byte);
        }
    }
}
```

```c
void main() {
    board.init();
    ref Usart serial = unsafe hardware.at(board.USART1);
    serial.init(board.CLOCK_HZ, 115_200);
    serial.enable_rx_interrupt();

    u8[512] space = {};
    mem.Arena arena = mem.arena(&space);
    Channel<u8, 64> bytes = {};
    SerialHandler handler = { .uart = serial, .received = bytes.sender() };

    task.Group workers = task.group_in(arena);
    workers.interrupt(stm32f1.Irq.Usart1, handler);

    ref Port port_c = unsafe hardware.at(board.PORT_C);
    Receiver<u8> input = bytes.receiver();
    while (true) {
        if (input.receive() is some byte && byte == '\n') {
            port_c.toggle(board.LED_PIN);
        }
    }
}
```

O programa faz o eco de cada byte dentro do tratador, e a `main` inverte um LED a cada linha recebida.

`workers.interrupt` é da biblioteca padrão, e funciona igual em todo alvo. O que muda de um chip para outro é o primeiro argumento. `stm32f1.Irq.Usart1` vem do pacote de alvo, que sabe em que posição da tabela de interrupções daquele chip o tratador precisa entrar. Um número de interrupção que o chip não tem não pode ser escrito.

Acompanhe quem é dono de quê, como no Capítulo 28. A referência `serial` foi entregue ao tratador, e a `main` não pode mais usá-la: a porta serial tem um dono só. O LED fica com a `main`. Entre os dois há um canal. É o desenho do `counter-server`, e o compilador o confere do mesmo jeito.

`input.receive()` espera, e esperar num microcontrolador é pôr o processador para dormir até a próxima interrupção. O laço que girava sem parar no Capítulo 29 virou um programa que consome energia só quando há trabalho.

### Um tratador nunca espera

Enquanto o tratador roda, o resto do programa está parado. Se ele esperasse por algo que só o resto do programa pode fazer, o equipamento travaria. O compilador sabe quais funções podem esperar, da mesma forma que sabe quais alteram cada pool, e recusa:

**Não compila**

```c
struct SerialHandler : task.Handler {
    ref Usart uart;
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

`Critical<T>`, de `std.sync`, é a trava para dados divididos com um tratador. O método `lock` desliga as interrupções, roda a closure e as religa. Fora de um tratador isso impede que ele rode no meio da alteração, e dentro de um tratador não há o que desligar. Mantenha a closure curta: enquanto ela roda, o equipamento não responde a nada.

## Esperas com limite

O driver do Capítulo 29 esperava o chip com um laço sem fim:

```c
        while (!uart.status.read().tx_empty) {
        }
```

Se o chip nunca responder, por um fio solto ou um relógio que não foi ligado, o equipamento para ali para sempre, sem trap e sem mensagem. Hardware falha, e um programa robusto tem uma resposta para isso.

`hardware.wait_until` espera por uma condição até um limite de tempo, e diz se ela aconteceu:

```c
    pub void!Error write_byte(ref Self uart, u8 byte) {
        if (!hardware.wait_until(() => uart.status.read().tx_empty, time.ms(10))) {
            return Error.Timeout;
        }
        uart.data.write(byte);
    }
```

A falha do chip virou um erro como qualquer outro, que quem chama é obrigado a tratar.

A última defesa é o **cão de guarda**, um temporizador do chip que reinicia o equipamento se o programa parar de dar sinal de vida. Os pacotes de alvo o oferecem, e todo equipamento que funciona sem alguém por perto deveria usá-lo.

## Contas em vetores

Os processadores atuais fazem a mesma conta sobre vários números de uma vez. Em C isso se alcança com funções próprias de cada processador, e o código deixa de servir aos outros. O módulo `std.vector` oferece a ideia de forma portátil:

```c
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

Um `Vector<T, N>` são `N` números do tipo `T`, e as contas entre dois vetores são feitas posição a posição. Num processador com instruções de vetor, cada conta é uma instrução. Num que não as tem, é um laço comum. O resultado é o mesmo nos dois.

As conferências continuam valendo dentro dos vetores, e `wrap` e `sat` servem a eles como servem aos números.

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

As restrições valem para o código do pacote. `grizzly doc` mostra as que cada dependência declarou, e você escolhe as suas com esse dado.

Esses setores têm mais uma exigência: o compilador precisa ser certificado, e os certificados são compiladores C. É o que costuma manter linguagens novas fora deles. Grizzly entra pelo caminho que já existe. O C que ele gera é legível, segue um conjunto fixo e pequeno de construções, e pode ser compilado pelo compilador C certificado que a empresa já usa, escolhido com a variável `CC`.

## Convivendo com C

Nenhum programa de sistema começa do zero. Há bibliotecas do fabricante do chip, pilhas de rede, décadas de código testado. Como Grizzly gera C, a ligação é direta.

### Chamando C

Um cabeçalho C é importado com a forma de sempre, com `c` e o nome do arquivo no lugar do caminho do módulo:

```c
import c "crc.h" as crc: crc32_update;
```

O compilador lê o cabeçalho e torna as declarações disponíveis. Não se escreve tradução à mão, que em outras linguagens é uma fonte de enganos por si só. Toda chamada é `unsafe`:

**Não compila**

```c
import c "crc.h" as crc: crc32_update;

pub u32 checksum(const u8[] data) {
    return crc32_update(0, Ptr.to(data), data.len());
}
```

```console
error[E0801]: `crc32_update` is a C function, and this call is not marked
 --> checksum.grz:4:12
  |
4 |     return crc32_update(0, Ptr.to(data), data.len());
  |            ^^^^^^^^^^^^ the compiler cannot check what a C function does with its arguments
  help: write `unsafe crc32_update(...)`, after reading what the function requires
```

```c
pub u32 checksum(const u8[] data) {
    return unsafe crc32_update(0, Ptr.to(data), data.len());
}
```

Esta é a forma que vale a pena repetir: uma função pequena e segura em volta da chamada. `checksum` recebe um slice, que carrega o próprio tamanho, e entrega à função C o ponteiro e o tamanho certos. O resto do programa chama `checksum` sem `unsafe` e sem chance de passar um tamanho errado.

Todo ponteiro que vem do C chega como `Ptr<T>?`. O cabeçalho não diz se um ponteiro pode ser nulo, e o compilador não supõe que não. Um valor devolvido por uma função C precisa ser conferido antes do uso, como qualquer opcional.

| Em C | Em Grizzly |
| --- | --- |
| `uint8_t`, `int32_t`, ... | `u8`, `i32`, ... |
| `int`, `long`, `size_t` | `c.int`, `c.long`, `usize` |
| `T *` | `Ptr<T>?` |
| `struct` | Uma struct com os mesmos campos |
| `enum` | Constantes do tipo `c.int` |
| Uma função | Uma função `unsafe` |

Os arquivos C do projeto são listados no `grizzly.toml`, e compilados junto:

```toml
[build]
c_sources = ["vendor/crc.c"]
```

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
| `slice(len)` | O ponteiro e o parâmetro `len` formam um buffer | Um slice, no lugar dos dois |
| `not_null` | O ponteiro nunca é nulo | `Ptr<T>`, sem o opcional |
| `text` | O ponteiro é um texto terminado em zero | `str` |
| `owned(f)` | Quem recebe o valor precisa entregá-lo a `f` | Um recurso com `Drop`, que chama `f` |

Com a descrição, o compilador gera a função segura, e o `import` a entrega pronta:

```c
import c "crc.h" as crc: crc32_update;

pub u32 checksum(const u8[] data) {
    return crc32_update(0, data);
}
```

Não há `unsafe` na chamada. A afirmação mudou de lugar: cada linha do arquivo de descrição é uma assinatura sua, do mesmo valor de um `unsafe`, e aparece em `grizzly check --unsafe`. A diferença é que ela é feita uma vez por função, e não uma vez por chamada, e quem usa a biblioteca não tem como passar um tamanho errado ou esquecer de liberar.

Uma função sem descrição continua disponível, como função `unsafe`.

Vale saber o limite. A descrição torna segura a fronteira, e não o interior. Um defeito dentro da biblioteca C continua sendo um defeito de C. As conferências de Grizzly dependem de informações que o código C não tem, sobre donos, tamanhos e tempos de vida, e por isso nenhuma ferramenta transforma sozinha uma biblioteca C em código conferido. O que os testes oferecem é rodar o C com os detectores de erro de memória ligados, como no Capítulo 20.

### Sendo chamado por C

O caminho contrário usa um atributo. `@export` dá a uma função o nome que o C vai enxergar:

```c
@export("grz_checksum")
pub u32 checksum_for_c(Ptr<u8> data, usize len) {
    ...
}
```

`grizzly build --lib` gera a biblioteca e o cabeçalho com as declarações exportadas. É assim que Grizzly entra num projeto C que já existe: um módulo de cada vez, a começar pelo que mais dá defeito.

Uma função exportada só pode usar nos parâmetros tipos que o C entende. Slices, opcionais de structs e erros não atravessam a fronteira, e o compilador avisa.

## Resumo

- A linguagem e a biblioteca padrão servem a todo hardware. O que é de um chip fica no pacote de alvo.
- `unsafe` vai antes de uma expressão e é a sua assinatura para um fato que o compilador não pode conferir. Ele permite chamar funções `unsafe`, seguir ponteiros crus e chamar C, e não desliga nenhuma conferência.
- `grizzly check --unsafe` lista todos os `unsafe` do programa e das dependências, e um pacote precisa declarar que os contém.
- `Ptr<T>` é o ponteiro cru, da biblioteca. Nunca é nulo, e só ler e escrever por ele exige `unsafe`.
- `@as` e `@bits` descrevem campos de bits com posição fixa. `@packed`, `@align` e `@at` controlam o formato de uma struct, e `T.size` e `T.align` o informam.
- Um tratador de interrupção é um valor com `task.Handler`, entregue a um grupo. Ele segue as regras das tarefas e nunca pode esperar.
- `Critical<T>` protege dados divididos com um tratador.
- Uma espera por hardware tem limite, com `hardware.wait_until`, e o cão de guarda é a última defesa.
- `std.vector` faz a mesma conta sobre vários números de uma vez, de forma portátil.
- `forbid` no arquivo de projeto proíbe ao pacote recursão, alocador, `panic` ou qualquer trap, e o compilador confere.
- `import c "arquivo.h"` lê um cabeçalho C, e as funções dele são `unsafe`. Um arquivo `.bind.toml` descreve o que o cabeçalho não diz, e o compilador gera funções seguras. `@export` oferece uma função ao C.

O Capítulo 31 volta à prática: um mesmo programa que roda no computador e no microcontrolador, com as partes que mudam de um para o outro escolhidas na compilação.
