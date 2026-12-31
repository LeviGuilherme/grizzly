# O servidor de comandos e o condutor

> **Onde estamos** · [Parte IV: Concorrência](parte-4.md) · Capítulo 27 de 35 · prática
>
> **O projeto até aqui.** O aparelho entende os comandos da saída de sinal ([Capítulo 13](ch13-modulos-pratica.md)). Do condutor existem estudos e uma ferramenta, o `hex-dump` ([Capítulo 21](ch21-hex-dump.md)). Os dois ainda não conversam.
>
> **Neste capítulo.** Você escreve o `counter-server`, o aparelho na forma de um servidor de comandos no computador, com contadores no lugar dos pinos. Depois escreve o `ranger`, o condutor, que opera esse servidor a pedido de um modelo de linguagem.
>
> **Depois.** O [Capítulo 28](ch28-desenho.md) tira deste programa as orientações de desenho. O `ranger` segue até o [Capítulo 33](ch33-biblioteca.md), onde fala com a placa. O `counter-server` é um estudo, e fica para trás.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. Um *agente de IA* é um modelo de linguagem que decide os passos, junto com o programa que os executa. A *saída de sinal* é um pino que pulsa numa proporção que você escolhe, de 0 a 100%. Um *pino* é um contato de metal da placa, onde se liga um fio do circuito. A *placa* é a placa de desenvolvimento em que o aparelho vai rodar. Uma *bancada* é a mesa em que se monta e se testa um circuito. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte IV](parte-4.md).

Esta prática junta o que você viu desde o Capítulo 13: módulos, erros, coleções, testes e tarefas. Você vai escrever o `counter-server`, o servidor de comandos do aparelho na forma em que ele roda no computador. Uma das funções de um aparelho de medida é contar: pulsos num pino, leituras feitas, erros vistos. O servidor guarda contadores com nome e atende a comandos, enquanto um relógio interno segue contando sozinho:

```console
$ grizzly run counter-server
set pulsos 10
ok
add pulsos 5
ok
get pulsos
15
get uptime
9
quit
até logo
```

No fim do capítulo, quem digita os comandos deixa de ser você. Entra em cena o condutor, que opera o aparelho a pedido de um modelo de linguagem.

Não há recurso novo da linguagem neste capítulo. O assunto é como as peças se encaixam, e a pergunta que organiza um programa com tarefas: **quem é o dono de cada dado?**

## O plano

O programa faz duas coisas ao mesmo tempo. Espera uma linha do teclado, que pode demorar, e soma 1 a `uptime` a cada segundo. As duas mexem nos mesmos contadores.

O Capítulo 26 deu a receita para esse caso: uma tarefa é dona dos dados, e as outras lhe enviam pedidos por um canal.

| Peça | Onde roda | É dona de |
| --- | --- | --- |
| Leitor | Uma tarefa própria | O buffer da linha digitada |
| Laço principal | A `main` | Os contadores |
| Canal de comandos | Entre os dois | Os comandos em trânsito |

Crie o pacote, como no Capítulo 14:

```console
$ grizzly new counter-server
```

O programa terá três módulos: `command.grz`, que entende o texto; `store.grz`, que guarda os contadores; e `main.grz`, que liga tudo.

## Os comandos

Um comando é um enum, como no Capítulo 9. A primeira ideia é guardar o nome do contador como `str`:

```c,grizzly
pub enum Command {
    Set(str name, i32 value),
    Add(str name, i32 amount),
    Get(str name),
    Del(str name),
    Quit,
}
```

Guarde essa versão na cabeça. Ela vai falhar daqui a pouco, e a falha ensina a regra mais importante deste capítulo.

## O leitor

Em `main.grz`, o leitor é um tipo com `task.Job`, como o sensor do Capítulo 25. Ele lê uma linha, pede ao módulo `command` que a entenda, e envia o comando:

**Não compila**

```c,grizzly
    void run(Self reader) {
        u8[128] buffer = {};
        while (true) {
            str line = io.read_line(&buffer);
            switch (command.parse(line)) {
                case ok cmd {
                    if (!reader.output.send(cmd)) {
```

```console
error[E0504]: a value sent through a channel holds a reference to `buffer`, which belongs to this task
 --> main.grz:7:45
  |
7 |                     if (!reader.output.send(cmd)) {
  |                                             ^^^ `cmd` refers to `buffer` through `line`
  note: the receiver may use the value after `buffer` has been written again
  help: store the text itself in the value, in a `Text<16>` field
```

O compilador seguiu o caminho do texto. O `cmd` contém um `str`, que é um pedaço de `line`, que é um pedaço de `buffer`. O buffer pertence à tarefa leitora, e ela vai escrever a próxima linha nele enquanto a `main` ainda estiver lendo o nome do contador. Em C, esse programa funciona nos testes e troca nomes de contadores em produção, de vez em quando.

A regra é a do Capítulo 6, aplicada a tarefas: **um valor que atravessa um canal leva consigo tudo de que precisa.** O comando precisa carregar o nome, e não apontar para ele. O tipo que carrega o próprio texto é o `Text<N>` do Capítulo 16.

## `command.grz`

Com `Text<16>` nos nomes, o módulo fica assim:

```c,grizzly
import std.text: Text;

pub enum Command {
    Set(Text<16> name, i32 value),
    Add(Text<16> name, i32 amount),
    Get(Text<16> name),
    Del(Text<16> name),
    Quit,
}

pub enum Error {
    Empty,
    Unknown,
    BadName,
    BadNumber,
}

str take_word(ref str rest) {
    usize start = 0;
    while (start < rest.len() && rest[start] == ' ') {
        start += 1;
    }
    usize end = start;
    while (end < rest.len() && rest[end] != ' ') {
        end += 1;
    }
    str word = rest[start..end];
    rest = rest[end..rest.len()];
    return word;
}

Text<16>!Error to_name(str word) {
    if (word.len() == 0) {
        return Error.BadName;
    }
    Text<16> name = {};
    try name.set(word) else {
        return Error.BadName;
    }
    return name;
}

i32!Error to_number(str word) {
    str digits = word;
    bool negative = word.len() > 0 && word[0] == '-';
    if (negative) {
        digits = word[1..word.len()];
    }
    if (digits.len() == 0) {
        return Error.BadNumber;
    }
    i32 value = 0;
    for (ch in digits) {
        if (ch < '0' || ch > '9') {
            return Error.BadNumber;
        }
        value = checked(value * 10 - i32(ch - '0')) else {
            return Error.BadNumber;
        }
    }
    if (negative) {
        return value;
    }
    i32 positive = checked(-value) else {
        return Error.BadNumber;
    }
    return positive;
}

pub Command!Error parse(str line) {
    str rest = line;
    str verb = take_word(&rest);
    switch (verb) {
        case "": return Error.Empty;
        case "quit": return Command.Quit;
        case "get": return Command.Get(try to_name(take_word(&rest)));
        case "del": return Command.Del(try to_name(take_word(&rest)));
        case "set" {
            Text<16> name = try to_name(take_word(&rest));
            i32 value = try to_number(take_word(&rest));
            return Command.Set(name, value);
        }
        case "add" {
            Text<16> name = try to_name(take_word(&rest));
            i32 amount = try to_number(take_word(&rest));
            return Command.Add(name, amount);
        }
        default: return Error.Unknown;
    }
}

@test
void parses_set() {
    switch (parse("set pulsos -12")) {
        case ok Command.Set(name, value) {
            assert(name == "pulsos");
            assert(value == -12);
        }
        default: assert(false);
    }
}

@test
void refuses_a_number_too_large() {
    assert(parse("set pulsos 99999999999") is err Error.BadNumber);
}
```

Três pontos merecem atenção.

`take_word` recebe o texto restante por `ref`, devolve a primeira palavra e avança o restante. As palavras que ela devolve ainda são pedaços da linha, e isso é correto ali dentro: a cópia para um `Text<16>` acontece em `to_name`, e é o `Text` que entra no comando.

`to_number` nunca gera trap, seja qual for o texto. Cada conta passa por `checked`, do Capítulo 12, e um número grande demais vira `Error.BadNumber`. A função acumula o valor como negativo e inverte no fim, porque o menor `i32` não tem um positivo correspondente. Um servidor não pode parar por causa do que alguém digitou.

Os dois testes ficam no fim do módulo, como no Capítulo 20, e o segundo confere exatamente esse caso.

## `store.grz`

Os contadores moram num `Map`, dentro de uma struct de campos privados:

```c,grizzly
import std.map: Map;
import std.text: Text;
import command: Command;

pub enum Reply {
    Done,
    Value(i32 value),
    Missing,
    Full,
    Overflow,
}

pub struct Store : Zero {
    Map<Text<16>, i32, 64> values;

    pub Reply apply(ref Self store, Command cmd) {
        switch (cmd) {
            case Command.Set(name, value) {
                try store.values.put(name, value) else {
                    return Reply.Full;
                }
                return Reply.Done;
            }
            case Command.Add(name, amount) {
                i32 current = store.values.get(name) else 0;
                i32 sum = checked(current + amount) else {
                    return Reply.Overflow;
                }
                try store.values.put(name, sum) else {
                    return Reply.Full;
                }
                return Reply.Done;
            }
            case Command.Get(name) {
                i32 value = store.values.get(name) else {
                    return Reply.Missing;
                }
                return Reply.Value(value);
            }
            case Command.Del(name) {
                if (store.values.remove(name) is none) {
                    return Reply.Missing;
                }
                return Reply.Done;
            }
            case Command.Quit: return Reply.Done;
        }
    }
}

@test
void add_creates_and_sums() {
    Store store = {};
    Text<16> name = "pulsos";
    assert(store.apply(Command.Add(name, 10)) is Reply.Done);
    assert(store.apply(Command.Add(name, 5)) is Reply.Done);
    assert(store.apply(Command.Get(name)) is Reply.Value(15));
}

@test
void add_does_not_overflow() {
    Store store = {};
    Text<16> name = "pulsos";
    _ = store.apply(Command.Set(name, i32.max));
    assert(store.apply(Command.Add(name, 1)) is Reply.Overflow);
    assert(store.apply(Command.Get(name)) is Reply.Value(i32.max));
}
```

`Store` declara `Zero`, a promessa do Capítulo 14: uma `Store` zerada é uma loja vazia, e outros módulos podem criá-la com `{}`.

`apply` devolve uma `Reply` e não escreve nada na tela. Essa escolha é o que torna os testes possíveis: eles conferem a resposta com `is`, sem capturar saída nenhuma. A soma usa `checked`, e o segundo teste confere que um contador no limite recusa a soma e mantém o valor.

Repare no que este módulo não tem: nenhum `Mutex`, nenhum `Atomic`, nenhuma menção a tarefas. A `Store` é uma struct comum, alterada por `ref`. Ela pode ser assim porque terá um dono só.

## `main.grz`

```c,grizzly
import std.io;
import std.sync: Channel, Receiver, Sender;
import std.task;
import std.text: Text;
import std.time;
import command: Command;
import store: Reply, Store;

void main() {
    Channel<Command, 8> commands = {};
    Reader reader = { .output = commands.sender() };
    Store store = {};
    Text<16> uptime = "uptime";

    task.Group workers = task.group();
    workers.start(reader);

    Receiver<Command> input = commands.receiver();
    time.Ticker second = time.ticker(time.s(1));
    while (true) {
        select {
            case input.receive() is some cmd {
                show(store.apply(cmd));
            } else {
                break;
            }
            case second.tick() {
                _ = store.apply(Command.Add(uptime, 1));
            }
        }
    }
    workers.stop();
    workers.join();
    io.println("até logo");
}

struct Reader : task.Job {
    Sender<Command> output;

    void run(Self reader) {
        u8[128] buffer = {};
        while (true) {
            str line = io.read_line(&buffer);
            switch (command.parse(line)) {
                case ok Command.Quit: return;
                case ok cmd {
                    if (!reader.output.send(cmd)) {
                        return;
                    }
                }
                case err command.Error.Empty {
                }
                case err command.Error.Unknown: io.println("comando desconhecido");
                case err command.Error.BadName: io.println("nome ausente ou longo demais");
                case err command.Error.BadNumber: io.println("número inválido");
            }
        }
    }
}

void show(Reply reply) {
    switch (reply) {
        case Reply.Done: io.println("ok");
        case Reply.Value(value): io.println("{value}");
        case Reply.Missing: io.println("não existe");
        case Reply.Full: io.println("sem espaço para mais nomes");
        case Reply.Overflow: io.println("o número não cabe");
    }
}
```

O leitor trata os erros de digitação ali mesmo, com um `switch` sobre o resultado de `parse`, e só comandos válidos entram no canal. `quit` encerra o leitor sem enviar nada.

A `main` é a dona da `store`. O `select` espera por três coisas:

- um comando, que ela aplica e responde;
- o fim do canal, que encerra o laço;
- o tique de um `time.Ticker`, um temporizador que vence a cada segundo, repetidamente.

Só um caso roda de cada vez, e os três estão na mesma tarefa. É por isso que `store.apply` pode ser chamado de dois lugares sem proteção alguma: os dois lugares nunca rodam ao mesmo tempo.

### Como o programa termina

Siga o caminho do `quit`. O leitor retorna de `run`. O `Reader` acaba, e com ele o `Sender`, que era a única ponta de envio. O canal se encerra. O `select` da `main` recebe `none` e sai do laço. `stop` e `join` não encontram ninguém rodando, e a última linha é escrita.

Ninguém avisou ninguém. O encerramento percorreu o programa pelo mesmo caminho dos dados, e cada peça terminou quando a anterior deixou de existir.

## Rodando

```console
$ grizzly test counter-server
running 5 tests
  example.example ... ok
  command.parses_set ... ok
  command.refuses_a_number_too_large ... ok
  store.add_creates_and_sums ... ok
  store.add_does_not_overflow ... ok
5 passed, 0 failed
```

```console
$ grizzly run counter-server
set pulsos 2147483647
ok
add pulsos 1
o número não cabe
get pulsos
2147483647
set pulsos 99999999999
número inválido
del leituras
não existe
voar
comando desconhecido
quit
até logo
```

Nenhuma dessas entradas derruba o programa, e nenhuma deixa um contador com valor errado.

## O outro lado: o condutor

O servidor está pronto para ser operado por outro programa. É a hora de escrever o condutor, o `ranger`: o programa que fica entre um modelo de linguagem e o aparelho. O nome que se dá a um programa assim é *harness*, a estrutura que conduz um agente de IA.

O trabalho dele é um laço:

1. recebe do modelo o próximo passo, que é uma ferramenta a usar ou a resposta final;
2. se for uma ferramenta, confere se o pedido é permitido;
3. entrega o comando ao aparelho e lê o que ele responde;
4. volta ao primeiro item, até a resposta final ou até o limite de passos.

Um condutor não confia no modelo. O que o modelo escreve é texto vindo de fora, como o que uma pessoa digita, e passa pelas mesmas conferências.

Nesta versão o modelo é simulado. As respostas dele estão gravadas num arquivo, uma por linha, no formato que os modelos costumam usar para pedir uma ferramenta. Assim o laço pode ser escrito, rodado e testado sem rede e sem depender de serviço nenhum. Crie `replies.txt`:

```text
{"tool": "set pulsos 10"}
{"tool": "add pulsos 5"}
{"tool": "get pulsos"}
{"tool": "quit"}
{"tool": "get pulsos\nset pulsos 0"}
{"answer": "O contador pulsos vale 15."}
```

Crie o pacote com `grizzly new ranger`, ao lado do `counter-server`. O programa inteiro cabe no `main.grz`:

```c,grizzly
import std.fs;
import std.io;
import std.json;
import std.mem;
import std.process;
import std.time;

const u32 MAX_STEPS = 8;

void!Error main(const str[] args) {
    if (args.len() != 2) {
        return Error.Usage;
    }
    process.Limits limits = {};
    process.Child probe = try process.start_in({ args[0] }, limits);
    fs.File replies = try fs.open(args[1]);

    u8[512] line = {};
    bool answered = false;
    for (step in 0..MAX_STEPS) {
        str reply = try replies.read_line(&line);
        if (reply.len() == 0) {
            break;
        }
        json.Document doc = try json.parse(reply, mem.heap);

        if (field(doc, "answer") is some answer) {
            io.println("modelo: {answer}");
            answered = true;
            break;
        }
        if (field(doc, "tool") is some command) {
            if (allowed(command)) {
                io.println("> {command}");
                try relay(&probe, command);
            } else {
                io.println("comando recusado");
            }
        }
    }
    if (!answered) {
        io.println("sem resposta final em {MAX_STEPS} passos");
    }

    try probe.input.write("quit\n");
    process.Exit exit = try probe.wait(time.s(5));
    io.println("aparelho encerrado com código {exit.code}");
}

enum Error {
    Usage,
    File(fs.Error cause),
    Json(json.Error cause),
    Process(process.Error cause),
}

str? field(const ref json.Document doc, str key) {
    json.Id id = doc.get(doc.root(), key) else {
        return none;
    }
    return doc.text(id);
}

bool allowed(str command) {
    str verb = command;
    for (i in 0..command.len()) {
        if (command[i] == '\n') {
            return false;
        }
        if (command[i] == ' ' && verb.len() == command.len()) {
            verb = command[0..i];
        }
    }
    return verb == "get" || verb == "set" || verb == "add" || verb == "del";
}

void!Error relay(ref process.Child probe, str command) {
    try probe.input.write(command);
    try probe.input.write("\n");

    u8[256] buffer = {};
    while (true) {
        const u8[] part = try probe.output.read(&buffer);
        if (part.len() == 0) {
            return;
        }
        io.write(part);
        if (part[part.len() - 1] == '\n') {
            return;
        }
    }
}
```

Compile o aparelho e rode o condutor, que recebe o caminho do executável e o arquivo de respostas:

```console
$ grizzly build counter-server
$ grizzly run ranger -- counter-server/build/counter-server replies.txt
> set pulsos 10
ok
> add pulsos 5
ok
> get pulsos
15
comando recusado
comando recusado
modelo: O contador pulsos vale 15.
aparelho encerrado com código 0
```

São menos de cem linhas, e todas as peças vieram dos Capítulos 24 e 26. Cada escolha responde a um defeito conhecido de programas desse tipo.

**O aparelho roda sem permissão nenhuma.** `process.Limits limits = {};` é a lista vazia: nenhum arquivo, nenhuma rede, nenhuma variável de ambiente. O servidor de contadores não precisa de nada disso. Se um dia ele tiver um defeito, o estrago possível é nenhum.

**O formato da resposta do modelo é conferido.** `json.parse` devolve um erro para um texto malformado, e `field` devolve `none` quando o campo falta ou não é um texto. Uma resposta sem `tool` e sem `answer` é ignorada, e conta como um passo.

**O modelo só pede o que a lista permite.** `allowed` separa o verbo, que vai até o primeiro espaço, e aceita quatro deles. O `quit` não está entre eles: quem decide quando o aparelho encerra é o condutor, na penúltima etapa da `main`.

**Um pedido é um comando, e nunca dois.** A quinta linha do arquivo tem uma quebra de linha escondida dentro do texto. Entregue como veio, ela viraria dois comandos no aparelho, e o segundo zeraria o contador sem passar por conferência nenhuma. É o mesmo defeito do comando montado como texto, do Capítulo 26, e a resposta é a mesma: o que vem de fora nunca decide onde um comando termina.

**O laço tem fim.** Um modelo que se perde repete pedidos para sempre. `MAX_STEPS` garante que o condutor para, e a mensagem diz que não houve resposta final.

**Nenhum processo fica para trás.** Se qualquer `try` devolver um erro no meio do laço, a `main` termina, o `Child` sai de escopo e o aparelho é encerrado. Não existe caminho em que o condutor acaba e o aparelho continua rodando.

Repare que `relay` não transforma em texto o que o aparelho responde. O que chega são bytes, em pedaços, e eles são escritos como vieram, com `io.write`. Com um modelo de verdade, esses mesmos bytes iriam no corpo do pedido seguinte, enviado com o cliente de `std.http` do Capítulo 26. O laço não muda.

## Um modelo de verdade

O condutor acima só sabe ler respostas de um arquivo. Para falar com um modelo de verdade ele não precisa ser reescrito. Precisa de uma fronteira: um lugar único por onde as respostas do modelo entram, com duas formas de cumpri-lo. É o trabalho de uma interface, do Capítulo 18:

```c,grizzly
interface Model {
    str!Error next(ref Self model, const u8[] last, ref u8[] space);
}
```

Um `Model` recebe o resultado do último passo, em `last`, e devolve o passo seguinte, escrito no `space` de quem chamou. O arquivo de respostas gravadas cumpre a interface ignorando `last`:

```c,grizzly
struct Recorded : Model {
    fs.File replies;

    str!Error next(ref Self model, const u8[] last, ref u8[] space) {
        return try model.replies.read_line(&space);
    }
}
```

O modelo de verdade a cumpre com um pedido HTTP, que leva o resultado e traz a próxima linha:

```c,grizzly
struct Remote : Model {
    http.Client client;
    str url;

    str!Error next(ref Self model, const u8[] last, ref u8[] space) {
        http.Response response = try model.client.post(model.url, last);
        if (response.status != 200) {
            return Error.Refused;
        }
        for (line in response.lines(&space)) {
            return line;
        }
        return Error.Silent;
    }
}
```

O enum `Error` ganha três variantes: `Http(http.Error cause)`, para o `try` do pedido, `Refused` e `Silent`. O arquivo passa a importar também `std.http`.

Para que o modelo saiba o que aconteceu, `relay` deixa de escrever na tela e passa a devolver o que o aparelho respondeu, guardado num espaço de quem chamou:

```c,grizzly
const u8[]!Error relay(ref process.Child probe, str command, ref u8[] space) {
    try probe.input.write(command);
    try probe.input.write("\n");

    usize used = 0;
    while (used < space.len()) {
        const u8[] part = try probe.output.read(&space[used..space.len()]);
        if (part.len() == 0) {
            break;
        }
        used += part.len();
        if (space[used - 1] == '\n') {
            break;
        }
    }
    return space[0..used];
}
```

O laço sai da `main` e vai para uma função genérica, que serve a qualquer `Model`:

```c,grizzly
void!Error drive<M: Model>(ref M model, ref process.Child probe) {
    u8[512] line = {};
    u8[256] result = {};
    const u8[] last = "";

    for (step in 0..MAX_STEPS) {
        str reply = try model.next(last, &line);
        if (reply.len() == 0) {
            break;
        }
        json.Document doc = try json.parse(reply, mem.heap);

        if (field(doc, "answer") is some answer) {
            io.println("modelo: {answer}");
            return;
        }
        if (field(doc, "tool") is some command) {
            if (allowed(command)) {
                io.println("> {command}");
                last = try relay(&probe, command, &result);
            } else {
                last = "comando recusado\n";
            }
            io.write(last);
        }
    }
    io.println("sem resposta final em {MAX_STEPS} passos");
}
```

Uma recusa agora também é um resultado. O modelo recebe `comando recusado` como recebe um `ok`, e pode corrigir o pedido no passo seguinte.

A `main` escolhe o modelo pela linha de comando e entrega o resto a `drive`:

```c,grizzly
void!Error main(const str[] args) {
    if (args.len() != 3) {
        return Error.Usage;
    }
    process.Limits limits = {};
    process.Child probe = try process.start_in({ args[0] }, limits);

    switch (args[1]) {
        case "file" {
            Recorded model = { .replies = try fs.open(args[2]) };
            try drive(&model, &probe);
        }
        case "http" {
            Remote model = { .client = http.client(), .url = args[2] };
            model.client.limit = time.s(60);
            try drive(&model, &probe);
        }
        default: return Error.Usage;
    }

    try probe.input.write("quit\n");
    process.Exit exit = try probe.wait(time.s(5));
    io.println("aparelho encerrado com código {exit.code}");
}
```

```console
$ grizzly run ranger -- counter-server/build/counter-server file replies.txt
$ grizzly run ranger -- counter-server/build/counter-server http http://localhost:8080/next
```

A primeira linha se comporta como antes. A segunda conversa com um serviço que recebe o resultado de um passo e devolve o seguinte.

Três coisas a notar.

A função `drive` não sabe com quem fala. As conferências do pedido, o limite de passos e a entrega ao aparelho estão escritos uma vez, e valem para os dois modelos. O arquivo de respostas deixou de ser um quebra-galho e virou a forma de testar o condutor: um teste monta um `Recorded` com as respostas difíceis e confere o que `drive` faz com cada uma.

Cada serviço de modelo tem o seu formato de pedido, que costuma levar a conversa inteira e uma chave de acesso. Tudo isso mora dentro de `Remote.next`. Trocar de serviço é reescrever um método, e nada mais no programa fica sabendo.

A chave de acesso fica no condutor, e só nele. O aparelho foi iniciado com a lista de permissões vazia, e por isso não herda nenhuma variável de ambiente. Uma ferramenta nunca enxerga o segredo de quem a chamou.

## Várias ferramentas ao mesmo tempo

O aparelho atende a um comando de cada vez, porque há um fio só. Outras ferramentas são programas, e podem rodar juntas. Dê ao condutor a ferramenta `dump`, que mostra os bytes de arquivos com o `hex-dump` do Capítulo 21. O modelo a pede com uma lista de nomes:

```text
{"dump": ["sample.txt", "command.txt"]}
```

Cada arquivo vira um processo, cada processo roda numa tarefa, e os resultados voltam por um canal. É a receita do Capítulo 26, e pede três módulos a mais no começo do arquivo:

```c,grizzly
import std.list: List;
import std.sync: Channel, Sender;
import std.task;
```

```c,grizzly
const usize MAX_TOOLS = 4;

struct Done {
    usize index;
    bool ran;
    i32 code;
    List<u8, 2048> output;
}

i32!process.Error run_tool(const str[] command, ref List<u8, 2048> output) {
    process.Limits limits = {
        .dir = "work",
        .read = { "work" },
        .cpu = time.s(10),
    };
    process.Child child = try process.start_in(command, limits);

    u8[512] buffer = {};
    while (true) {
        const u8[] part = try child.output.read(&buffer);
        if (part.len() == 0) {
            break;
        }
        try output.add_all(part) else {
            break;
        }
    }
    process.Exit exit = try child.wait(time.s(20));
    return exit.code;
}

struct Run : task.Job {
    usize index;
    str[2] command;
    Sender<Done> results;

    void run(Self job) {
        Done done = { .index = job.index };
        if (run_tool(job.command, &done.output) is ok code) {
            done.ran = true;
            done.code = code;
        }
        _ = job.results.send(done);
    }
}

void dump_all(const ref json.Document doc, json.Id files) {
    Channel<Done, 4> results = {};
    task.Group workers = task.group();

    usize count = 0;
    for (item in doc.items(files)) {
        if (count == MAX_TOOLS) {
            break;
        }
        if (doc.text(item) is some name) {
            Run job = {
                .index = count,
                .command = { "hex-dump", name },
                .results = results.sender(),
            };
            workers.start(job);
            count += 1;
        }
    }

    if (count > 0) {
        for (done in results.receiver()) {
            if (done.ran) {
                io.println("arquivo {done.index}: código {done.code}");
                io.write(done.output);
            } else {
                io.println("arquivo {done.index}: não rodou");
            }
        }
    }
    workers.join();
}
```

Em `drive`, o pedido novo entra ao lado dos outros dois:

```c,grizzly
        if (doc.get(doc.root(), "dump") is some files) {
            dump_all(doc, files);
        }
```

```console
arquivo 1: código 0
00000000  72 65 61 64 20 34 0d 0a                          |read 4..|
8 bytes, 6 de texto, 1 quebras de linha
arquivo 0: código 0
00000000  4f 6c c3 a1 2c 20 6d 75 6e 64 6f 21 0a 30 31 32  |Ol.., mundo!.012|
00000010  33 34 35 36 37 38 39 20 61 62 63 64 65 66 0a     |3456789 abcdef.|
31 bytes, 27 de texto, 2 quebras de linha
```

O segundo arquivo terminou antes do primeiro, e a ordem pode mudar de uma execução para outra. O número de cada resultado diz a que pedido ele pertence. A saída, aliás, mostra por que um aparelho recusaria o comando de `command.txt`: depois de `read 4` há um `0d` antes do `0a`, a quebra de linha de outro sistema.

Leia o programa procurando o que protege o condutor.

**O modelo escolhe os argumentos, e nunca o programa.** O nome `hex-dump` está escrito no condutor. O que vem do modelo é só o nome do arquivo, entregue como um argumento da lista.

**O nome do arquivo não precisa ser conferido.** O processo nasce dentro da pasta `work` e só lê o que está nela. Um nome como `../segredo.txt` falha dentro do processo, como se o arquivo não existisse. A proteção está na permissão, e não numa lista de nomes proibidos que alguém sempre consegue contornar.

**Há um teto para tudo.** No máximo quatro processos por pedido, dez segundos de processador para cada um, vinte de espera, e 2048 bytes de saída guardados. Uma saída maior é cortada, e o processo continua sendo aguardado.

**Cada resultado leva consigo o que precisa.** `Done` carrega a saída numa `List`, e não uma referência para o `buffer` da tarefa. É a regra que barrou o `Reader` no começo do capítulo.

**Nenhuma tarefa e nenhum processo ficam para trás.** `dump_all` só termina depois do `join`. Cada tarefa é dona do seu `Child`, e se uma delas falhar, o processo é encerrado junto com ela.

Já as referências que cada `Run` guarda, os nomes dos arquivos, apontam para dentro do documento JSON. Isso é aceito porque o documento existe antes do grupo e continua existindo depois do `join`.

## Para experimentar

- Acrescente o comando `sub nome valor`. Quantos lugares o compilador aponta depois que você acrescenta a variante ao enum?
- Acrescente o comando `count`, que responde quantos contadores existem. Onde entra a resposta nova?
- Troque `Text<16>` por `Text<4>` em tudo e tente `set pulsos 1`. Qual mensagem aparece, e de qual módulo ela vem?
- Faça o programa terminar sozinho depois de 30 segundos sem nenhum comando. Qual peça do Capítulo 25 serve?
- Mova o tique para uma tarefa própria, que envia `Command.Add` pelo mesmo canal. O que muda na `main`, e quando o canal passa a se encerrar?
- No `ranger`, acrescente ao arquivo de respostas uma linha que não é JSON. O que o programa escreve, e o aparelho continua rodando depois?
- Faça o condutor contar quantas vezes cada verbo foi pedido, e recusar o pedido que passar de um limite. O registro do Capítulo 15 serve.
- Escreva um teste que monta um `Recorded` com um pedido recusado e confere que o passo seguinte recebe `comando recusado`.
- Faça `dump_all` devolver as saídas ao modelo, juntando-as num espaço de quem chamou, como `relay` faz.
- Peça cinco arquivos num pedido só. O que acontece com o quinto, e como avisar o modelo?
- Rode os testes com `--schedules 100`. Algum deles tem tarefas? Escreva um que crie o `Reader`, receba do canal e confira o encerramento.

## O que você fez

Neste capítulo você:

- dividiu um programa em três módulos, cada um com uma responsabilidade;
- viu o compilador recusar um valor que atravessaria um canal apontando para o buffer de outra tarefa;
- fez de uma tarefa a dona dos dados, e deixou a struct dos dados sem nenhuma proteção;
- usou `checked` para que nenhuma entrada gere trap;
- separou a decisão, em `apply`, da escrita na tela, e testou a decisão;
- viu o programa se encerrar pelo caminho dos dados, sem um aviso explícito;
- escreveu o condutor, que opera o aparelho a pedido de um modelo, sem confiar no que o modelo escreve;
- pôs o modelo atrás de uma interface, cumprida por um arquivo de respostas gravadas e por um serviço HTTP;
- rodou várias ferramentas ao mesmo tempo, cada uma num processo com permissões reduzidas e teto de tempo.

O Capítulo 28 transforma essas escolhas em orientações: como decidir quem é dono de quê, onde tratar cada erro, o que deixar público, e como reconhecer um desenho que vai dar trabalho.
