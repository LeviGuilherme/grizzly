# As palavras de um comando

> **Onde estamos** · [Parte II: Memória e tipos](parte-2.md) · Capítulo 5 de 35 · prática
>
> **O projeto até aqui.** Até aqui os programas eram soltos. O projeto começa agora: um aparelho de medida que obedece a comandos de texto.
>
> **Neste capítulo.** Você escreve o `probe.grz`, que lê uma linha digitada e separa as palavras do comando. Ele ainda não obedece a nenhum. O programa é um estudo: o código dele não segue para os outros capítulos.
>
> **Depois.** O [Capítulo 6](ch06-dono-unico.md) explica de quem é a memória em que o texto está. No [Capítulo 9](ch09-command-parser.md) o aparelho passa a entender comandos.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. A *placa* é a placa de desenvolvimento em que ele vai rodar. Um *pino* é um contato de metal da placa, onde se liga um fio do circuito. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. O *protocolo* é a biblioteca `wire`, com o código que o aparelho e o condutor têm em comum. Um *agente de IA* é um modelo de linguagem que decide os passos, junto com o programa que os executa. Uma *bancada* é a mesa em que se monta e se testa um circuito. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte II](parte-2.md).

Até aqui os programas trabalharam com números soltos, e cada um foi deixado para trás ao fim do seu capítulo. A partir desta prática o livro constrói uma coisa só: um aparelho de medida, do tipo que quem faz eletrônica usa para testar um circuito. Ele lê e escreve pinos, mede tensão e conta pulsos, e obedece a comandos de texto, como `read 4` e `write 5 1`. Mais adiante ele vai rodar numa placa, e quem vai dar os comandos é um agente de IA.

O sistema tem três peças, e cada prática trabalha numa delas:

| Peça | Nome | O que é |
| --- | --- | --- |
| O aparelho | `probe` | O programa que executa os comandos, primeiro no computador e depois na placa |
| O protocolo | `wire` | A forma dos comandos, usada pelos dois lados |
| O condutor | `ranger` | O programa que conversa com um modelo de linguagem e opera o aparelho |

Tudo começa pequeno. Nesta prática o `probe` lê o que você digita e mostra que entendeu a primeira coisa sobre um comando: ele é feito de palavras.

Texto é diferente de um número em um ponto importante. Um número cabe numa variável e é copiado de um lado para outro sem custo. Um texto ocupa um trecho de memória, e o programa precisa saber, o tempo todo, quem é o responsável por esse trecho e quem está só olhando para ele. É esse o assunto escondido deste capítulo, e o Capítulo 6 vai tratá-lo pelo nome.

Crie o arquivo `probe.grz` na sua pasta de práticas.

Por enquanto, cada peça é um único arquivo, rodado com `grizzly run` como nos capítulos anteriores, e não há projeto para criar. O programa desta prática é um estudo, e o código dele não segue adiante. O que segue é o nome: no Capítulo 13 o `probe` vira uma pasta com vários arquivos, e no Capítulo 14 você conhece os pacotes e o comando `grizzly new`, que cria um projeto completo.

## Contando as palavras de um comando

Comece com um comando fixo:

```c,grizzly
import std.io;

void main() {
    str text = "write 5 1";
    io.println("{} palavras", count_words(text));
}

usize count_words(str text) {
    usize words = 0;
    bool inside = false;
    for (i in 0..text.len()) {
        if (text[i] == ' ') {
            inside = false;
        } else if (!inside) {
            inside = true;
            words += 1;
        }
    }
    return words;
}
```

```console
$ grizzly run probe.grz
3 palavras
```

A função percorre o texto byte a byte. A variável `inside` lembra se o programa está no meio de uma palavra, e cada vez que ele sai de um espaço e entra numa palavra, soma um.

Quase tudo aqui você já conhece do Capítulo 4. O texto se comporta como um array: tem `.len()` e cada posição é alcançada com colchetes. A única novidade é o tipo do parâmetro, `str`. Uma função que recebe um `str` pode ler o texto, mas não pode alterá-lo.

## Lendo do teclado

Agora o comando vem de quem usa o programa. Troque a `main`:

```c,grizzly
void main() {
    u8[256] buffer = {};

    io.println("Digite um comando:");
    str line = io.read_line(&buffer);
    io.println("{} palavras", count_words(line));
}
```

```console
$ grizzly run probe.grz
Digite um comando:
read 4
2 palavras
```

Leia as duas linhas novas com atenção, porque nelas está a ideia do capítulo.

A primeira cria `buffer`, um array de 256 bytes. O texto digitado precisa ficar em algum lugar, e esse lugar é seu: foi você quem o criou, com o tamanho que escolheu. Em Grizzly nenhuma função arranja memória escondida por você.

A segunda chama `io.read_line`, que lê uma linha do teclado e a guarda no `buffer`. O `&` antes de `buffer` avisa, no lugar da chamada, que a função vai escrever naquela variável. Compare com `count_words(line)`, sem `&`: essa só lê.

O `&` não é enfeite nem é opcional. Se você o esquecer, o programa não compila:

**Não compila**

```c,grizzly
    str line = io.read_line(buffer);
```

```console
error[E0502]: `read_line` changes this argument, so it must be passed as `&buffer`
 --> probe.grz:21:29
   |
21 |     str line = io.read_line(buffer);
   |                             ^^^^^^ write `&buffer`
```

O compilador sabe que `read_line` escreve no que recebe, e exige que isso esteja à vista de quem lê a chamada. O contrário também é erro: pôr `&` num argumento que a função só lê.

E o que é `line`? Ela não é uma cópia do que foi digitado. É uma janela para dentro do `buffer`, do tamanho exato da linha lida. O texto está no `buffer`; `line` só aponta para ele.

### `read_line` e a família `ask_`

No Capítulo 3 você leu um número com `io.ask_u32`, e não precisou de `buffer` nenhum. Por que agora é diferente?

Porque um número e um texto ocupam a memória de jeitos diferentes. Um `u32` tem sempre 4 bytes, e a função simplesmente devolve uma cópia dele. Um texto pode ter qualquer tamanho, e precisa morar em algum lugar depois que a função termina. Esse lugar é o `buffer` que você entrega.

As duas funções também têm papéis diferentes:

| | `io.ask_u32` e as outras `ask_` | `io.read_line` |
| --- | --- | --- |
| Escreve uma pergunta antes | Sim | Não |
| Confere o que foi digitado | Sim, e pergunta de novo se for inválido | Não, devolve a linha. Só um byte que não forma letra nenhuma vira `?` |
| Devolve | O valor pronto | Um `str` que aponta para o `buffer` |

`io.read_line` é a leitura básica: ela só lê. As funções `ask_` são feitas para conversar com uma pessoa, e existe uma para cada tipo, inclusive para texto. `io.ask_str` escreve a pergunta e lê a resposta, e como a resposta é um texto, ela também pede um `buffer`:

```c,grizzly
str line = io.ask_str("Digite um comando: ", &buffer);
```

Essa linha faz o mesmo que as duas linhas da `main` acima, com `io.print` no lugar de `io.println`. Neste capítulo vamos ficar com `io.read_line`, porque o programa vai ler muitos comandos seguidos, e repetir a pergunta a cada um só atrapalharia.

## Vários comandos

Um aparelho recebe um comando depois do outro. Faça o programa ler até receber uma linha vazia, somando os totais numa função própria:

```c,grizzly
void main() {
    u8[256] buffer = {};
    usize lines = 0;
    usize words = 0;

    io.println("Digite os comandos. Uma linha vazia termina.");
    while (true) {
        str line = io.read_line(&buffer);
        if (line.len() == 0) {
            break;
        }
        tally(&lines, &words, line);
    }

    io.println("{lines} linhas, {words} palavras");
}

void tally(ref usize lines, ref usize words, str line) {
    lines += 1;
    words += count_words(line);
}
```

```console
$ grizzly run probe.grz
Digite os comandos. Uma linha vazia termina.
read 4
write 5 1

2 linhas, 5 palavras
```

No Capítulo 4 você viu que uma função recebe cópias, e que mudar um parâmetro não muda a variável de quem chamou. A função `tally` faz justamente o que parecia impossível: ela altera `lines` e `words`, que pertencem à `main`.

A diferença está na palavra `ref`. Um parâmetro `ref` não é uma cópia: é a própria variável de quem chamou, emprestada à função para ler e escrever. E, como antes, a chamada mostra isso com `&`: em `tally(&lines, &words, line)` você vê, sem abrir a função, quais variáveis podem voltar diferentes.

Repare também que o mesmo `buffer` é usado em todas as voltas do laço. Cada linha nova é escrita por cima da anterior.

## O verbo

A primeira palavra de um comando diz o que fazer: `read`, `write`. Acrescente uma função que a encontra:

```c,grizzly
str first_word(str text) {
    for (i in 0..text.len()) {
        if (text[i] == ' ') {
            return text[0..i];
        }
    }
    return text;
}
```

A novidade é `text[0..i]`. Com uma faixa entre os colchetes, o resultado não é um byte: é um **pedaço** do texto, do começo até antes da posição `i`. Esse pedaço também é uma janela. Nenhuma letra é copiada; o que a função devolve aponta para o trecho de `text` onde está a palavra.

Se o texto não tem espaço, ele inteiro é a primeira palavra, e a função o devolve como veio.

Para testar, mostre o verbo de cada comando. Dentro do laço da `main`, depois da chamada a `tally`, acrescente:

```c,grizzly
        io.println("  verbo: {}", first_word(line));
```

```console
read 4
  verbo: read
write 5 1
  verbo: write
```

## Repetindo o último comando

Quem testa um circuito repete muito o mesmo comando. O próximo passo parece pequeno: uma linha só com `!` roda de novo o comando anterior. A tentativa natural é uma variável `last`, que guarda a última linha:

**Não compila**

```c,grizzly
void main() {
    u8[256] buffer = {};
    usize lines = 0;
    usize words = 0;
    str last = "";

    io.println("Digite os comandos. Uma linha vazia termina.");
    while (true) {
        str line = io.read_line(&buffer);
        if (line.len() == 0) {
            break;
        }
        if (line.len() == 1 && line[0] == '!') {
            line = last;
        } else {
            last = line;
        }
        tally(&lines, &words, line);
        io.println("  verbo: {}", first_word(line));
    }

    io.println("{lines} linhas, {words} palavras");
}
```

```console
$ grizzly run probe.grz
error[E0501]: `buffer` is changed while a reference to it is still in use
 --> probe.grz:39:33
   |
39 |         str line = io.read_line(&buffer);
   |                                 ^^^^^^^ `buffer` is changed here
  note: `last` has been a reference to `buffer` since line 46
  note: `last` is used again on line 44
```

O compilador recusou o programa, e a mensagem conta a história em três partes. Siga o caminho do comando:

1. `line` é uma janela para o `buffer`.
2. `last = line` faz `last` apontar para esse mesmo lugar.
3. Na volta seguinte do laço, `io.read_line(&buffer)` escreve uma linha nova no `buffer`, por cima da antiga.
4. Se a linha nova for `!`, `line = last` usa `last` para recuperar o comando anterior.

Nesse momento `last` estaria apontando para um trecho do `buffer` que já foi sobrescrito. O "comando anterior" seria o próprio `!`, ou um resto qualquer do que foi digitado por último.

Em C esse programa compila sem um aviso, roda e repete o comando errado. É um dos defeitos mais comuns da linguagem, e um dos mais traiçoeiros, porque funciona enquanto ninguém usa o `!`. Em Grizzly o compilador acompanha para onde cada janela aponta e não deixa o conteúdo mudar enquanto alguém ainda vai olhar por ela.

Repare no que ele **não** proibiu. A janela `line` também aponta para o `buffer`, e o `buffer` é reescrito a cada volta. Mas `line` não é usada depois disso: a cada volta ela é criada de novo. O problema é só `last`, que atravessa as voltas.

## Guardando uma cópia

A solução é o programa ter um lugar próprio para o último comando e copiar as letras para lá. Acrescente esta função:

```c,grizzly
usize keep(ref u8[] space, str word) {
    usize n = word.len();
    if (n > space.len()) {
        n = space.len();
    }
    for (i in 0..n) {
        space[i] = word[i];
    }
    return n;
}
```

Ela copia os bytes de `word` para `space`, até onde couber, e devolve quantos copiou. O tipo `u8[]`, com os colchetes vazios, é um pedaço de um array de bytes de qualquer tamanho.

A `main` fica assim:

```c,grizzly
void main() {
    u8[256] buffer = {};
    u8[64] last = {};
    usize last_len = 0;
    usize lines = 0;
    usize words = 0;

    io.println("Digite os comandos. Uma linha vazia termina.");
    while (true) {
        str line = io.read_line(&buffer);
        if (line.len() == 0) {
            break;
        }
        if (line.len() == 1 && line[0] == '!') {
            line = str.utf8_prefix(last[0..last_len]);
        } else {
            last_len = keep(&last, line);
        }
        tally(&lines, &words, line);
        io.println("  verbo: {}", first_word(line));
    }

    io.println("{lines} linhas, {words} palavras");
}
```

```console
$ grizzly run probe.grz
Digite os comandos. Uma linha vazia termina.
read 4
  verbo: read
write 5 1
  verbo: write
!
  verbo: write

3 linhas, 8 palavras
```

Agora existem dois lugares na memória, cada um com a sua função. O `buffer` guarda a linha da vez e é reescrito sem cerimônia. O `last` guarda as letras do último comando, e ninguém escreve nele a não ser a função `keep`. Depois de um `!`, a janela `line` aponta para o `last`, e só vive até o fim daquela volta do laço. O compilador não tem do que reclamar.

Uma parte daquela linha é nova: `str.utf8_prefix`. O `last` guarda bytes, e um byte pode ser qualquer número. Um `str` promete mais, que os seus bytes formam letras. A função confere essa promessa e devolve, como texto, o começo dos bytes que a cumpre. O Capítulo 6 explica a diferença entre os dois tipos.

A cópia custou um array a mais e uma função. Em troca, o programa diz com clareza onde cada dado mora.

## Para experimentar

- Digite um comando com mais de 64 letras, e depois `!`. O que é repetido? Por quê?
- Na versão que não compila, o uso de `last` que a mensagem aponta é `line = last`, que só copia uma janela para a outra. Por que copiar a janela também conta como usá-la?
- Ponha um `&` em `count_words(line)`, onde ele não deveria estar, e leia o que o compilador diz.
- Um comando digitado com espaços no começo tem um verbo vazio. Faça `first_word` pular esses espaços.

## O que você fez

Neste capítulo você:

- começou o `probe`, que lê comandos e reconhece as palavras de cada um;
- criou um array para guardar texto e deixou uma função escrever nele, com `&` na chamada e `ref` no parâmetro;
- passou texto para funções que só leem, com `str`;
- usou `str` e pedaços de texto como janelas para dados que estão em outro lugar;
- viu o compilador recusar um programa em que uma janela sobreviveria ao conteúdo para o qual apontava;
- resolveu o problema dando ao dado um lugar próprio.

Ficaram palavras usadas sem definição: "responsável", "emprestada", "janela". O Capítulo 6 dá a cada uma o seu nome verdadeiro e mostra a regra única por trás de todas elas, que é a ideia central de Grizzly.
