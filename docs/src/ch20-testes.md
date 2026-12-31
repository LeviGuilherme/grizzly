# Testes

> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 20 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 19](ch19-testes-pratica.md) você escreveu os testes da fila do protocolo e viu dois deles pegarem defeitos que o compilador aceitou.
>
> **Você precisa de:** os erros e os traps do [Capítulo 12](ch12-erros.md) e os módulos do [Capítulo 14](ch14-modulos.md).
>
> **Neste capítulo.** O que vale a pena testar, onde ficam os testes, a busca de entradas que ninguém pensou, a medida de tempo e o comando `grizzly test`.
>
> **Depois.** O [Capítulo 21](ch21-hex-dump.md) escreve uma ferramenta que o condutor vai oferecer, e o [Capítulo 26](ch26-concorrencia.md) mostra os testes de um programa com tarefas.
>
> **Termos.** O *protocolo* é a biblioteca `wire`, com o código que o aparelho e o condutor têm em comum. O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. Uma *closure* é uma função sem nome, escrita no lugar em que é usada, e um *iterador* é um valor que entrega outros, um de cada vez. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte III](parte-3.md).

No Capítulo 19 você escreveu seis testes para a fila do `wire` e viu dois deles pegarem defeitos que o compilador aceitou. Este capítulo organiza o assunto: o que as garantias da linguagem tiram da sua lista de testes, o que continua nela, e as ferramentas que o comando `grizzly test` oferece.

## O que o compilador já conferiu

Um programa em C precisa de testes para duas coisas diferentes. Uma é a lógica: o programa faz o que deveria? A outra é a integridade: o programa mexe só na memória que é dele? Boa parte do esforço de testar C, com ferramentas como sanitizadores e analisadores de memória, vai para a segunda.

Em Grizzly, a segunda lista quase desaparece.

| Defeito | Quem confere |
| --- | --- |
| Usar um valor depois de liberado, ou liberar duas vezes | O compilador |
| Referência para um dado que deixou de existir | O compilador |
| Alterar uma coleção enquanto ela é percorrida | O compilador |
| Erro devolvido e ignorado | O compilador |
| Caso esquecido num `switch` | O compilador |
| Valor ausente usado como se existisse | O compilador |
| Posição fora de um array, conta que não cabe | Um trap, no ponto do defeito |
| A fila devolve os elementos na ordem errada | **Um teste** |
| O desconto é calculado sobre o valor errado | **Um teste** |
| A mensagem de erro não corresponde ao erro | **Um teste** |

O que sobra para os testes é o que só você sabe: o que o programa deveria fazer. É a parte interessante, e os testes ficam menores e mais diretos por não precisarem vigiar o resto.

A linha do trap merece uma observação. Um trap impede o estrago, mas acontece quando o programa roda. Um teste que passa pelo caminho com defeito transforma o trap de amanhã, no equipamento do cliente, num teste que falha hoje, na sua mesa.

## A anatomia de um teste

Um teste é uma função marcada com o atributo `@test`, na linha anterior, e sem parâmetros:

```c,grizzly
@test
void starts_empty() {
    Queue<u8, 4> queue = {};
    assert(queue.len() == 0);
}
```

Um teste não recebe parâmetros, a não ser o slice de bytes dos testes de entradas desconhecidas, que você vai ver adiante, e devolve `void` ou `void!E`. Ele não é chamado pelo programa: quem o chama é o comando `grizzly test`. Um atributo fora do lugar, como `@test` num teste com outros parâmetros ou que devolve um valor, é o erro `E0217`.

Um teste passa quando chega ao fim. Ele falha de três maneiras:

| Falha | Mensagem |
| --- | --- |
| Um `assert` recebe uma condição falsa | `assert failed at queue.grz:46: queue.len() == 0` |
| O teste devolve um erro | `returned Error.Full` |
| O teste provoca um trap | `trap: bounds at queue.grz:23` |

### `assert`

`assert(condição)` afirma que a condição é verdadeira. A mensagem de falha traz o texto da condição, e isso costuma bastar. Quando não basta, acrescente um texto, com a mesma forma de `io.println`:

```c,grizzly
assert(total == expected, "total de {} itens: {total}", items.len());
```

```console
    assert failed at stock.grz:88: total == expected
      total de 3 itens: 140
```

`assert` não é exclusivo dos testes. Numa função comum, ele é um `panic` com a condição no lugar da mensagem, e serve para registrar o que a função supõe ser verdade.

### Testes que devolvem erro

Um teste pode ter o tipo `void!E`. Com isso ele usa `try` nas chamadas que não são o assunto do teste, e um erro inesperado vira uma falha, com o nome do erro:

```c,grizzly
@test
void!Error keeps_the_order() {
    Queue<u8, 4> queue = {};
    try queue.push(1);
    try queue.push(2);
    assert(queue.pop() is some 1);
}
```

Quando o erro é o assunto do teste, ele é conferido com um padrão:

```c,grizzly
    assert(queue.push(3) is err Error.Full);
```

### Testes que esperam um trap

Às vezes o comportamento correto é parar. Uma função que recebe uma posição inválida deve provocar um trap, e isso também se testa. O trap esperado vai num atributo, antes do teste:

```c,grizzly
@trap(bounds)
@test
void rejects_a_bad_position() {
    List<u8, 4> xs = {};
    _ = xs.remove(2);
}
```

Este teste passa se parar com um trap `bounds`, e falha se chegar ao fim ou parar por outro motivo. O tipo é um dos traps do Apêndice C, e `@trap` só vale antes de `@test`.

## Onde ficam os testes

Há dois lugares, com papéis diferentes.

```text
wire/
├── grizzly.toml
├── src/
│   ├── lib.grz
│   └── queue.grz
└── tests/
    └── usage.grz
```

Os testes de unidade ficam no fim de `queue.grz`, e os de integração, em `tests/usage.grz`.

### Testes de unidade

Ficam no próprio módulo, depois do código. Conferem uma função ou um tipo de cada vez, e por estarem dentro do módulo enxergam o que é privado:

```c,grizzly
@test
void!Error head_returns_to_zero() {
    Queue<u8, 4> queue = {};
    for (i in 0..4) {
        try queue.push(1);
        _ = queue.pop();
    }
    assert(queue.head == 0);
}
```

Use o acesso ao que é privado com parcimônia. Um teste que confere `queue.head` quebra quando você reorganiza o interior da fila, mesmo que ela continue correta. Prefira afirmar o que se vê de fora, e deixe o interior para os casos em que não há outro jeito de chegar ao defeito.

### Testes de integração

Ficam na pasta `tests`, na raiz do pacote, que `grizzly new` já cria com um primeiro teste. Cada arquivo dali é um módulo à parte, que importa o pacote pelo nome dele, como faria um pacote que dependesse do `wire`, e só enxerga o que é `pub`:

```c,grizzly
import wire.queue: Queue;

@test
void!queue.Error works_from_outside() {
    Queue<u32, 8> jobs = {};
    try jobs.push(10);
    assert(jobs.len() == 1);
}
```

Esses testes conferem a interface. Se um deles não compila porque uma função deixou de ser pública, você descobriu, antes dos seus usuários, que quebrou uma promessa.

O nome de um teste de integração começa pelo nome do arquivo: o de cima é `usage.works_from_outside`. Por isso um arquivo de `tests` não pode ter o nome de um módulo do pacote, nem o do próprio pacote; o compilador recusa o arquivo com o erro `E0102`. Um programa, e não só uma biblioteca, também tem testes de integração: eles importam os módulos dele do mesmo jeito, como `import tool.parser;`, e a `main` nunca roda. Um arquivo de `tests` também importa as dependências do pacote, as que o `grizzly.toml` dele lista, para montar os valores que a interface pede; as dependências delas continuam fora do alcance, como em qualquer pacote. Só `grizzly test` lê a pasta `tests`; `build`, `run` e `check` cuidam do programa.

### Código de apoio

Não há mecanismo especial para preparar um teste. O que vários testes têm em comum vai para uma função comum:

```c,grizzly
Queue<u8, 4>!Error filled(u8 count) {
    Queue<u8, 4> queue = {};
    for (i in 0..count) {
        try queue.push(i);
    }
    return queue;
}

@test
void!Error full_queue_refuses() {
    Queue<u8, 4> queue = try filled(4);
    assert(queue.push(9) is err Error.Full);
}
```

Uma função, uma struct ou uma constante que só é usada por testes não entra no programa compilado. Você não precisa marcá-las.

## Muitos casos, um teste

Funções que transformam uma entrada numa saída pedem muitos exemplos. Em vez de um teste por exemplo, ponha os exemplos numa tabela. Para o `parse_number` do Capítulo 11:

```c,grizzly
struct Case {
    str input;
    u32 expected;
}

@test
void parses_valid_numbers() {
    Case[4] cases = {
        { .input = "0", .expected = 0 },
        { .input = "7", .expected = 7 },
        { .input = "9600", .expected = 9600 },
        { .input = "4294967295", .expected = 4294967295 },
    };

    for (c in cases) {
        assert(parse_number(c.input) is ok value && value == c.expected, "entrada: {c.input}");
    }
}
```

O texto no `assert` diz qual linha da tabela falhou. Acrescentar um caso é acrescentar uma linha.

Vale fazer uma segunda tabela para as entradas que devem ser recusadas, com o erro esperado em cada uma. Os casos que mais rendem ficam nas bordas: o vazio, o zero, o maior valor que cabe e o primeiro que não cabe.

## Entradas que ninguém pensou

Uma tabela de casos confere as entradas em que você pensou. Os defeitos costumam morar nas outras. O `wire` também lê pacotes que chegam pela rede: duas letras, `GZ`, um byte com o tamanho do conteúdo, e o conteúdo. Esta função soma o conteúdo de um pacote:

```c,grizzly
pub enum PacketError {
    BadHeader,
}

pub u32!PacketError sum(const u8[] packet) {
    if (packet.len() < 3 || packet[0] != 'G' || packet[1] != 'Z') {
        return PacketError.BadHeader;
    }
    usize size = packet[2];
    u32 total = 0;
    for (b in packet[3..3 + size]) {
        total += b;
    }
    return total;
}
```

Os testes com pacotes bem formados passam. Um teste que recebe um slice de bytes deixa o comando procurar pelas entradas que ninguém escreveu:

```c,grizzly
@test
void sum_survives_anything(const u8[] data) {
    _ = sum(data);
}
```

O teste não diz qual é a resposta certa. Ele afirma algo mais simples e mais forte: para qualquer entrada, a função devolve um valor ou um erro, e nunca para com um trap.

```console
$ grizzly test wire --fuzz sum_survives_anything
fuzzing packet.sum_survives_anything
trap: bounds at packet.grz:11
  found after 2731 inputs, reduced to 3 bytes
  input saved to tests/inputs/sum_survives_anything/001
```

O comando gera entradas sem parar, e observa quais caminhos do código cada uma percorre para escolher as próximas. Quando uma derruba o teste, ele a reduz à menor entrada que ainda falha e a guarda numa pasta. Aqui, três bytes bastaram: `G`, `Z` e um tamanho maior que o conteúdo que vem depois. A função acreditou no tamanho que o pacote declarou, e o conserto é conferi-lo antes de usá-lo:

```c,grizzly
    usize size = packet[2];
    if (packet.len() - 3 < size) {
        return PacketError.BadHeader;
    }
```

Dali em diante, todo `grizzly test` roda o teste com as entradas guardadas, cada uma como uma execução à parte, e o defeito encontrado uma vez não volta sem ser visto:

```console
$ grizzly test wire
running 9 tests
  ...
  packet.sum_survives_anything ... FAILED
    input tests/inputs/sum_survives_anything/001
    trap: bounds at packet.grz:11
```

Guarde a pasta junto com o código. Sem `--fuzz`, um teste desses roda só com as entradas guardadas e com a entrada vazia, e leva o tempo de um teste comum.

Algumas regras completam o quadro:

- Um teste que recebe bytes tem exatamente o parâmetro `const u8[] data`, com o nome que você quiser, e devolve `void` ou `void!E`. Ele não pode ter `@trap`, porque o que ele afirma é que nada para com um trap; os dois juntos são o erro `E0217`.
- Os bytes podem ser qualquer coisa, e por isso não são um `str`. Uma função que recebe texto é testada com `str.utf8_prefix(data)`, ou com `str.from_utf8(data)` quando o teste só interessa para textos válidos.
- A procura gera entradas de até 4096 bytes, e `--max-len n` muda o limite. Uma entrada guardada maior que isso continua rodando.
- Cada execução tem um segundo. Uma entrada que passa disso conta como falha, com a palavra `hang` no lugar do trap, e é guardada como as outras.
- Com `--seconds n`, a procura tem hora para acabar, o que serve à integração contínua. O comando termina com 1 quando acha uma entrada que falha, e com 0 quando o tempo acaba sem achar.
- Para seguir os caminhos do código, a procura usa uma instrumentação que o Clang oferece, e o GCC não. Com outro compilador C, `--fuzz` avisa que precisa do Clang e para; as entradas guardadas rodam com qualquer um.

Todo código que lê o que vem de fora merece um teste assim: analisadores de texto, leitores de formatos, protocolos.

## Testar a falta de memória

O caminho em que a memória acaba é um dos menos testados em qualquer linguagem, porque é difícil de provocar. Aqui é simples, e não exige nada de especial: como o alocador é um argumento, o teste entrega um que tem pouca memória.

```c,grizzly
@test
void reports_out_of_memory() {
    u8[16] space = {};
    mem.Arena arena = mem.arena(&space);

    assert(squares(arena, 1000) is err mem.Error.OutOfMemory);
}
```

A função `squares` do Capítulo 16 foi testada no caminho de falha sem que ela soubesse que era um teste. É uma consequência direta de não haver memória alocada às escondidas.

O mesmo raciocínio vale para tudo o que uma função recebe por uma interface. Uma função escrita para `<S: Sensor>` é testada com um sensor de mentira, uma struct de três linhas que devolve os valores que o teste quer.

## Testar um programa inteiro

Uma função `main` que lê do teclado e escreve na tela é difícil de testar. A saída é manter a `main` fina. O `config-reader` do Capítulo 11 já tinha essa forma: `parse_number`, `parse_switch` e `apply_line` recebem textos e devolvem valores ou erros, e a `main` só lê as linhas e mostra os resultados. Todas as decisões estão em funções que um teste chama diretamente.

Quando separar a lógica da entrada e da saída fica difícil, costuma ser sinal de que o programa está mal dividido, e o teste só foi o primeiro a notar.

## Medir o tempo

Um teste diz se a função está certa. Uma **medição** diz quanto tempo ela leva, e avisa quando uma mudança a deixou mais lenta. Ela se escreve como um teste, com `@bench` no lugar de `@test`:

```c,grizzly
import std.bench;

@bench
void parses_a_number(ref bench.Run run) {
    str input = "115200";
    while (run.next()) {
        bench.keep(parse_number(input));
    }
}
```

O que vem antes do laço é a preparação, e não é medido. O laço é repetido até a medida ficar estável, e `run.next()` decide quantas vezes. `bench.keep` recebe o resultado, para que o compilador C não elimine uma conta cujo resultado ninguém usa.

```console
$ grizzly bench config
config.parses_a_number      12 ns    -3%
config.reads_a_file        840 ns    +41%  slower
```

A porcentagem compara com a última medição guardada por `grizzly bench config --save`. As medições são compiladas como em `--release`, com todas as conferências ligadas, que é como o programa é entregue. Como as funções `@test`, as funções `@bench` não entram no programa final.

## O comando `grizzly test`

| Comando | O que faz |
| --- | --- |
| `grizzly test pacote` | Roda todos os testes do pacote |
| `grizzly test pacote texto` | Roda os testes cujo nome contém o texto |
| `grizzly test arquivo.grz` | Roda os testes de um arquivo só |
| `grizzly test pacote --list` | Mostra os nomes dos testes, sem rodar |
| `grizzly test pacote --schedules 1000` | Roda cada teste com tarefas em mil ordens diferentes, como você verá no Capítulo 26 |
| `grizzly test pacote --fuzz nome` | Procura entradas que derrubam um teste que recebe bytes |
| `grizzly test pacote --fuzz nome --seconds 60` | Procura por um minuto, e para |
| `grizzly test pacote --watch` | Roda de novo a cada vez que um arquivo é gravado |

O nome completo de um teste é o do módulo seguido do nome da função, como `queue.wraps_around`.

Três comportamentos valem para todos:

- **Cada teste roda isolado.** Uma falha ou um trap num teste não afeta os outros.
- **Os testes rodam em paralelo**, e em nenhuma ordem garantida. Um teste não pode depender de outro ter rodado antes.
- **O código de saída conta o resultado.** O comando termina com 0 quando todos passam e com 1 quando algum falha. É o que permite a uma ferramenta de integração contínua barrar uma mudança que quebra um teste.

Durante os testes, o C gerado é compilado com os sanitizadores de memória e de comportamento indefinido do compilador C ligados. Num programa sem código `unsafe`, eles nunca deveriam ter o que dizer. Se um deles acusar algo, o defeito é do Grizzly, e não do seu programa. O Capítulo 30 mostra o modo de teste próprio para código `unsafe`.

## O que os testes custam

No programa final, nada. Funções `@test`, e tudo o que só elas usam, não são compiladas por `grizzly build`. O executável de um pacote com mil testes é idêntico ao do mesmo pacote sem nenhum.

Por isso não há motivo para economizar. Escreva o teste ao lado da função, no momento em que a escreve, enquanto você ainda lembra quais são os casos difíceis.

## Resumo

- O compilador confere a integridade do programa. Os testes conferem se ele faz o que deveria.
- Um teste é uma função `@test`. Ele falha com um `assert` falso, com um erro devolvido ou com um trap.
- `assert` aceita um texto para explicar a falha. `@trap(tipo)` antes de um teste espera um trap.
- Testes de unidade ficam no módulo e enxergam o que é privado. Testes de integração ficam em `tests/`, importam o pacote pelo nome, e as dependências dele, e só enxergam o que é público.
- O código de apoio são funções comuns, e o que só os testes usam fica fora do programa.
- Uma tabela de casos e um laço substituem muitos testes parecidos.
- Um teste que recebe bytes afirma que nenhuma entrada provoca um trap. `--fuzz` procura uma que provoque, reduz e guarda; as entradas guardadas rodam em todo `grizzly test`.
- Com o alocador e as dependências entregues como argumentos, os caminhos de falha se testam sem artifícios.
- `grizzly test` roda os testes isolados e em paralelo, e termina com 1 se algum falha.
- Uma função `@bench` mede o tempo de um trecho, e `grizzly bench` compara com a medição guardada.

Você já conhece os tipos, os erros, os módulos, as coleções, os generics e os testes. O Capítulo 21 traz uma ferramenta clássica, o `hex-dump`, que mostra o conteúdo de um arquivo byte a byte e serve de pretexto para as closures e os iteradores.
