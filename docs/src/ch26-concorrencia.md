# Tarefas, canais e dados divididos

> **Onde estamos** · [Parte IV: Concorrência](parte-4.md) · Capítulo 26 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 25](ch25-sensor-pipeline.md) você criou tarefas, ligou-as por um canal e viu o compilador recusar duas delas escrevendo na mesma variável.
>
> **Você precisa de:** as referências do [Capítulo 6](ch06-dono-unico.md), as closures do [Capítulo 22](ch22-closures-iteradores.md) e o `Drop` e o `Linear` do [Capítulo 24](ch24-pools.md).
>
> **Neste capítulo.** As tarefas e os grupos, o que atravessa de uma tarefa para outra, os canais, a rede e os outros programas, a pilha de cada tarefa, os atômicos e as travas.
>
> **Depois.** O [Capítulo 27](ch27-counter-server.md) usa tudo isso no aparelho e no condutor. O [Capítulo 30](ch30-baixo-nivel.md) leva as mesmas regras às interrupções.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. Um *agente de IA* é um modelo de linguagem que decide os passos, junto com o programa que os executa. A *placa* é a placa de desenvolvimento em que o aparelho vai rodar. Uma *porta serial* é a ligação por onde a placa e o computador trocam um byte de cada vez. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Um *driver* é o código que controla um *periférico*, que é uma parte do chip com um trabalho próprio. Uma *interrupção* é o aviso com que o chip para o programa, chama uma função dele e depois devolve o controle. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte IV](parte-4.md).

No Capítulo 25 você criou tarefas, ligou-as por um canal, esperou por várias coisas com `select` e pediu que parassem. Este capítulo explica o modelo inteiro: o que o compilador garante, o que ele não garante, e o que acontece nesse segundo caso.

A ideia central vem de uma frase conhecida de quem programa em Go: não divida memória para se comunicar, comunique-se para dividir memória. Grizzly adota a ideia e acrescenta a conferência na compilação.

## O modelo

Uma **tarefa** é uma função rodando ao mesmo tempo que as outras, com a sua própria pilha. Qualquer função serve. Não existe função de um tipo especial, nem palavra a escrever em cada chamada que pode esperar.

Toda tarefa pertence a um **grupo**, e o grupo declara `Linear`: ele precisa chegar ao `join`, que espera todas as tarefas. Disso saem três consequências:

- não existe tarefa solta, que continua rodando depois que quem a criou foi embora;
- uma tarefa pode usar as variáveis da função que criou o grupo, porque a função não termina antes dela;
- um trap numa tarefa para o programa, como qualquer trap, a não ser que o grupo seja supervisionado, como você verá adiante.

| Operação | O que faz |
| --- | --- |
| `task.group()` | Cria um grupo, com as pilhas fornecidas pelo sistema operacional |
| `task.group_in(allocator)` | Cria um grupo, com as pilhas tiradas de um alocador, no tamanho exato |
| `task.supervised()` | Cria um grupo em que a falha de uma tarefa não para o programa |
| `workers.spawn(closure)` | Cria uma tarefa que roda a closure, com variáveis emprestadas |
| `workers.start(job)` | Cria uma tarefa que passa a ser dona de `job` e chama `job.run()` |
| `workers.start_at(priority, job)` | O mesmo, com uma prioridade |
| `workers.spawn_sized(bytes, closure)`, `workers.start_sized(bytes, job)` | O mesmo, com o tamanho da pilha declarado |
| `workers.stop()` | Avisa as tarefas do grupo, e as dos grupos que elas criaram, de que é hora de terminar |
| `workers.join()` | Espera todas terminarem, e encerra o grupo |
| `task.stopping()` | Dentro de uma tarefa, diz se o grupo dela pediu para parar. Na `main` é sempre `false` |
| `task.sleep(duration)` | Põe a tarefa para dormir por um `time.Duration` |
| `task.yield()` | Cede a vez às outras tarefas |

Num computador, as tarefas são distribuídas entre as threads do sistema operacional, e pode haver muito mais tarefas do que threads. Uma tarefa que espera, por um canal, por um temporizador ou pela rede, cede a thread a outra. Num microcontrolador, o mesmo papel é feito por um escalonador pequeno da biblioteca, e `task.group_in` é a única forma de criar um grupo, porque ali não há sistema operacional para fornecer pilhas. Usar `task.group` ou `task.supervised` num chip é o erro `E0305`.

### Quem roda, e por quanto tempo

Uma tarefa não precisa ceder a vez para que as outras andem. Um laço longo numa tarefa atrasa as outras, e não as impede de rodar, em todo alvo.

Num microcontrolador, um temporizador do chip troca as tarefas por tempo, a cada 10 milissegundos, e só quando há outra pronta com a mesma prioridade ou uma maior. Num computador, quem divide o processador é o sistema operacional. O escalonador começa com uma thread por núcleo. Se uma tarefa ocupa a sua por mais de 10 milissegundos, e há outras prontas à espera, ele põe mais uma thread para atendê-las, e o sistema reparte o tempo entre todas. O mesmo acontece com uma tarefa que espera dentro do sistema, como a que lê uma linha do teclado. Nada disso custa ao seu laço: o compilador não põe nenhuma conferência dentro dele.

O programa usa no máximo 512 threads. Só um programa com mais de 500 contas longas ao mesmo tempo chega a esse número, e nele uma tarefa pronta pode ter de esperar que uma das contas acabe.

Por padrão, todas as tarefas têm a mesma prioridade. Num equipamento, algumas não podem esperar: a que controla um motor importa mais que a que atualiza a tela. `start_at` dá uma prioridade à tarefa, e uma tarefa pronta de prioridade maior sempre passa na frente:

```c,grizzly
    workers.start_at(task.Priority.High, motor);
    workers.start(display);
```

São três: `task.Priority.Low`, `Normal` e `High`. Num computador a prioridade decide quem entra quando uma thread fica livre, e não tira do lugar quem já está rodando.

As prioridades trazem um defeito clássico, a inversão: uma tarefa importante espera por uma trava que está com uma tarefa sem importância, que por sua vez não consegue rodar. O `Mutex` desta biblioteca empresta a prioridade de quem espera a quem segura a trava, e o defeito não acontece.

### Parar é um pedido

`stop` não interrompe ninguém. Depois dele, `task.stopping()` devolve `true` nas tarefas do grupo, e as esperas delas terminam: `task.sleep` retorna na hora, um `send` que esperaria devolve `false`, e um `receive` que esperaria devolve `none`.

Só as esperas mudam. Se há um valor na fila, `receive` ainda o entrega, e se há lugar, `send` ainda envia. Uma tarefa que retira valores até receber `none` esvazia o canal antes de sair, e nada do que já foi enviado se perde.

### O que duas tarefas escrevem na tela

O que uma chamada de `io.print`, `io.println` ou `io.write` escreve sai inteiro. As linhas de duas tarefas podem se alternar em qualquer ordem, e uma nunca aparece no meio da outra. Duas chamadas seguidas são duas escritas, e outra tarefa pode escrever entre elas. Para que um texto de várias linhas saia junto, monte-o num `Text` e escreva-o de uma vez.

## O que atravessa de uma tarefa para outra

Não há regra nova aqui. As duas regras das referências, do Capítulo 6, são suficientes.

**Por empréstimo, com `spawn`.** A closure captura variáveis para leitura ou para escrita, e fica em uso até o `join`. Um nome entre colchetes, como em `[job] () => ...`, vai para dentro da tarefa em vez de ser emprestado. Várias tarefas podem ler a mesma variável. Só uma pode alterá-la, e nesse caso nenhuma outra pode sequer lê-la. Foi o erro `E0501` do Capítulo 25.

**Por entrega, com `start` ou por um canal.** O valor muda de dono. Quem entregou não pode mais usá-lo, e portanto não sobra ninguém com quem disputar.

Um valor entregue pode conter referências, desde que apontem para algo que dure mais que o grupo. O sensor do Capítulo 25 guardava um `const i32[]` para uma tabela, e isso era aceito porque a tabela existia antes do grupo e continuava existindo depois do `join`.

### Pools e tarefas

Um pool conta como uma variável, e a regra vale para ele. O compilador sabe quais pools cada função altera, como você viu no Capítulo 24, e sabe portanto quais pools cada tarefa altera:

**Não compila**

```c,grizzly
pool Timers : Timer[16];

void main() {
    task.Group workers = task.group();
    workers.spawn(() => arm_all());
    workers.spawn(() => expire_old());
    workers.join();
}
```

```console
error[E0501]: `Timers` is changed by two tasks at the same time
 --> exemplo.grz:6:25
  |
6 |     workers.spawn(() => expire_old());
  |                         ^^^^^^^^^^^^ `expire_old` changes the pool `Timers`
  note: the task on line 5 calls `arm_all`, which also changes `Timers`
  note: both tasks run until `workers.join()` on line 7
  help: let one task own the pool, and send it requests through a `Channel`
```

A sugestão da mensagem é o desenho mais comum: uma tarefa é a dona do pool, e as outras pedem a ela o que precisam.

### Arenas e tarefas

Uma arena também é uma variável, e distribuir memória a altera. Duas tarefas não podem alocar na mesma arena:

**Não compila**

```c,grizzly
void main() {
    u8[1024] space = {};
    mem.Arena arena = mem.arena(&space);
    task.Group workers = task.group();
    workers.spawn(() => fill(arena));
    workers.spawn(() => fill(arena));
    workers.join();
}
```

```console
error[E0501]: `arena` is used for writing by two tasks at the same time
 --> exemplo.grz:6:25
  |
6 |     workers.spawn(() => fill(arena));
  |                         ^^^^^^^^^^^ second use, in another task
  note: handing out memory changes the arena
  help: give each task its own arena
```

O mesmo vale para quem guarda a arena dentro de si. Uma `List` criada com `arena` pede memória a ela quando cresce, e por isso duas tarefas não podem usar duas listas da mesma arena, mesmo que cada uma tenha a sua. O `mem.heap` é a exceção: ele foi feito para ser pedido de várias tarefas ao mesmo tempo.

## Canais

Um canal é uma fila de capacidade fixa, com pontas de envio e de recebimento.

| Operação | O que faz |
| --- | --- |
| `Channel<T, N> ch = {};` | Cria um canal de até `N` valores |
| `ch.sender()` | Cria uma ponta de envio, um `Sender<T>`. Pode haver várias |
| `ch.receiver()` | Cria uma ponta de recebimento, um `Receiver<T>`. Pode haver várias, e cada valor chega a uma só |
| `tx.send(value)` | Põe um valor, esperando se estiver cheio. `false` se ninguém mais vai receber |
| `tx.try_send(value)` | Põe um valor sem esperar. Devolve um `T?`: `none` se foi enviado, e o próprio valor se não foi |
| `rx.receive()` | Retira um valor, esperando se estiver vazio. `none` se o canal se encerrou |
| `rx.try_receive()` | Retira um valor sem esperar. Devolve um `T?` |

Um canal não é fechado por ninguém. Ele se encerra quando a última ponta de envio deixa de existir e a fila esvazia, e as pontas deixam de existir pelo `Drop`. Os dois defeitos clássicos de Go com canais, fechar duas vezes e enviar para um canal fechado, não têm como ser escritos. Os valores que ainda estavam na fila quando o canal deixa de existir terminam com ele, com o `drop` de cada um.

Um canal sem nenhuma ponta de envio pode ser um canal que acabou, ou um que ainda não começou. A diferença é se já houve uma: antes de a primeira ser criada, quem recebe espera. Com as pontas de recebimento é igual. Por isso, quem cria tarefas num laço guarda uma ponta de cada lado até a última começar: sem ela, as primeiras tarefas podem terminar, e encerrar o canal, antes de as outras receberem as suas.

A capacidade fixa é uma escolha. Um canal sem limite esconde o problema de um produtor mais rápido que o consumidor até a memória acabar. Com limite, o produtor espera, e o programa encontra o seu ritmo.

### `select`

O `select` espera por várias coisas e executa o caso da primeira que puder acontecer. Se mais de uma puder, uma delas é escolhida, sem ordem garantida.

| Caso | Acontece quando |
| --- | --- |
| `case rx.receive() is some value { ... } else { ... }` | Chegou um valor. O `else` roda se o canal se encerrou |
| `case tx.send(value) { ... } else { ... }` | Coube, e o valor foi enviado. O `else` roda se ninguém mais vai receber |
| `case timer.done()` | O temporizador venceu |
| `case task.stopped()` | O grupo pediu para parar |
| `case workers.failed() is some info` | Uma tarefa de um grupo supervisionado falhou |
| `default` | Nenhum dos outros pode acontecer agora. Com ele, o `select` não espera |

Uma espera num canal tem dois resultados, e o compilador exige o `else`. É a regra do `switch` sobre enums: nenhum resultado possível fica sem resposta.

Um `case tx.send(value)` que não foi o escolhido não gasta o valor: ele continua na variável. O `break` e o `continue` dentro de um caso são do laço em volta do `select`, como os de dentro de um `switch`.

### O tempo

Os temporizadores vêm de `std.time`. Um tempo é um `time.Duration`, e nunca um número solto:

| Operação | O que faz |
| --- | --- |
| `time.us(n)`, `time.ms(n)`, `time.s(n)` e `time.min(n)` | Criam um `time.Duration`. Dois deles se somam e se comparam |
| `time.timer(duration)` | Cria um `time.Timer`, que vence uma vez. A espera é `timer.done()` |
| `time.ticker(duration)` | Cria um `time.Ticker`, que vence repetidamente. A espera é `ticker.tick()` |

Um `Ticker` não acumula. Se o programa demorou e três tiques passaram sem ninguém os esperar, o próximo `tick()` vale pelos três.

## Rede

As tarefas foram desenhadas para programas que esperam por muitas coisas ao mesmo tempo, e o exemplo maior disso é um servidor. A biblioteca padrão traz a rede pronta, sobre o mesmo modelo:

| Módulo | O que oferece |
| --- | --- |
| `std.net` | Conexões TCP e pacotes UDP, endereços e nomes |
| `std.tls` | Conexões cifradas |
| `std.http` | Cliente e servidor HTTP |
| `std.process` | Outros programas: iniciar, conversar, encerrar. E o caminho do próprio programa |
| `std.serial` | Portas seriais do computador, para falar com um equipamento |
| `std.crypto` | Resumos, assinaturas e números aleatórios seguros |

Um servidor que devolve o que recebe cabe em poucas linhas:

```c,grizzly
import std.net;
import std.task;

void!net.Error main() {
    net.Listener listener = try net.listen("0.0.0.0:7000");
    task.Group workers = task.group();
    while (listener.accept() is ok stream) {
        Echo job = { .stream = stream };
        workers.start(job);
    }
    workers.stop();
    workers.join();
}

struct Echo : task.Job {
    net.Stream stream;

    void run(Self job) {
        u8[1024] buffer = {};
        while (true) {
            const u8[] data = try job.stream.read(&buffer) else {
                break;
            }
            if (data.len() == 0) {
                break;
            }
            _ = job.stream.write(data);
        }
    }
}
```

Cada conexão é uma tarefa, dona da sua `net.Stream`. O código de cada uma é escrito em linha reta: ler, conferir, escrever. Quando `read` não tem dados, a tarefa espera e cede a thread a outra, e dez mil conexões paradas não ocupam dez mil threads.

Não há uma segunda forma de escrever funções para isso. Em outras linguagens, o código que espera pela rede precisa ser marcado, com `async`, e só pode ser chamado por código também marcado. Aqui `read` é uma função comum, e a mesma função serve dentro e fora de uma tarefa.

A `net.Stream` tem `Drop`, e a conexão se fecha quando a tarefa termina, por qualquer caminho. Uma leitura vazia quer dizer que o outro lado fechou.

### Um pedido HTTP, lido aos poucos

Muitos serviços respondem aos poucos: a resposta começa a chegar antes de estar pronta, e pode levar minutos. O cliente de `std.http` entrega o corpo do mesmo jeito que uma conexão entrega bytes, em pedaços, com `read`:

```c,grizzly
import std.http;
import std.io;
import std.time;

void!http.Error ask(str url, str question) {
    http.Client client = http.client();
    client.limit = time.s(60);

    http.Response response = try client.post(url, question);
    if (response.status != 200) {
        return http.Error.Status;
    }

    u8[4096] buffer = {};
    while (true) {
        const u8[] chunk = try response.read(&buffer);
        if (chunk.len() == 0) {
            break;
        }
        io.write(chunk);
    }
}
```

O programa escreve cada pedaço assim que ele chega. A memória usada é a do `buffer`, seja a resposta de mil bytes ou de um milhão. `io.write` escreve bytes como vieram. Ela existe porque um pedaço não é um `str`: ele pode terminar no meio de uma letra acentuada, que só se completa no pedaço seguinte.

| Operação | O que faz |
| --- | --- |
| `client.get(url)` e `client.post(url, body)` | Enviam o pedido e devolvem a resposta assim que o cabeçalho chega. O corpo é um `const u8[]`, e portanto um `str` também serve |
| `client.send(request)` | O mesmo, com método, cabeçalhos e corpo escolhidos por você |
| `client.limit` | O tempo máximo de um pedido inteiro. Passado ele, a leitura devolve `http.Error.Timeout` |
| `response.status` e `response.header(name)` | O código da resposta, e um cabeçalho |
| `response.read(&buffer)` | O próximo pedaço do corpo. Um pedaço vazio é o fim |
| `response.lines(&buffer)` | Um iterador sobre as linhas do corpo, para respostas em que cada linha é um evento |
| `response.text(alloc)` | O corpo inteiro num `Text`, quando ele é pequeno |

Um endereço que começa com `https` usa `std.tls` por baixo, sem que você peça. A `Response` tem `Drop`, e a conexão se fecha, ou volta para o cliente reaproveitar, quando ela sai de escopo.

Todo pedido tem limite de tempo. Um cliente sem limite é um programa que um dia para à espera de um servidor que não vai responder, e por isso `client.limit` nasce com 30 segundos, e não com "para sempre".

### Outros programas

Um programa que coordena outros, como uma ferramenta de compilação, um servidor de integração contínua ou o programa que conduz um agente de IA e roda os comandos que ele pede, precisa iniciar processos, conversar com eles e encerrá-los. Isso é `std.process`:

```c,grizzly
import std.io;
import std.process;
import std.time;

void!process.Error main() {
    process.Child child = try process.start({ "git", "status", "--short" });

    u8[4096] buffer = {};
    while (true) {
        const u8[] data = try child.output.read(&buffer);
        if (data.len() == 0) {
            break;
        }
        io.write(data);
    }

    process.Exit exit = try child.wait(time.s(10));
    io.println("terminou com código {exit.code}");
}
```

| Operação | O que faz |
| --- | --- |
| `process.start(args)` | Inicia o programa e devolve um `Child` |
| `process.start_in(args, limits)` | Inicia o programa só com as permissões da lista, como a próxima seção mostra |
| `child.input` | O que o processo lê. Tem `write` e `close` |
| `child.output` e `child.errors` | O que o processo escreve. Têm `read`, como uma conexão |
| `child.wait(limit)` | Espera o fim e devolve o código de saída. Passado o limite, devolve `process.Error.Timeout`, e o processo continua |
| `child.kill()` | Encerra o processo, e os que ele tiver iniciado |
| `process.run(args, alloc, limit)` | O caso simples: roda até o fim e devolve o código e a saída inteira |

Três escolhas deste módulo vêm de defeitos conhecidos.

**O comando é uma lista, e nunca um texto.** `{ "git", "status", "--short" }` são três argumentos, entregues ao programa como estão. Não há um interpretador de comandos no meio, e um nome de arquivo com espaço, aspas ou ponto e vírgula não vira um segundo comando. Quando o que roda vem de fora, de um usuário ou de um modelo de linguagem, essa é a diferença entre um argumento estranho e um comando injetado.

**Nenhum processo fica para trás.** `Child` tem `Drop`. Se o valor sai de escopo sem um `wait`, por um `try` que devolveu um erro ou por uma tarefa que foi parada, o processo é encerrado e aguardado. Um programa que fica dias no ar não acumula processos esquecidos.

**Esperar tem limite.** `wait` e `run` pedem o tempo máximo. Um processo que travou vira um erro que o programa trata.

A leitura da saída e a espera são funções comuns, que cedem a thread enquanto aguardam. Para rodar dez ferramentas ao mesmo tempo, cada uma vai numa tarefa de um grupo, com o `Child` como dono, e os resultados voltam por um canal. Parar o grupo encerra as dez.

### Um processo com permissões reduzidas

`process.start` entrega ao programa novo tudo o que o seu programa pode: os mesmos arquivos, a mesma rede, as mesmas variáveis de ambiente. Para um compilador chamado pela sua ferramenta, está certo. Para um comando que veio de fora, escolhido por um usuário ou por um modelo de linguagem, é demais.

`process.start_in` parte do contrário. O processo nasce sem nada, e recebe só o que a lista de permissões concede:

```c,grizzly
import std.process;
import std.time;

process.Exit!process.Error run_tool(const str[] command) {
    process.Limits limits = {
        .dir = "work",
        .read = { "work", "tools" },
        .write = { "work/out" },
        .network = false,
        .memory = 256 * 1024 * 1024,
        .cpu = time.s(20),
        .processes = 8,
    };
    process.Child child = try process.start_in(command, limits);
    return try child.wait(time.s(60));
}
```

| Campo | O que concede | Se você não disser |
| --- | --- | --- |
| `dir` | A pasta em que o processo começa | A pasta atual |
| `read` | As pastas que ele pode ler | Só o próprio programa e as bibliotecas do sistema de que ele precisa para iniciar |
| `write` | As pastas em que ele pode escrever | Nenhuma |
| `network` | O uso da rede | Sem rede |
| `env` | As variáveis de ambiente que ele enxerga | Nenhuma |
| `memory` | A memória máxima, em bytes | Sem teto |
| `cpu` | O tempo máximo de processador | Sem teto |
| `processes` | Quantos processos ele pode criar | Nenhum além dele |

O que não está na lista não existe para o processo. Uma tentativa de abrir um arquivo de fora falha dentro dele, como se o arquivo não estivesse lá. Passar do teto de memória ou de processador encerra o processo, e `wait` conta o motivo em `exit.reason`.

As variáveis de ambiente merecem atenção. É nelas que costumam morar chaves e senhas, e um processo iniciado sem cuidado as herda todas. Com `start_in`, só passam as que você listar.

Quem cumpre as permissões é o sistema operacional, e cada um tem os seus meios. A regra do módulo é não fingir: se o sistema em que o programa roda não consegue cumprir uma permissão pedida, `start_in` devolve `process.Error.Unsupported` e não inicia nada. Rodar sem a proteção e seguir em frente seria o pior resultado possível, porque o programa acreditaria numa garantia que não tem. `process.supports(limits)` responde a mesma pergunta de antemão, para o programa avisar na partida, e não no meio do trabalho.

Vale saber o limite. Isto é a proteção que o sistema operacional oferece a um processo, e basta para conter um engano ou um comando malicioso comum. Para rodar código de quem pode atacar o próprio sistema, o passo seguinte é uma máquina virtual, e o processo iniciado por `start_in` pode ser o programa que a controla.

### Onde está o próprio programa

Um programa às vezes precisa de um arquivo que fica ao lado dele, como uma configuração de fábrica ou uma imagem. A pasta atual não serve para achá-lo, porque é a de quem chamou. `process.executable()` devolve o caminho do próprio programa:

```c,grizzly
import std.io;
import std.process;

void!process.Error main() {
    str path = try process.executable();
    io.println("{path}");
}
```

O caminho é absoluto, com os links simbólicos resolvidos. Quem responde é o sistema operacional, e não o nome com que o programa foi chamado, que quem chama escolhe. O texto vive até o fim do programa, e por isso a função não pede um alocador. O sistema é consultado uma vez, na primeira chamada, e todas as tarefas recebem a mesma resposta.

O erro é `process.Error.NotFound` se o arquivo foi apagado ou trocado enquanto o programa rodava, `process.Error.NotText` se o caminho não é um texto UTF-8 válido, e `process.Error.Other` para o resto. Use o caminho para achar arquivos, e não para decidir se algo é de confiança: o arquivo pode ser trocado logo depois da resposta.

Como `std.io` e `std.fs`, o módulo só existe em alvos com sistema operacional.

### Uma porta serial

Um programa de computador que conversa com um equipamento, como uma placa ligada por um cabo USB, usa uma porta serial. É o outro lado do driver do Capítulo 29. Isso é `std.serial`:

```c,grizzly
import std.io;
import std.serial;
import std.time;

void!serial.Error main() {
    serial.Port port = try serial.open("/dev/ttyACM0", 115_200);
    port.limit = time.s(2);

    try port.write("read 4\n");

    u8[64] buffer = {};
    const u8[] answer = try port.read(&buffer);
    io.write(answer);
}
```

| Operação | O que faz |
| --- | --- |
| `serial.open(name, baud)` | Abre a porta com 8 bits por byte, sem paridade e com um bit de parada, que é o que quase todo equipamento usa |
| `serial.open_with(name, settings)` | O mesmo, com `bits`, `parity` e `stop` escolhidos numa `serial.Settings` |
| `serial.ports()` | Um iterador sobre os nomes das portas que o sistema tem no momento |
| `port.write(bytes)` | Envia os bytes |
| `port.read(&buffer)` | Os próximos bytes recebidos, como numa conexão. Espera até `port.limit`, e depois devolve `serial.Error.Timeout` |
| `port.limit` | O tempo máximo de uma leitura. Nasce com 30 segundos |

O nome da porta é o que o sistema operacional usa: `/dev/ttyACM0` ou `/dev/ttyUSB0` no Linux, `/dev/cu.usbmodem101` no macOS, `COM3` no Windows. Um programa que roda em mais de um sistema recebe o nome de fora, pela linha de comando ou por um arquivo de configuração como o do Capítulo 11, ou o escolhe entre os de `serial.ports()`.

Uma velocidade que a porta não aceita é o erro `serial.Error.Unsupported`, devolvido por `open`. Uma porta que outro programa já abriu é `serial.Error.Busy`. A `Port` tem `Drop`, e a porta é liberada quando o valor sai de escopo.

A leitura tem limite, como tudo o que espera neste capítulo. Um equipamento desligado ou um cabo solto viram um erro que o programa trata, e não uma espera sem fim.

O módulo só existe em alvos com sistema operacional. Num microcontrolador, a porta serial é o periférico que o seu programa controla, com um driver como o do Capítulo 29.

## A pilha de cada tarefa

Cada tarefa tem a sua pilha, e a pergunta de sempre é de que tamanho. Pequena demais, ela estoura. Grande demais, mil tarefas não cabem na memória. Em C a resposta é um palpite, e o estouro corrompe a memória vizinha em silêncio.

Em Grizzly o compilador conhece todas as funções do programa, e na maior parte dos casos consegue somar quanto de pilha uma tarefa pode chegar a usar: o caminho mais fundo de chamadas a partir da função dela. Numa chamada por um valor `fn` ou por um `dyn`, ele conta a função mais funda que o programa guarda ali. O cálculo só não é possível quando uma função pode chegar a chamar a si mesma, porque aí a profundidade depende dos dados.

De onde vem a pilha depende do grupo:

| O grupo | O compilador calcula o tamanho | Não calcula |
| --- | --- | --- |
| `task.group()` | Cresce sob demanda até um limite. Passar dele é o trap `stack` | O mesmo |
| `task.group_in(arena)` | Tem o tamanho exato. Não pode estourar, e nada é conferido ao rodar | Tem o tamanho que você declarar. Passar dele é o trap `stack` |

### A pilha que cresce

Em `task.group()`, o sistema operacional reserva uma faixa de endereços para a pilha e só entrega memória de verdade para as partes que forem usadas. A pilha cresce sem mudar de lugar, e por isso as referências para variáveis locais continuam valendo. O limite é de 1 MiB por tarefa, e a recursão sem fim da `main` termina no mesmo trap `stack`.

Uma tarefa parada ocupa poucos kilobytes. O sistema também limita quantas pilhas um programa pode ter: no Linux, sem mudar a configuração, são cerca de 32 mil tarefas ao mesmo tempo. Quando não há lugar para mais uma, o trap é `stack`, na linha do `spawn` ou do `start`.

### A pilha de tamanho exato

Uma tarefa simples precisa de algumas centenas de bytes, e não de um mínimo fixo de alguns kilobytes. Em `task.group_in`, as pilhas saem de um alocador, uma ao lado da outra, cada uma com o tamanho calculado:

```c,grizzly
import std.io;
import std.mem;
import std.sync: Channel, Receiver, Sender;
import std.task;

void main() {
    u8[262_144] space = {};
    mem.Arena arena = mem.arena(&space);
    Channel<i32, 4> done = {};

    task.Group workers = task.group_in(arena);
    for (n in 1..101) {
        Sender<i32> output = done.sender();
        Double job = { .n = n, .output = output };
        workers.start(job);
    }

    Receiver<i32> input = done.receiver();
    i32 total = 0;
    while (input.receive() is some value) {
        total += value;
    }
    workers.join();
    io.println("{total}");
}

struct Double : task.Job {
    i32 n;
    Sender<i32> output;

    void run(Self job) {
        _ = job.output.send(job.n * 2);
    }
}
```

```console
$ grizzly run hundred.grz
10100
```

As cem tarefas esperam ao mesmo tempo, e as pilhas de todas cabem nos 256 KiB de `space`. Com `--release` caberiam umas duzentas.

A pilha de uma tarefa que terminou serve à próxima do mesmo tipo. O alocador fica emprestado ao grupo até o `join`, que devolve tudo a ele. Quando ele não tem memória para mais uma tarefa, o trap é `stack`, na linha que a cria.

Uma pilha assim não tem para onde crescer. Se o tamanho não pode ser calculado, o compilador pede o número:

**Não compila**

```c,grizzly
void main() {
    task.Group workers = task.group_in(arena);
    workers.spawn(() => walk(root));
    workers.join();
}

void walk(Nodes.Id node) {
    for (child in Nodes[node].children) {
        walk(child);
    }
}
```

```console
error[E0512]: the stack this task needs cannot be calculated, and in this group it cannot grow
 --> exemplo.grz:3:13
  |
3 |     workers.spawn(() => walk(root));
  |             ^^^^^ `walk` calls itself
  help: give the size, as in `workers.spawn_sized(4096, () => walk(root))`
```

### O tamanho declarado

`spawn_sized` e `start_sized` recebem o tamanho da pilha em bytes, uma constante, antes da closure ou do trabalho. Valem nos dois tipos de grupo, e o que o número quer dizer depende do cálculo:

- quando o compilador não consegue calcular, o número é o tamanho da pilha. Passar dele é o trap `stack`, na função que não coube, e nada é escrito fora da pilha;
- quando consegue, o número é um teto. Se a tarefa pode precisar de mais do que ele, o programa não compila, com o mesmo erro `E0512`, que mostra os dois números.

O teto serve para um programa que tem um orçamento de memória: se uma mudança distante deixar a tarefa mais funda, você fica sabendo ao compilar.

O tamanho de cada função é o que o compilador C usou, e por isso só é conhecido depois que ele roda. `grizzly build`, `grizzly run` e `grizzly test` conferem o teto, e `grizzly check`, que não chama o compilador C, não. Pela mesma razão, os números da compilação de desenvolvimento são maiores que os de `--release`.

O comando `grizzly build --stacks` mostra o resultado para cada tarefa do programa:

```console
$ grizzly build --release --stacks sensor-pipeline.grz
task          stack
Sensor.run    864 bytes
main          1024 bytes
```

Os números mudam com o sistema e com a versão do compilador C. Uma closure aparece pelo arquivo e pela linha onde a tarefa é criada. Quando não há número, a linha diz por quê, como em `walk calls itself`.

O número conta todas as funções do programa e da biblioteca de Grizzly, e não as da biblioteca C, que nenhum compilador informa. Uma tarefa cuja pilha não cresce chama a biblioteca C na pilha da thread, e por isso o tamanho dela é exato. Quando ela cresce, essas chamadas usam a própria pilha da tarefa, que aumenta o que for preciso.

### Qual grupo usar

Comece por `task.group()`. Ele aceita qualquer tarefa e não pede nenhum número.

Quando o programa mantém milhares de tarefas ao mesmo tempo, prefira `task.group_in`. Cada tarefa parada ocupa só a pilha calculada, em vez de uma página inteira de memória, e o programa usa bem menos memória.

Em troca, cada tarefa precisa caber no tamanho calculado, ou no que você declarar.

## Dados divididos

Canais resolvem a maior parte dos casos. Para o resto há dois tipos em `std.sync`, feitos para serem alterados por várias tarefas. Os métodos deles recebem o valor para leitura, e por isso várias tarefas podem usá-los ao mesmo tempo.

### `Atomic<T>`

Um atômico guarda um número inteiro de até 64 bits ou um `bool`, e cada operação acontece de uma vez, sem meio do caminho. Ele começa em zero com `{}`, ou em outro valor com `sync.atomic(5)`.

| Operação | O que faz |
| --- | --- |
| `get()` e `set(value)` | Lê, e grava |
| `add(n)` e `sub(n)` | Soma e subtrai, devolvendo o valor anterior |
| `swap(value)` | Grava, devolvendo o valor anterior |
| `compare_set(expected, value)` | Grava só se o valor atual for o esperado, e diz se gravou |

`add` e `sub` existem só para os números. Uma soma que não cabe no tipo é o trap `overflow`, como a do operador `+`. Todas as tarefas veem as operações na mesma ordem, de todos os atômicos do programa.

Cada operação é indivisível. Uma sequência de duas não é:

```c,grizzly
    total.set(total.get() + 1);
```

Esta linha compila, e está errada. Entre o `get` e o `set`, outra tarefa pode ter somado, e essa soma se perde. Não é uma corrida de dados, porque cada acesso é seguro. É um erro de lógica, e o compilador não enxerga erros de lógica. Aqui a operação certa é `total.add(1)`.

### `Mutex<T>`

Uma **trava** protege um valor de qualquer tipo. O valor só é alcançado dentro de `lock`, que recebe uma closure:

```c,grizzly
struct Stats {
    u32 count;
    i32 highest;
}

Mutex<Stats> stats = {};

void record(i32 value) {
    stats.lock(s => {
        s.count += 1;
        if (value > s.highest) {
            s.highest = value;
        }
    });
}
```

`lock` espera a trava ficar livre, entrega à closure uma referência para o valor, e solta a trava quando a closure termina, também se for por um `return` ou um `try`. Não existe `unlock` para esquecer. A referência `s` não pode ser guardada nem devolvida, pela regra que vale para toda referência, e portanto não há como mexer no valor fora da trava. As duas alterações acima acontecem juntas: nenhuma outra tarefa vê `count` atualizado e `highest` ainda antigo.

Em C, a trava e o dado são duas variáveis, e lembrar de pegar a primeira antes de mexer na segunda é uma convenção. Aqui o dado está dentro da trava.

O que a closure devolve, `lock` devolve. É assim que se lê um valor protegido:

```c,grizzly
    u32 count = stats.lock(s => s.count);
```

Com `{}` o valor começa em zero. Para começar com outro, `sync.mutex(value)` move o valor para dentro da trava.

Enquanto uma tarefa espera uma trava, a thread dela roda outras. Uma trava que fica livre é de quem a pedir primeiro, e uma tarefa que já está rodando pode passar na frente de quem espera, porque acordar a outra leva tempo. Isso tem um limite: quem espera há mais de 1 ms recebe a trava antes de todos, e assim ninguém espera para sempre. `workers.stop()` não interrompe essa espera, porque `lock` sempre roda a closure e não tem como dizer que desistiu. Isso não costuma importar: uma trava é segurada por pouco tempo. Esperar um canal ou dormir de dentro da closure é permitido, e faz todos os outros esperarem junto.

### A ordem das travas

O defeito clássico das travas é o **deadlock**: uma tarefa segura a trava A e espera a B, enquanto outra segura a B e espera a A. Nenhuma das duas volta a andar.

O compilador registra quais travas cada função pega, e em que ordem, como faz com os pools. Duas ordens opostas no mesmo programa são um erro de compilação:

**Não compila**

```c,grizzly
Mutex<Account> savings = {};
Mutex<Account> checking = {};

void deposit(u32 amount) {
    savings.lock(s => {
        checking.lock(c => {
            c.balance -= amount;
            s.balance += amount;
        });
    });
}

void withdraw(u32 amount) {
    checking.lock(c => {
        savings.lock(s => {
            s.balance -= amount;
            c.balance += amount;
        });
    });
}
```

```console
error[E0511]: `savings` is locked while `checking` is held, and elsewhere the order is the opposite
 --> exemplo.grz:15:9
   |
15 |         savings.lock(s => {
   |         ^^^^^^^ `checking` is held here
  note: `deposit` locks `savings` first and then `checking`, on line 6
  note: two tasks running these functions can wait for each other forever
  help: lock the two in the same order everywhere
```

Pegar de novo uma trava que a própria tarefa já segura, de dentro da closure do `lock`, é o mesmo erro: a tarefa esperaria por si mesma.

O erro aparece mesmo que as duas funções nunca tenham rodado ao mesmo tempo num teste, e vale para uma volta de qualquer tamanho: a primeira antes da segunda, a segunda antes da terceira e a terceira antes da primeira.

O compilador conhece uma trava pelo nome: a global, a variável da função, ou o campo do tipo em que ela está. As contas de uma lista têm todas a sua trava no mesmo campo, e por isso contam como uma só. Pegar duas delas, uma dentro da outra, é o erro acima. Para isso existe `sync.lock_both`, que pega duas travas do mesmo tipo numa ordem fixa, qualquer que seja a ordem dos argumentos:

```c,grizzly
struct Account {
    Mutex<u32> balance;
}

void transfer(const ref Account source, const ref Account target, u32 amount) {
    sync.lock_both(source.balance, target.balance, (a, b) => {
        a -= amount;
        b += amount;
    });
}
```

Entregar a mesma trava nos dois lugares é o trap `contract`.

Uma referência a uma trava tem o nome da trava de onde ela saiu. Quando só a execução diz qual é, porque a referência veio de uma função, de um `switch` ou de um slice guardado num struct, a trava pode ser qualquer uma: sozinha ela pode ser pega, mas junto com outra é o `E0511`.

Há um caso que só aparece ao rodar: criar um grupo de dentro da closure de um `lock`, e esperar por ele ali, com uma tarefa que precisa da mesma trava. O programa para com o trap `deadlock`.

### Um array em duas partes

Duas tarefas não podem alterar o mesmo array, nem quando cada uma só mexe na sua metade: o compilador não sabe quais índices cada uma vai usar. `slice.split` divide os elementos em duas partes que não se tocam, e entrega as duas a uma closure:

```c,grizzly
import std.slice;
import std.task;

void main() {
    u32[8] squares = {};
    slice.split(&squares, 4, (left, right) => {
        task.Group workers = task.group();
        workers.spawn(() => fill(&left, 0));
        workers.spawn(() => fill(&right, 4));
        workers.join();
    });
    assert(squares[7] == 49);
}

void fill(ref u32[] part, u32 first) {
    u32 n = first;
    for (i in 0..part.len()) {
        part[i] = n * n;
        n += 1;
    }
}
```

A primeira parte vai até o elemento 4, sem ele, e a segunda começa nele. Um ponto depois do fim é o trap `bounds`. Cada parte é um slice comum, e pode ser dividida de novo para mais tarefas. Enquanto a closure roda, `squares` está emprestado, e usá-lo ali dentro é o `E0501`.

## Variáveis globais

Uma variável declarada fora das funções é alcançada por todas as tarefas, e por isso só pode ser de um destes tipos:

| Global | Por que é segura |
| --- | --- |
| `const` | Ninguém altera |
| `Atomic<T>`, `Mutex<T>`, `Channel<T, N>` | Feitos para serem divididos |
| `pool` | O compilador confere quais tarefas o alteram |

```c,grizzly
import std.sync: Atomic, Mutex;

Atomic<u32> total = {};
pub Atomic<bool> ready = sync.atomic(false);
Mutex<Stats> stats = {};
```

Ela começa com `{}`, ou com `sync.atomic` ou `sync.mutex` de um valor constante, e existe até o fim do programa. O que ela guarda não termina ali, e um `drop` não roda, como num pool.

Uma global comum, como um `u32 counter` solto no módulo, não compila. Em C ela é a origem da maior parte das corridas de dados.

As interrupções de um microcontrolador seguem o mesmo modelo: para o compilador, um tratador de interrupção é uma tarefa que pode rodar a qualquer momento. O Capítulo 30 mostra as ferramentas próprias desse caso.

## O que o compilador sabe de cada função

Várias conferências deste capítulo e do Capítulo 24 dependem de o compilador saber o que uma função faz por dentro. Para cada função ele anota quatro coisas, e as leva em conta em toda chamada:

| O compilador anota | Para conferir |
| --- | --- |
| Quais pools a função altera | Que um pool não muda enquanto há uma referência para dentro dele |
| Quais travas ela pega, e em que ordem | Que não há ordens opostas |
| Se ela pode esperar | Que um tratador de interrupção nunca espera, como no Capítulo 30 |
| Quanta pilha ela usa | O tamanho da pilha de cada tarefa |

Você não escreve nada disso. O comando `grizzly doc` mostra as anotações de cada função pública, porque elas fazem parte do que a função promete a quem a usa.

Numa chamada comum, o compilador sabe qual função vai rodar. Numa closure entregue como argumento, também: ele vê a closure no lugar da chamada. Restam os dois casos em que a função só é conhecida ao rodar: um valor `fn` guardado num campo ou numa lista, e um `dyn`. Nesses casos o compilador supõe o pior. A função pode alterar qualquer pool, pegar qualquer trava e esperar:

**Não compila**

```c,grizzly
struct Rule {
    str name;
    bool fn(Tasks.Id) test;
}

void apply(Rule rule) {
    for (id in Tasks.ids()) {
        if (rule.test(id)) {
            io.println("{rule.name}: {Tasks[id].name}");
        }
    }
}
```

```console
error[E0501]: `rule.test` may change `Tasks` while a reference to it is still in use
 --> exemplo.grz:8:13
  |
8 |         if (rule.test(id)) {
  |             ^^^^^^^^^ a stored function, which the compiler cannot see
  note: the `for` on line 7 uses `Tasks` until line 11
  help: declare the field as `@pure bool fn(Tasks.Id) test`
```

Com uma trava segurada, a mesma chamada é o `E0511`, porque a função guardada pode pegar qualquer outra.

O atributo `@pure` num tipo `fn`, ou numa função de uma interface, é uma promessa conferida: a função não altera pools, não pega travas e não espera. O compilador a exige de toda função guardada ali, e passa a confiar nela nas chamadas. A maior parte das funções pequenas, como testes e comparações, cumpre a promessa sem esforço. O `@changes` do Capítulo 24 promete menos: diz quais pools a função pode alterar, e nada sobre travas e esperas.

## Quando uma tarefa falha

Um trap é um defeito do programa, e a resposta padrão é parar tudo. Para muitos programas é a resposta certa: seguir adiante com dados em estado desconhecido é pior do que parar.

Um servidor que atende mil clientes, ou um equipamento com várias funções independentes, quer outra coisa: que o defeito numa parte derrube só aquela parte. A ideia tem décadas de uso em centrais telefônicas, com a linguagem Erlang: cada tarefa é isolada, e quem a criou é avisado quando ela falha e decide o que fazer.

Um grupo criado com `task.supervised()` tem um tipo próprio, `task.Supervised`, e funciona assim:

```c,grizzly
void main() {
    Channel<Reading, 4> readings = {};
    Sender<Reading> spare = readings.sender();
    task.Supervised workers = task.supervised();
    workers.start(new_sensor(readings.sender()));

    Receiver<Reading> input = readings.receiver();
    while (true) {
        select {
            case input.receive() is some reading {
                io.println("{reading.place}: {reading.value}");
            } else {
                break;
            }
            case workers.failed() is some info {
                io.println("o sensor falhou: {info.kind}, reiniciando");
                workers.start(new_sensor(readings.sender()));
            }
        }
    }
    workers.join();
}
```

Quando uma tarefa de um grupo supervisionado gera um trap, só ela termina. A mensagem do trap é escrita como sempre, e o resto do programa continua. Tudo o que era dela é encerrado como se ela tivesse retornado: os `defer` e os `drop` rodam, do último para o primeiro, e as pontas de canal se fecham. Um grupo que ela tivesse criado para de rodar antes de ela terminar.

`workers.failed()` entrega um `task.Failure`, com o tipo do trap em `kind`, o arquivo em `file` e a linha em `line`, e o programa decide. Aqui ele cria um sensor novo. A ponta `spare`, que `main` não usa para enviar, mantém o canal aberto entre um sensor e outro: sem ela, o canal terminaria com o sensor que falhou, e o `select` poderia sair do laço antes de saber da falha. As falhas esperam em fila, na ordem em que aconteceram, e `join` não reclama das que ninguém pediu.

Fora de um `select`, `failed()` espera a próxima falha, e devolve `none` quando todas as tarefas do grupo terminaram. Um laço junta todas as falhas de um trabalho dividido:

```c,grizzly
import std.io;
import std.task;

void main() {
    task.Supervised workers = task.supervised();
    for (n in 0..4) {
        Share share = { .among = n };
        workers.start(share);
    }

    u32 failures = 0;
    while (workers.failed() is some info) {
        io.println("{info.kind} na linha {info.line}");
        failures += 1;
    }
    workers.join();
    io.println("{failures} de 4 falharam");
}

struct Share : task.Job {
    i32 among;

    void run(Self share) {
        i32 part = 100 / share.among;
        assert(part > 0);
    }
}
```

```console
$ grizzly run shares.grz
trap: div at shares.grz:24
div na linha 24
1 de 4 falharam
```

Dois traps param o programa mesmo num grupo supervisionado. Um é `stack`: uma pilha que acabou não tem lugar para rodar os `drop`. O outro é `deadlock`, que é um defeito do grupo, e não de uma tarefa. Um trap dentro de um `drop` ou de um `defer` que roda por causa de outro trap também para tudo.

O isolamento só é seguro porque a tarefa não divide nada. Por isso um grupo supervisionado só aceita `start`, com valores que passam a ser da tarefa. `spawn`, que empresta variáveis de quem criou o grupo, não compila nele: uma tarefa que morreu no meio de uma alteração deixaria a variável pela metade.

**Não compila**

```c,grizzly
void main() {
    i32 total = 0;
    task.Supervised workers = task.supervised();
    workers.spawn(() => {
        total += 1;
    });
    workers.join();
}
```

```console
error[E0513]: a supervised group does not lend variables to its tasks
 --> exemplo.grz:4:13
  |
4 |     workers.spawn(() => {
  |             ^^^^^ a task that fails could leave them half changed
  help: give the task what it needs, with `start`
```

Resta um caminho para dados pela metade, que é um `Mutex` alcançado pela tarefa. Se ela falha dentro de um `lock`, a trava fica marcada, e o próximo `lock` nela é um trap `poisoned`. O defeito não se espalha em silêncio.

Saber o que cada tarefa possui tem um preço, pago só pelo programa que chama `task.supervised()`: cada valor com `Drop` entra numa lista enquanto existe. Na maior parte dos programas a diferença não aparece. Num laço que só enche listas ela pode chegar a um décimo do tempo.

Use a supervisão nas fronteiras naturais do programa: uma tarefa por cliente, por sensor, por função do equipamento. Dentro de cada uma, um trap continua sendo o que sempre foi, um defeito a corrigir.

## O que o compilador não garante

Três defeitos continuam possíveis, e para cada um há uma defesa.

| Defeito | O que acontece |
| --- | --- |
| Corrida de dados | Não compila |
| Tarefa esquecida | Não compila |
| Uma tarefa que falha | Para o programa, ou só ela num grupo supervisionado |
| Estouro de pilha | Não compila, ou trap `stack` |
| Travas em ordens opostas | Não compila |
| Tarefas que esperam umas pelas outras por canais | Trap `deadlock` |
| Operações na ordem errada entre tarefas | Seu teste precisa pegar, e há uma ferramenta para isso |

### O trap `deadlock`

No Capítulo 25, um dos exercícios era apagar o `workers.stop()`. Os sensores enchem o canal e ficam esperando lugar. A `main` está no `join`, esperando os sensores. Ninguém vai receber:

**Gera trap**

```console
$ grizzly run sensor-pipeline.grz
...
trap: deadlock at sensor-pipeline.grz:71
  main: waiting in `join`
  Sensor.run: waiting in `send`, the channel is full
  Sensor.run: waiting in `send`, the channel is full
```

O escalonador percebe que todas as tarefas de um grupo, e quem espera por elas, estão paradas, e que nada de fora pode acordá-las: nenhum temporizador, nenhuma entrada. Em vez de um programa mudo, você recebe a linha em que a `main` espera e a lista de quem esperava o quê.

A detecção é por grupo. Um grupo travado é encontrado mesmo que o resto do programa continue trabalhando. Se quem criou o grupo não está no `join`, a linha do trap é a que criou o grupo.

O escalonador só acusa o que tem certeza de que não anda mais. Uma tarefa que ainda pode ser acordada por outra que roda, por um tempo ou por uma entrada não é um `deadlock`, e por isso alguns grupos travados só são encontrados quando o programa inteiro para. O caso mais comum é o de uma tarefa que espera uma trava. Num microcontrolador o escalonador não procura grupos travados enquanto outras tarefas andam: o trap vem quando nenhuma tarefa pode mais andar.

### Testes com ordens controladas

O defeito mais difícil é o que depende da ordem em que as tarefas se alternam, como o `get` seguido de `set` acima. Ele aparece uma vez em mil execuções, e some quando você tenta observá-lo.

Como o escalonador faz parte da biblioteca, o comando de testes pode controlá-lo:

```c,grizzly
@test
void counts_every_reading() {
    Atomic<u32> total = {};
    task.Group workers = task.group();
    workers.spawn(() => total.set(total.get() + 1));
    workers.spawn(() => total.set(total.get() + 1));
    workers.join();
    assert(total.get() == 2);
}
```

```console
$ grizzly test contador --schedules 1000
running 1 test
  contador.counts_every_reading ... FAILED
    assert failed at contador.grz:8: total.get() == 2
    schedule 37 of 1000, seed 4821
0 passed, 1 failed

$ grizzly test contador --seed 4821
```

Com `--schedules`, cada teste roda muitas vezes, e a cada vez as tarefas se alternam em pontos diferentes, escolhidos a partir de uma semente. Quando uma ordem faz o teste falhar, a semente é mostrada, e `--seed` repete exatamente aquela ordem, quantas vezes você precisar. Um defeito que aparecia por sorte passa a aparecer sempre.

Cada execução do comando começa por outra semente, e assim a integração contínua procura em ordens novas a cada vez. Um teste que não usa tarefas roda uma vez só. As ordens são sorteadas: mil delas sem falha são uma boa notícia, e não uma prova.

Nesses testes as tarefas rodam uma de cada vez, e o relógio é de mentira. Quando todas esperam, ele salta para o próximo instante que alguém espera, e um teste com `task.sleep(time.s(30))` termina na hora. O que vem de fora do programa, como a leitura de um arquivo, continua no tempo real. Sem `--schedules` nem `--seed`, o relógio é o de verdade.

## Comparando

| | C | Go | Rust | Grizzly |
| --- | --- | --- | --- | --- |
| Corrida de dados | Compila | Compila, detectada ao rodar com uma ferramenta | Não compila | Não compila |
| Tarefa esquecida | Possível | Possível | Possível | Não compila |
| Estouro de pilha | Corrompe a memória | A pilha cresce | Trap, onde há página de guarda | Calculado, ou trap |
| Travas em ordens opostas | Trava | Trava | Trava | Não compila |
| Um defeito numa tarefa | Comportamento indefinido | Para o programa | Encerra a thread | Para o programa, ou só a tarefa, à sua escolha |
| Funções de dois tipos | Não | Não | Sim, com `async` | Não |
| Roda sem sistema operacional | Sim | Não | Sim | Sim |

A tabela tem um limite que precisa ser dito. Go tem um escalonador maduro, ajustado por muitos anos para servidores com centenas de milhares de conexões, e esse amadurecimento não se obtém com um bom desenho. O que o desenho garante é que os defeitos da tabela não chegam ao programa pronto.

## Resumo

- Uma tarefa é qualquer função rodando com a sua pilha. Toda tarefa pertence a um grupo, e o grupo precisa chegar ao `join`.
- As regras das referências valem entre tarefas, e são elas que impedem a corrida de dados. Pools e arenas contam como variáveis.
- Um valor chega a outra tarefa por empréstimo, com `spawn`, ou por entrega, com `start` ou por um canal.
- `std.net`, `std.tls`, `std.http` e `std.crypto` trazem a rede sobre o mesmo modelo, sem funções de tipo especial. Um corpo HTTP é lido em pedaços, e todo pedido tem limite de tempo.
- `std.process` roda outros programas. O comando é uma lista de argumentos, a espera tem limite, e um processo esquecido é encerrado pelo `Drop`. `process.start_in` inicia um processo só com as permissões concedidas, e recusa quando o sistema não as pode cumprir.
- `std.serial` abre uma porta serial do computador. A leitura tem limite, e a porta é liberada pelo `Drop`.
- Um canal tem capacidade fixa e se encerra sozinho. O `select` espera por vários, e exige os dois resultados de cada um.
- A pilha de uma tarefa é calculada pelo compilador. Com `task.group_in`, cada uma ocupa só esse tamanho. Quando não dá para calcular, ela cresce sob demanda ou tem tamanho declarado, e o estouro é um trap.
- `Atomic<T>` serve para um número, e `Mutex<T>` para qualquer valor, alcançado só dentro de `lock`.
- Travas pegas em ordens opostas não compilam.
- Um laço longo não impede as outras tarefas de rodar, e uma tarefa pode ter prioridade.
- O compilador anota o que cada função faz com pools, travas, esperas e pilha. Numa chamada por `fn` guardado ou por `dyn` ele supõe o pior, a não ser que o tipo prometa `@pure` ou `@changes`.
- Num grupo supervisionado, o trap de uma tarefa encerra só ela, com os seus `defer` e `drop`, e quem criou o grupo decide o que fazer.
- Uma global é `const`, um tipo de `std.sync` ou um pool.
- Tarefas que se esperam para sempre são o trap `deadlock`. Erros de ordem são procurados com `grizzly test --schedules`.
