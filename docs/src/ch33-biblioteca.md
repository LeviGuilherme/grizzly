# Publicando uma biblioteca

> **Onde estamos** · [Parte V: Até o metal](parte-5.md) · Capítulo 33 de 35 · prática
>
> **O projeto até aqui.** O protocolo tem a fila e os testes dela ([Capítulo 19](ch19-testes-pratica.md)). O condutor opera o aparelho no computador ([Capítulo 27](ch27-counter-server.md)). A placa tem o driver da porta serial ([Capítulo 29](ch29-uart-driver.md)). As três peças ainda não funcionaram juntas.
>
> **Neste capítulo.** Você publica o `wire` como biblioteca, escreve o aparelho que roda na placa e liga o condutor a ele. O sistema fica pronto, e descobre quais dois pinos estão ligados por um fio.
>
> **Depois.** O [Capítulo 34](ch34-comando.md) reúne o comando `grizzly` inteiro, para consulta, e o [Capítulo 35](ch35-encerramento.md) encerra o livro.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. A *placa* é a placa de desenvolvimento em que ele roda. Um *pino* é um contato de metal da placa, onde se liga um fio do circuito. Uma *porta serial* é a ligação por onde a placa e o computador trocam um byte de cada vez. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. O *protocolo* é a biblioteca `wire`, com o código que o aparelho e o condutor têm em comum. Uma *bancada* é a mesa em que se monta e se testa um circuito. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte V](parte-5.md).

No Capítulo 17 você começou o `wire` com uma fila genérica, e nos Capítulos 19 e 20 a cobriu de testes. O aparelho e o condutor dependem dela, e cada um vive no seu pacote. Ela está pronta para um passo que muda a natureza do código: ser usada por outras pessoas, em programas que você nunca vai ver.

Uma biblioteca é uma promessa. Quem a usa confia que ela faz o que diz, e que a próxima versão não vai quebrar o programa que funcionava ontem. Nesta última prática você vai transformar a fila num pacote publicado, e conhecer as ferramentas que ajudam a cumprir essa promessa. No fim, as três peças do livro funcionam juntas pela primeira vez.

## De programa a biblioteca

A pasta `wire` do Capítulo 17 era um programa de experiência, com uma `main`. Mude o nome dela para `wire-draft` e crie o pacote de verdade com `--lib`:

```console
$ grizzly new wire --lib
```

```text
wire/
├── .git/
├── .gitignore
├── README.md
├── grizzly.toml
├── grizzly.lock
├── src/
│   └── lib.grz
└── tests/
    └── example.grz
```

Na pasta `src`, no lugar do `main.grz`, há um `lib.grz`, a porta de entrada da biblioteca. O que for `pub` nele é o que os usuários vão importar com `import wire: Queue;`. Copie para lá o conteúdo de `queue.grz`, do Capítulo 17, com os testes de unidade no fim, e ponha os testes de integração do Capítulo 20 na pasta `tests`.

```console
$ grizzly test
running 7 tests
...
7 passed, 0 failed
```

Uma biblioteca não tem `main`, e `grizzly run` não se aplica a ela. Os testes são a única forma de vê-la funcionar, o que é mais um motivo para tê-los.

## A interface pública

Antes de publicar, olhe para a biblioteca como um usuário a verá:

```console
$ grizzly doc --list
wire
  enum Error { Full }
  struct Queue<T, usize N> : Zero where N > 0
    void!Error push(ref Self, T)
    T? pop(ref Self)
    usize len(const ref Self)
    bool contains(const ref Self, T) where T: Eq
```

Essa lista é a sua promessa. Cada item dela pode estar em uso no programa de alguém, e mudá-lo passa a ter custo. É a hora de aplicar a orientação do Capítulo 28: tudo o que não precisa ser público deixa de ser. Os campos da fila já são privados, e por isso você continua livre para trocar o array por outra coisa.

## Documentação

Um comentário que começa com três barras, logo antes de um item, é a **documentação** dele:

```c,grizzly
/// Uma fila de capacidade fixa, em que o primeiro valor a entrar é o primeiro a sair.
///
/// A fila não usa alocador: os `N` lugares fazem parte do próprio valor.
///
///     Queue<u8, 4> bytes = {};
///     try bytes.push(7);
///     assert(bytes.pop() is some 7);
///     assert(bytes.pop() is none);
pub struct Queue<T, usize N> : Zero where N > 0 {
    T[N] data;
    usize head;
    usize count;

    /// Põe um valor no fim da fila.
    ///
    /// Devolve `Error.Full` se os `N` lugares estão ocupados. A fila não muda nesse caso.
    pub void!Error push(ref Self queue, T value) {
        ...
    }

    /// Retira o valor mais antigo, ou devolve `none` se a fila está vazia.
    pub T? pop(ref Self queue) {
        ...
    }

    /// Quantos valores há na fila.
    pub usize len(const ref Self queue) {
        return queue.count;
    }
}
```

O texto é escrito em Markdown. A primeira linha é o resumo, que aparece nas listas. Além do que você escreveu, a página de cada função mostra o que o compilador deduziu: os pools que ela altera. `grizzly doc` gera as páginas da biblioteca a partir desses comentários, com as assinaturas, as exigências de cada molde e as anotações do Capítulo 26, como quais funções podem esperar.

### Exemplos que não envelhecem

As linhas recuadas com quatro espaços dentro de um comentário de documentação são um exemplo de código. O comando de testes compila e roda cada exemplo, como se fosse um teste:

```console
$ grizzly test
running 8 tests
  wire.Queue (doc) ... ok
...
8 passed, 0 failed
```

Documentação desatualizada é pior do que nenhuma, e exemplos são a primeira parte a ficar para trás. Um exemplo que deixa de compilar ou de valer faz os testes falharem, e você fica sabendo no mesmo dia.

O teste leva o nome do módulo e do item, seguido de `(doc)`; um segundo exemplo do mesmo item é `(doc 2)`. Um exemplo que usa `try` roda num teste que devolve `void!Error`, com o `Error` do módulo. Um erro no exemplo aponta a linha dele no comentário.

Um item público sem documentação é apontado por `grizzly check --docs`, com o aviso `W0001`. O aviso não impede a compilação, a não ser com `--deny-warnings`.

## O arquivo de projeto de uma biblioteca

Quem encontra a biblioteca precisa saber o que ela é e sob quais condições pode usá-la:

```toml
[package]
name = "wire"
version = "1.0.0"
description = "Uma fila de capacidade fixa, sem alocador"
license = "MIT"
repository = "https://example.com/voce/wire"

[build]
targets = ["host", "esp32s3"]

[options]
stats = false
```

A lista de alvos diz onde a biblioteca promete funcionar. Como a fila não usa `std.io` nem alocador, ela serve a um microcontrolador, e `grizzly check --all-targets` confere isso.

### Uma opção

A seção `[options]`, do Capítulo 32, permite oferecer algo que nem todo usuário quer pagar. Com `stats` ligada, a fila registra o maior número de valores que já guardou, útil para escolher a capacidade:

```c,grizzly
import options;
```

```c,grizzly
        queue.count += 1;
        if (options.stats && queue.count > queue.peak) {
            queue.peak = queue.count;
        }
```

Com a opção desligada, que é o padrão, a comparação não entra no programa. Teste os dois casos com `grizzly check --all-options`.

## Versões

O número de versão tem três partes, e cada uma diz algo a quem usa a biblioteca:

| Parte | Em `1.4.2` | Sobe quando | O usuário precisa mudar algo |
| --- | --- | --- | --- |
| Principal | 1 | Algo que existia mudou ou saiu | Talvez |
| Secundária | 4 | Algo novo entrou, e nada mudou | Não |
| Correção | 2 | Um defeito foi consertado | Não |

Quem declara `version = "1.4"` como dependência aceita qualquer `1.x` a partir da `1.4`, e nunca recebe a `2.0` sem pedir.

A dificuldade conhecida desse esquema é que ele depende de quem publica perceber o que quebra. Em Grizzly, o comando confere por você.

## Publicando

Uma biblioteca é publicada no repositório Git dela. Não há um servidor central a que pedir permissão. Guarde o código, e rode:

```console
$ grizzly publish
checking all targets ... ok
running 8 tests ... ok
checking documentation ... ok
checking the public interface ... first version

published wire 1.0.0
```

O comando roda tudo o que você rodaria à mão, em todos os alvos e com cada opção, e só então marca a versão no repositório e a envia. Se algo falha, nada é publicado.

A partir daí, qualquer pessoa usa a fila:

```console
$ grizzly add wire --git https://example.com/voce/wire.git
```

```toml
[dependencies]
wire = { git = "https://example.com/voce/wire.git", version = "1.0" }
```

O `grizzly.lock` de quem usa guarda a versão exata e uma impressão digital do código. Se o conteúdo de uma versão publicada mudar depois, a compilação de quem a usa para com um aviso, em vez de aceitar em silêncio um código diferente.

## Uma mudança que quebra

Semanas depois, você decide que `len` deveria se chamar `count`. Troque o nome, suba a correção para `1.0.1` e tente publicar:

```console
$ grizzly publish
checking all targets ... ok
running 8 tests ... ok
checking documentation ... ok
checking the public interface against 1.0.0 ...
  removed: Queue.len
  added:   Queue.count

error: these changes break programs that use 1.0.0, and the version is 1.0.1
  help: set the version to 2.0.0, or keep `len` and mark it `@deprecated`
```

O comando comparou a interface pública com a da versão anterior. Tirar uma função quebra quem a chama, e isso pede uma versão principal nova. A comparação olha tudo o que faz parte da promessa: nomes, tipos, exigências dos moldes, e também as anotações do Capítulo 26. Uma função que não esperava e passou a esperar é uma mudança que quebra, mesmo com a assinatura igual, porque um tratador de interrupção que a chamava deixa de compilar. Os atributos `@pure` e `@changes` de uma interface ou de um parâmetro `fn` público também são parte dela: acrescentar um quebra quem escreve a função, e tirá-lo quebra quem a chama. Escolha-os antes de publicar.

Há uma saída melhor do que quebrar. Mantenha a função antiga, avisando que ela vai sair:

```c,grizzly
    /// Quantos valores há na fila.
    pub usize count(const ref Self queue) {
        return queue.count;
    }

    @deprecated("use `count`")
    pub usize len(const ref Self queue) {
        return queue.count();
    }
```

```console
$ grizzly publish
...
checking the public interface against 1.0.0 ...
  added:      Queue.count
  deprecated: Queue.len

published wire 1.1.0
```

Entrou uma função e nenhuma saiu, e a versão certa é a `1.1.0`. Quem usa `len` continua compilando, e recebe um aviso com o texto que você escreveu. Na próxima versão principal, `len` pode sair.

## As três peças juntas

O protocolo está publicado. Falta ver o sistema inteiro funcionar: o aparelho na placa, o condutor no computador, e um modelo decidindo o que medir.

O problema é de bancada. Quatro pinos livres da placa, do 4 ao 7, estão à vista, e um fio liga dois deles. Qual par? Uma pessoa resolveria com um multímetro. O agente vai resolver com dois comandos: `write`, que põe um pino em nível alto ou baixo, e `read`, que lê um pino.

### O aparelho, na placa

O programa parte do eco do Capítulo 29. Em vez de devolver cada byte, ele junta os bytes de uma linha e responde ao comando:

```c,grizzly
import std.hardware;
import esp32s3: Gpio, Pull;
import board;
import uart: Uart;

const u8[4] FREE = { 4, 5, 6, 7 };

void main() {
    board.init();
    ref Uart serial = unsafe hardware.at(board.UART0);
    serial.init(board.CLOCK_HZ, 115_200);
    ref Gpio pins = unsafe hardware.at(board.GPIO);

    u8[32] line = {};
    usize used = 0;
    while (true) {
        if (serial.read_byte() is some byte) {
            if (byte == '\n') {
                answer(&serial, &pins, str.utf8_prefix(line[0..used]));
                used = 0;
            } else if (used < line.len()) {
                line[used] = byte;
                used += 1;
            }
        }
    }
}

void answer(ref Uart serial, ref Gpio pins, str line) {
    if (line.strip_prefix("read ") is some name) {
        if (free_pin(name) is some pin) {
            pins.input(pin, Pull.Down);
            if (pins.get(pin)) {
                serial.write("1\n");
            } else {
                serial.write("0\n");
            }
            return;
        }
    }
    if (line.strip_prefix("write ") is some rest) {
        if (rest.len() == 3 && rest[1] == ' ') {
            if (free_pin(rest[0..1]) is some pin) {
                pins.output(pin);
                pins.set(pin, rest[2] == '1');
                serial.write("ok\n");
                return;
            }
        }
    }
    serial.write("?\n");
}

u8? free_pin(str text) {
    if (text.len() != 1) {
        return none;
    }
    for (pin in FREE) {
        if (text[0] == '0' + pin) {
            return pin;
        }
    }
    return none;
}
```

O aparelho também não confia em quem está do outro lado. Só os pinos da lista `FREE` são aceitos. Os pinos 43 e 44 são os da própria porta serial, e outros estão ligados à memória da placa. Um comando que mexesse neles derrubaria o aparelho, e por isso ele responde `?` e não toca em nada. Uma linha longa demais é cortada, e também termina em `?`.

A leitura usa `Pull.Down`. Um pino solto lê zero, e só lê um quando um fio o liga a um pino em nível alto.

### O condutor, no computador

No Capítulo 27 o condutor falava com o aparelho por um processo. Agora há uma segunda forma de chegar a ele, e a saída é a mesma que serviu para o modelo: uma interface.

```c,grizzly
interface Link {
    const u8[]!Error exchange(ref Self link, str command, ref u8[] space);
}
```

A função `relay` do Capítulo 27 vira o método `exchange` de um tipo `Local`, que guarda o `process.Child`. A placa ganha o seu:

```c,grizzly
struct Board : Link {
    serial.Port port;

    const u8[]!Error exchange(ref Self link, str command, ref u8[] space) {
        try link.port.write(command);
        try link.port.write("\n");

        usize used = 0;
        while (used < space.len()) {
            const u8[] part = try link.port.read(&space[used..space.len()]);
            used += part.len();
            if (used > 0 && space[used - 1] == '\n') {
                break;
            }
        }
        return space[0..used];
    }
}
```

O corpo é o de `relay`, com a porta no lugar do processo. A função `drive` passa a receber os dois lados por interface, `void!Error drive<M: Model, L: Link>(ref M model, ref L link)`, e chama `link.exchange` onde chamava `relay`. A lista de `allowed` troca os verbos dos contadores por `read` e `write`. O enum `Error` ganha a variante `Serial(serial.Error cause)`.

Na `main`, a placa é aberta com a velocidade que o aparelho usa:

```c,grizzly
    Board link = { .port = try serial.open(args[0], 115_200) };
    link.port.limit = time.s(2);
```

Se a placa não responder em dois segundos, `read` devolve `serial.Error.Timeout`, o `try` o leva até a `main`, e o condutor termina dizendo o que houve. Um cabo solto não deixa o programa parado.

### A demonstração

Ligue um fio entre dois dos quatro pinos, grave o aparelho na placa e rode o condutor. Com o modelo gravado, as respostas ficam em `wire-hunt.txt`:

```text
{"tool": "write 4 1"}
{"tool": "read 5"}
{"tool": "read 6"}
{"tool": "write 4 0"}
{"tool": "read 6"}
{"answer": "Os pinos 4 e 6 estão ligados por um fio."}
```

```console
$ grizzly run probe --target esp32s3
$ grizzly run ranger -- /dev/ttyACM0 file wire-hunt.txt
> write 4 1
ok
> read 5
0
> read 6
1
> write 4 0
ok
> read 6
0
modelo: Os pinos 4 e 6 estão ligados por um fio.
```

O primeiro comando grava a placa e fica mostrando a porta serial. Encerre-o antes de rodar o segundo, porque uma porta só pode ser aberta por um programa de cada vez.

O pino 6 acompanhou o pino 4 na subida e na descida, e é isso que prova a ligação. Com um modelo de verdade no lugar do arquivo, troque `file wire-hunt.txt` por `http` e o endereço do serviço. Mude o fio de lugar, e a conversa muda sozinha.

Olhe o que cada peça garante, porque é o resumo do livro.

| Peça | Onde roda | O que não pode acontecer |
| --- | --- | --- |
| `probe` | Num chip, sem sistema operacional | Um comando malformado travar a placa, ou alcançar um pino fora da lista |
| `wire` | Nos dois lados | Uma versão nova quebrar quem usa a anterior sem aviso |
| `ranger` | No computador | O modelo rodar um comando que ninguém permitiu, ou uma espera durar para sempre |

Nenhuma dessas garantias depende de disciplina. Um índice fora do array é um trap, e não uma escrita na memória vizinha. Um erro ignorado não compila. Uma referência não sobrevive ao dado. Uma tarefa não fica solta. É a mesma linguagem no chip de poucos kilobytes e no programa que conduz um agente, e foi para isso que ela foi desenhada.

## Para experimentar

- Tire o `where N > 0` da struct e tente publicar. Afrouxar uma exigência quebra alguém? E apertar?
- Acrescente uma variante `Closed` ao enum `Error`. Por que isso é uma mudança que quebra? Pense no `switch` de quem usa.
- Escreva um exemplo de documentação errado de propósito, e rode os testes.
- Use `std.io` dentro de `push` e rode `grizzly check --all-targets`.
- Crie um segundo pacote que dependa da fila por `path`, e escreva nele um teste. Depois troque para a dependência por `git`.
- No aparelho, mande `write 43 1` e `read 9`. O que ele responde, e por quê?
- Faça o condutor escolher a porta entre as de `serial.ports()` quando nenhuma for dada.
- Escreva um teste do condutor com um `Link` falso, que responde de uma tabela, e um `Recorded`. Nenhuma placa é necessária.

## O que você fez

Neste capítulo você:

- publicou o `wire`, a peça que o aparelho e o condutor têm em comum;
- criou uma biblioteca, com `lib.grz` no lugar da `main`;
- listou a interface pública e a tratou como uma promessa;
- escreveu documentação com exemplos que rodam como testes;
- descreveu a biblioteca, os alvos e uma opção no arquivo de projeto;
- publicou uma versão, e viu o comando conferir tudo antes;
- viu uma mudança que quebra ser recusada, e a trocou por uma função marcada com `@deprecated`;
- pôs as três peças para funcionar juntas: o aparelho na placa, o condutor no computador e um modelo decidindo o que medir.

O Capítulo 34 reúne o comando `grizzly` inteiro num lugar só: todos os subcomandos, as opções de cada um, e o arquivo de projeto campo a campo.
