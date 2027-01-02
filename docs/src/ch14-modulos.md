# Pacotes e módulos

> **Onde estamos** · [Parte III: Programas maiores](parte-3.md) · Capítulo 14 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 13](ch13-modulos-pratica.md) você dividiu o aparelho em módulos, e a palavra `pub` separou o que cada um oferece do que ele guarda.
>
> **Você precisa de:** as structs e os métodos do [Capítulo 8](ch08-structs.md).
>
> **Neste capítulo.** Como um `import` encontra o que procura, o que pode ser público, como esconder o interior de um tipo, e como um pacote usa outro.
>
> **Depois.** O [Capítulo 15](ch15-registry.md) escreve o registro de ferramentas do condutor, e o [Capítulo 33](ch33-biblioteca.md) publica uma biblioteca.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte III](parte-3.md).

No Capítulo 13 você dividiu um programa em quatro arquivos e viu a palavra `pub` separar o que um módulo oferece do que ele guarda. Este capítulo dá as regras completas: como um `import` encontra o que procura, o que pode ser público, como esconder o interior de um tipo, e como um programa usa código escrito por outras pessoas.

São três níveis de organização, do menor para o maior:

- Um **módulo** é um arquivo `.grz`. Ele agrupa funções, tipos e constantes que tratam de um assunto.
- Um **pacote** é uma pasta com módulos, que forma um programa ou uma biblioteca.
- Uma **dependência** é um pacote que outro pacote usa.

## Módulos

Cada arquivo é um módulo, e o nome do módulo é o nome do arquivo, com sublinhado no lugar do hífen. Uma pasta dentro do pacote não é um módulo: ela só agrupa módulos, e o nome dela entra no caminho.

```text
probe/
├── main.grz
├── command.grz
├── ring.grz
├── wave.grz
└── util/
    └── text.grz
```

Aqui há cinco módulos: `main`, `command`, `ring`, `wave` e `util.text`.

Dentro de um módulo, a ordem das declarações é livre, como você sabe desde o Capítulo 2. Entre módulos também: não existe ordem em que os arquivos precisem ser compilados, nem lista de arquivos para manter.

## `import`

Um `import` fica no começo do arquivo e torna disponível um nome de outro lugar. O caminho usa pontos no lugar das barras.

| Escrita | O que traz | Como se usa |
| --- | --- | --- |
| `import command;` | O módulo | `command.parse(line)` |
| `import util.text;` | O módulo, numa subpasta | `text.word_end(line)` |
| `import wave: Wave;` | O módulo e um item dele | `Wave` |
| `import queue: Queue, Error;` | O módulo e vários itens | `Queue`, `Error` |
| `import util.text as words;` | O módulo, com outro nome | `words.word_end(line)` |

O caminho leva sempre a um módulo, que fica disponível pelo último nome do caminho, ou pelo nome dado depois de `as`. Os nomes depois dos dois pontos são itens desse módulo, que passam a ser usados diretamente. O módulo continua disponível: com `import wave: Wave;` você escreve `Wave` e também `wave.MAX_LEVEL`.

A forma com `as` existe para resolver colisões. Dois módulos chamados `text`, em pastas diferentes, não podem ser importados com o mesmo nome:

**Não compila**

```c,grizzly
import util.text;
import screen.text;
```

```console
error[E0102]: the name `text` is already in use
 --> main.grz:2:15
  |
2 | import screen.text;
  |               ^^^^ the second module named `text`
  help: give one of them another name with `as`
```

### Como o caminho é resolvido

O primeiro nome do caminho decide onde procurar. O compilador tenta, nesta ordem:

1. um módulo ou uma pasta do próprio pacote;
2. uma dependência do pacote;
3. a biblioteca padrão, `std`.

Um caminho que não leva a lugar nenhum é um erro que diz onde a busca foi feita:

**Não compila**

```c,grizzly
import std.io;
import comand;
```

```console
error[E0301]: module `comand` was not found
 --> main.grz:2:8
  |
2 | import comand;
  |        ^^^^^^ not found
  note: there is no `comand.grz` in this package and no dependency with that name
  help: did you mean `command`?
```

Um `import` nunca muda o comportamento do código. Ele só torna um nome visível. Isso parece óbvio, mas é uma garantia: acrescentar ou retirar um `import` faz o programa compilar ou deixar de compilar, e nunca o faz compilar com outro significado.

### Módulos que dependem um do outro

Dois módulos podem importar um ao outro. Se `wave` precisa de um tipo de `command` e `command` precisa de uma função de `wave`, cada um importa o outro, e o programa compila.

Em C isso exige cuidado com a ordem dos cabeçalhos e declarações antecipadas. Aqui não há o que fazer, pela mesma razão que permite a ordem livre dentro de um arquivo: o compilador lê todas as declarações antes de verificar qualquer função.

Que seja possível não quer dizer que seja bom. Dois módulos que dependem um do outro costumam ser um módulo só, dividido no lugar errado.

## Visibilidade

Tudo o que um módulo declara é privado, a menos que esteja marcado com `pub`. A marca vale para funções, structs, campos e métodos de struct, enums e constantes:

```c,grizzly
pub const u8 MAX_LEVEL = 100;

pub struct Wave {
    pub bool on;
    pub u8 level;
}

pub enum Command {
    On,
    Off,
}

pub Command? parse(str line) {
```

O conjunto do que é público forma a **interface** do módulo. É a parte que os outros módulos enxergam, e portanto a parte que você não pode mudar sem olhar para eles.

Vale pensar em `pub` como uma promessa. Um item privado pode ser renomeado, reescrito ou apagado sem que nenhum outro arquivo perceba. Um item público amarra você a quem o usa. Comece com tudo privado e torne público só o que alguém de fora pediu.

Uma função pública não pode expor um tipo privado na assinatura. Se `parse` é pública e devolve um `Command?`, o `enum Command` precisa ser público também, ou quem chama receberia um valor de um tipo que não pode nomear.

O compilador recusa o tipo escondido com o erro `E0302`. A regra vale para tudo o que é público: os campos `pub` de uma struct, os dados das variantes de um enum, as funções de uma interface e as constantes.

### Tipos com o interior escondido

A regra dos campos é a mesma de todo o resto: um campo sem `pub` é privado, visível só para o módulo da struct. Para um tipo que é só um agrupamento de dados, como `Time` ou `Wave`, você marca os campos, e qualquer módulo os lê e altera.

Para outros tipos, deixar os campos privados é o que os mantém corretos. Pense na `Ring` do Capítulo 7. Ela só funciona se `count` nunca passar de 8 e se `head` estiver sempre dentro do array. Os métodos `push` e `pop` garantem isso. Se os campos fossem públicos, qualquer módulo poderia escrever `ring.count = 99;`, e a garantia acabaria.

```c,grizzly
pub struct Ring : Zero {
    u8[8] data;
    usize head;
    usize count;

    pub bool push(ref Ring ring, u8 value) {
        // ...
    }
}
```

O tipo e o método são públicos, e os campos não. De fora, uma `Ring` pode ser guardada, passada adiante e usada pelos métodos públicos. Só não pode ser aberta:

**Não compila**

```c,grizzly
import ring: Ring;

void main() {
    Ring queue = {};
    queue.count = 99;
}
```

```console
error[E0303]: the field `count` of `Ring` is private to the module `ring`
 --> main.grz:5:11
  |
5 |     queue.count = 99;
  |           ^^^^^ a private field
```

Como os campos não são visíveis, quem está de fora também não pode dar valor a eles ao criar uma `Ring`: `{ .count = 99 }` é recusado da mesma forma. De fora, uma `Ring` só nasce com `{}`, o valor zerado.

E isso só é permitido porque a struct declara `Zero`, logo depois do nome. É a promessa do módulo de que o valor zerado é um estado válido, e para a `Ring` ele é: uma fila vazia. Assim toda `Ring` do programa nasce válida e só muda pelos métodos dela. O Capítulo 18 explica essa forma de declaração.

Um tipo de campos privados que não faz a promessa não pode ser criado de fora com `{}`. Pense num `Parser` que só funciona depois de abrir um arquivo. Um `Parser` zerado seria um valor quebrado, e o compilador não deixa que ele exista:

**Não compila**

```c,grizzly
import parser: Parser;

void main() {
    Parser p = {};
}
```

```console
error[E0304]: `Parser` has private fields and does not declare `Zero`
 --> main.grz:4:16
  |
4 |     Parser p = {};
  |                ^^ only the module `parser` can create this value
  help: use a function of the type, such as `Parser.open(path)`
```

Quem precisa de um `Parser` pede a uma função do tipo, que o entrega pronto.

A escolha é feita campo a campo. Uma struct pode expor alguns campos e guardar outros.

Quem vem do C conhece a ideia como tipo opaco, feita lá com um ponteiro para uma struct sem definição. A diferença é que aqui a struct continua sendo um valor comum, que mora na pilha ou dentro de outra struct, sem ponteiro e sem alocação. Quem vem do Rust ou do C# reconhece os campos privados.

### Structs públicas com referências

No Capítulo 8 você viu que uma struct pode guardar referências, e que nesse caso ela passa a se comportar como uma referência, sem que nada no tipo diga isso. Dentro de um módulo, essa liberdade é confortável.

Num tipo público, ela seria uma armadilha. Trocar um campo de `u8[16]` para `str` muda o que os outros módulos podem fazer com o tipo, e eles só descobririam quando deixassem de compilar. Por isso, uma struct pública que guarda referências precisa dizer isso na declaração, com `ref`:

**Não compila**

```c,grizzly
pub struct Entry {
    pub str key;
    pub str value;
}
```

```console
error[E0507]: a `pub struct` that holds references must be declared `pub ref struct`
 --> exemplo.grz:2:9
  |
2 |     pub str key;
  |         ^^^ `str` is a reference
  help: write `pub ref struct Entry`
```

```c,grizzly
pub ref struct Entry {
    pub str key;
    pub str value;
}
```

A marca não muda como o tipo funciona. Ela torna a natureza do tipo parte da interface: quem lê a declaração sabe que uma `Entry` depende de dados de outro lugar, e quem a mantém não vira a chave por acidente.

## Pacotes

Um **pacote** é uma pasta de módulos que forma uma unidade. Há dois tipos:

- um **programa** tem um `main.grz`, com a função `main`, e gera um executável;
- uma **biblioteca** tem um `lib.grz` e existe para ser usada por outros pacotes.

A pasta `probe` do Capítulo 13 já era um pacote. Enquanto um pacote não usa nada além da biblioteca padrão, a pasta e o `main.grz` bastam.

### O arquivo de projeto

Um pacote que tem dependências, ou que será usado por outros, precisa de um arquivo de projeto, o `grizzly.toml`, na raiz da pasta:

```toml
[package]
name = "probe"
version = "0.1.0"
grizzly = "0.7"

[dependencies]
ansi = { path = "../ansi" }
```

Para começar um pacote, use `grizzly new`. Ele cria a pasta com um projeto completo, pronto para compilar e para ser guardado num repositório:

```console
$ grizzly new ranger
```

```text
ranger/
├── .git/
├── .gitignore
├── README.md
├── grizzly.toml
├── grizzly.lock
├── src/
│   └── main.grz
└── tests/
    └── example.grz
```

| Item | Para que serve |
| --- | --- |
| `grizzly.toml` | O arquivo de projeto |
| `grizzly.lock` | As versões exatas das dependências, explicadas a seguir |
| `src/` | A pasta do código, com o `main.grz`, um primeiro programa que já roda |
| `README.md` | A apresentação do projeto, com o nome e os comandos para compilar, rodar e testar |
| `tests/` | A pasta dos testes, com um primeiro teste que já passa. Os testes são o assunto dos Capítulos 19 e 20 |
| `.git/` e `.gitignore` | Um repositório Git novo, que ignora os arquivos gerados pela compilação |

O código fica separado dos arquivos do projeto. Num pacote com arquivo de projeto, os módulos moram na pasta `src`, e é a partir dela que os caminhos de `import` e das mensagens do compilador são contados: `src/util/text.grz` continua sendo o módulo `util.text`. A raiz fica para o que descreve o projeto. Uma pasta sem `grizzly.toml`, como a do Capítulo 13, continua valendo como um programa simples, com os módulos direto nela.

Um campo que o comando não conhece, ou escrito de um jeito que ele não entende, é um erro que aponta a linha do arquivo de projeto, e nunca é ignorado:

```toml
[package]
name = "probe"
version = "0.1"
```

```console
error[E0306]: `0.1` is not a version of three numbers, as `0.1.0`
 --> probe/grizzly.toml:3:11
  |
3 | version = "0.1"
  |           ^^^^^
```

O campo `grizzly` diz para qual versão da linguagem o pacote foi escrito, e `grizzly new` o preenche com a versão que você está usando. A regra é a mesma das dependências, que a próxima seção explica: `"0.7"` aceita qualquer `0.7.x`. Uma versão que não serve para o projeto para antes de olhar o código, com um erro só:

```console
error[E0310]: this package needs Grizzly 0.9, and this is Grizzly 0.7.0
 --> probe/grizzly.toml:4:11
  |
4 | grizzly = "0.9"
  |           ^^^^^
  help: get a version it accepts at https://github.com/LeviGuilherme/grizzly/releases
```

Sem esse campo, uma mudança da linguagem apareceria como uma lista de erros no seu código, e nenhum deles diria o motivo. O campo de uma dependência também vale: se ela pede outra versão, o erro aponta o arquivo de projeto dela.

Se a pasta já está dentro de um repositório Git, o comando não cria outro. Com `--lib`, ele cria uma biblioteca, com um `src/lib.grz` no lugar do `src/main.grz`.

Com `--container`, o comando acrescenta a pasta `.devcontainer`, com a receita de uma imagem Linux que já tem o comando `grizzly`:

```console
$ grizzly new ranger --container
```

```text
ranger/
├── .devcontainer/
│   ├── Dockerfile
│   └── devcontainer.json
└── ...
```

O `Dockerfile` descreve a imagem, e o `devcontainer.json` diz ao editor como abrir o projeto dentro dela.

Com essa pasta, qualquer pessoa abre o projeto num ambiente idêntico ao seu, sem instalar nada além de um programa de containers, e os editores que conhecem o formato fazem isso sozinhos. Vale a pena em projetos de equipe e em projetos para microcontroladores, que dependem de ferramentas difíceis de instalar.

### Dependências

Uma dependência é declarada no arquivo de projeto, com o nome pelo qual será importada e o lugar de onde vem. Ela pode vir de uma pasta no seu computador ou de um repositório Git:

```toml
[dependencies]
ansi = { path = "../ansi" }
crc = { git = "https://example.com/crc.git", version = "2.1" }
```

Você pode editar o arquivo à mão ou usar `grizzly add`, que faz a mesma coisa:

```console
$ grizzly add ansi --path ../ansi
```

A partir daí, os módulos da dependência são importados pelo nome dela, como os do próprio pacote:

```c,grizzly
import ansi.color;

void main() {
    color.red("atenção");
}
```

De uma dependência você só enxerga o que é `pub`. A fronteira entre pacotes é a mesma que existe entre módulos.

Uma dependência é uma biblioteca: uma pasta com o seu próprio `grizzly.toml` e um `src/lib.grz`. O nome com que você a declara é o nome que ela dá a si mesma em `[package]`. Quando ele tem mais de uma palavra, elas são separadas por hífen, e o `import` usa sublinhado, como no nome de um arquivo: o pacote `wire-format` é importado com `import wire_format;`. `import ansi;` traz o `lib.grz` dela, e `import ansi.color;` traz o `src/color.grz`. Dentro da dependência, os caminhos de `import` são contados a partir do `src` dela, e não do seu: cada pacote só conhece os próprios módulos e as próprias dependências. As dependências de uma dependência entram no programa sem que você as declare, mas só ela as enxerga.

Um programa tem um pacote de cada nome, e dois pacotes não podem depender um do outro, nem por um caminho mais longo. Esses erros, e uma dependência que não é uma biblioteca ou cuja pasta não existe, apontam a linha do arquivo de projeto que a declara:

```console
error[E0307]: `tool` is a program; a dependency is a library, with `src/lib.grz`
 --> probe/grizzly.toml:6:1
  |
6 | tool = { path = "../tool" }
  | ^^^^
```

Os testes de uma dependência são dela. `grizzly test` roda os testes do seu pacote, e não os das bibliotecas que ele usa.

Quando uma dependência entra no projeto, o comando `grizzly` a baixa e grava a versão exata que usou no `grizzly.lock`, o arquivo que `grizzly new` deixou ao lado do arquivo de projeto. Enquanto esse arquivo existir, toda compilação usa as mesmas versões, na sua máquina e na de qualquer outra pessoa. Guarde-o junto com o código. Uma dependência de pasta é usada como está na pasta: o `grizzly.lock` só anota a versão dela, porque é código que você mesmo está mudando.

Uma dependência do Git é escolhida pelas tags do repositório que têm a forma `vX.Y.Z`. `version = "2.1"` aceita a `2.1.0` e qualquer versão mais nova com o mesmo primeiro número, até a `3.0.0`, que não entra: uma versão nova no primeiro número é a que pode quebrar quem a usa. Antes da `1.0`, é o segundo número que marca essa fronteira, e `"0.3"` aceita só as `0.3.x`. Entre as tags aceitas, o comando escolhe a mais nova, e o `grizzly.lock` grava a versão, o commit da tag e um resumo do conteúdo dos arquivos, um hash. Daí em diante, a compilação usa esse commit, e só `grizzly update` escolhe de novo.

Um programa tem uma versão de cada pacote. Se duas partes dele pedem versões que nenhuma tag atende ao mesmo tempo, como `"1.4"` e `"2.0"`, o erro mostra os dois pedidos, e a saída é atualizar uma das partes:

```console
error[E0308]: `crc` 2.0 cannot be used: the build already has `crc` 1.4.2
 --> wire/grizzly.toml:6:1
  |
6 | crc = { git = "https://example.com/crc.git", version = "2.0" }
  | ^^^
  note: probe/grizzly.toml:6 asks for `crc` 1.4
```

O comando baixa as dependências do Git com o próprio `git` da sua máquina, e por isso elas vêm do mesmo jeito que um `git clone` traria, com o seu acesso aos repositórios. Ele guarda uma cópia de cada uma numa pasta do seu usuário, `~/.grizzly/cache`, e não baixa de novo o que já tem. Os arquivos de uma cópia que não batem com o hash do `grizzly.lock` param a compilação:

```console
error[E0309]: the files of `crc` from `vendor` are not the ones `grizzly.lock` records
 --> probe/grizzly.lock:4:1
  |
4 | [lock.crc]
  | ^^^^^^^^^^ the hash differs
```

O hash cobre todos os arquivos da dependência, também o C que ela guarda na sua própria pasta `vendor`. Um link simbólico entra nele pelo caminho para onde aponta, e um link que aponta para fora do pacote é recusado com o mesmo erro, porque nenhum hash cobre o que está lá.

Um repositório pode sair do ar, e um programa não deveria deixar de compilar por isso. Há duas proteções. `grizzly vendor` copia o código das dependências para a pasta `vendor` do projeto, e dali em diante a compilação não precisa da rede. E um espelho, declarado no arquivo de projeto, é um segundo lugar de onde baixar:

```toml
[mirror]
url = "https://mirror.example.com"
```

O espelho guarda cada dependência como `crc.git`, com o nome dela, e o comando só o procura quando o repositório original não responde. O conteúdo vindo de um espelho é conferido contra o `grizzly.lock`, e por isso um espelho não precisa ser de confiança. Pela mesma razão, um espelho só serve versões que o `grizzly.lock` já tem: a escolha de uma versão nova é feita sempre no repositório original.

A pasta `vendor` recebe as dependências do Git, e a compilação as procura ali antes de tudo, conferidas contra o `grizzly.lock` como as do espelho. As dependências de pasta não são copiadas, porque já estão na sua máquina.

O Capítulo 33 mostra o outro lado: como transformar um pacote seu numa biblioteca e publicá-la. O Capítulo 34 percorre o comando `grizzly` inteiro, com todos os subcomandos e as opções de cada um.

## A biblioteca padrão

A biblioteca padrão é um pacote como os outros, com o nome `std`, que acompanha a linguagem e não precisa ser declarado. Você já usou três módulos dela:

| Módulo | Assunto |
| --- | --- |
| `std.io` | Escrever na tela e ler do teclado |
| `std.fs` | Arquivos |
| `std.trap` | O tratador de trap |

Os próximos capítulos apresentam outros. Nada da biblioteca padrão é embutido na linguagem: um programa para microcontrolador, que não tem tela nem arquivos, simplesmente não importa `std.io` nem `std.fs`.

## O que o compilador faz com os módulos

Cada módulo vira um arquivo C. Uma função `word_end` do módulo `util.text` vira a função C `util_text_word_end`, e um item privado vira `static`, invisível para os outros arquivos. Você pode conferir com `grizzly emit-c`.

A organização em módulos também é o que torna a compilação rápida.

- **Em paralelo.** Nenhum arquivo depende de outro para ser lido, porque não há cabeçalhos nem pré-processador. Depois de coletar as assinaturas de todos os módulos, o compilador verifica cada função separadamente, usando todos os núcleos do processador.
- **Só o necessário.** O compilador guarda um resumo da interface pública de cada módulo. Se você muda o corpo de uma função sem mexer na assinatura, só aquele módulo é recompilado. Os que dependem dele não percebem.

É mais um motivo para manter a interface pequena. O que é privado pode mudar sem recompilar o resto.

## Resumo

- Um módulo é um arquivo. Um pacote é uma pasta de módulos, com um `main.grz` se for um programa ou um `lib.grz` se for uma biblioteca.
- `import` traz um módulo, usado pelo último nome do caminho ou pelo nome dado com `as`. Depois de dois pontos, traz também itens dele pelo nome: `import wave: Wave;`.
- O caminho é procurado no próprio pacote, depois nas dependências, depois em `std`.
- Tudo é privado, a menos que marcado com `pub`. O que é público é uma promessa.
- Um campo de struct também é privado sem `pub`. Uma struct pública com campos privados só é alterada pelo próprio módulo, e só é criada de fora com `{}` se declarar `Zero`.
- Uma struct pública que guarda referências é declarada como `pub ref struct`.
- As dependências ficam no `grizzly.toml`, e as versões usadas, no `grizzly.lock`. O campo `grizzly` diz a versão da linguagem que o pacote pede.
- Módulos são compilados em paralelo, e uma mudança que não toca a interface recompila um módulo só.

Até aqui, todos os dados dos programas tinham um tamanho conhecido na compilação: um array de 8 bytes, um `buffer` de 64. No Capítulo 15 você vai escrever o registro de ferramentas do condutor, em que a quantidade de itens só é conhecida quando o programa roda.
