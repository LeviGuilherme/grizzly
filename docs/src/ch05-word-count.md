# Contando palavras

Até aqui os programas trabalharam com números soltos. Nesta prática o programa lida com texto: você vai escrever o `word-count`, que lê o que a pessoa digita e responde quantas linhas e quantas palavras ela escreveu, e qual foi a maior palavra.

Texto é diferente de um número em um ponto importante. Um número cabe numa variável e é copiado de um lado para outro sem custo. Um texto ocupa um trecho de memória, e o programa precisa saber, o tempo todo, quem é o responsável por esse trecho e quem está só olhando para ele. É esse o assunto escondido deste capítulo, e o Capítulo 6 vai tratá-lo pelo nome.

Crie o arquivo `word-count.grz` na sua pasta de práticas.

## Contando as palavras de uma frase

Comece com uma frase fixa:

```c
import std.io;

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

void main() {
    str text = "o rato roeu a roupa do rei de roma";
    io.println("{} palavras", count_words(text));
}
```

```console
$ grizzly run word-count.grz
9 palavras
```

A função percorre o texto byte a byte. A variável `inside` lembra se o programa está no meio de uma palavra, e cada vez que ele sai de um espaço e entra numa palavra, soma um.

Quase tudo aqui você já conhece do Capítulo 4. O texto se comporta como um array: tem `.len()` e cada posição é alcançada com colchetes. A única novidade é o tipo do parâmetro, `str`. Uma função que recebe um `str` pode ler o texto, mas não pode alterá-lo.

## Lendo do teclado

Agora o texto vem de quem usa o programa. Troque a `main`:

```c
void main() {
    u8[256] buffer = {};

    io.println("Digite uma frase:");
    str line = io.read_line(&buffer);
    io.println("{} palavras", count_words(line));
}
```

```console
$ grizzly run word-count.grz
Digite uma frase:
quem conta um conto aumenta um ponto
7 palavras
```

Leia as duas linhas novas com atenção, porque nelas está a ideia do capítulo.

A primeira cria `buffer`, um array de 256 bytes. O texto digitado precisa ficar em algum lugar, e esse lugar é seu: foi você quem o criou, com o tamanho que escolheu. Em Grizzly nenhuma função arranja memória escondida por você.

A segunda chama `io.read_line`, que lê uma linha do teclado e a guarda no `buffer`. O `&` antes de `buffer` avisa, no lugar da chamada, que a função vai escrever naquela variável. Compare com `count_words(line)`, sem `&`: essa só lê.

O `&` não é enfeite nem é opcional. Se você o esquecer, o programa não compila:

**Não compila**

```c
    str line = io.read_line(buffer);
```

```console
error[E0502]: `read_line` changes this argument, so it must be passed as `&buffer`
 --> word-count.grz:21:29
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
| Confere o que foi digitado | Sim, e pergunta de novo se for inválido | Não, devolve a linha como veio |
| Devolve | O valor pronto | Um `str` que aponta para o `buffer` |

`io.read_line` é a leitura básica: ela só lê. As funções `ask_` são feitas para conversar com uma pessoa, e existe uma para cada tipo, inclusive para texto. `io.ask_str` escreve a pergunta e lê a resposta, e como a resposta é um texto, ela também pede um `buffer`:

```c
str line = io.ask_str("Digite uma frase: ", &buffer);
```

Essa linha faz o mesmo que as duas linhas da `main` acima, com `io.print` no lugar de `io.println`. Neste capítulo vamos ficar com `io.read_line`, porque o programa vai ler muitas linhas seguidas, e repetir a pergunta a cada uma só atrapalharia.

## Várias linhas

Um contador de palavras de verdade aceita mais de uma linha. Faça o programa ler até receber uma linha vazia, somando os totais numa função própria:

```c
void tally(ref usize lines, ref usize words, str line) {
    lines += 1;
    words += count_words(line);
}

void main() {
    u8[256] buffer = {};
    usize lines = 0;
    usize words = 0;

    io.println("Digite o texto. Uma linha vazia termina.");
    while (true) {
        str line = io.read_line(&buffer);
        if (line.len() == 0) {
            break;
        }
        tally(&lines, &words, line);
    }

    io.println("{} linhas, {} palavras", lines, words);
}
```

```console
$ grizzly run word-count.grz
Digite o texto. Uma linha vazia termina.
quem conta um conto
aumenta um ponto

2 linhas, 7 palavras
```

No Capítulo 4 você viu que uma função recebe cópias, e que mudar um parâmetro não muda a variável de quem chamou. A função `tally` faz justamente o que parecia impossível: ela altera `lines` e `words`, que pertencem à `main`.

A diferença está na palavra `ref`. Um parâmetro `ref` não é uma cópia: é a própria variável de quem chamou, emprestada à função para ler e escrever. E, como antes, a chamada mostra isso com `&`: em `tally(&lines, &words, line)` você vê, sem abrir a função, quais variáveis podem voltar diferentes.

Repare também que o mesmo `buffer` é usado em todas as voltas do laço. Cada linha nova é escrita por cima da anterior.

## A maior palavra

Acrescente uma função que encontra a maior palavra de um texto:

```c
str longest_word(str text) {
    str best = text[0..0];
    usize start = 0;
    for (i in 0..text.len() + 1) {
        if (i == text.len() || text[i] == ' ') {
            if (i - start > best.len()) {
                best = text[start..i];
            }
            start = i + 1;
        }
    }
    return best;
}
```

A novidade é `text[start..i]`. Com uma faixa entre os colchetes, o resultado não é um byte: é um **pedaço** do texto, da posição `start` até antes da posição `i`. Esse pedaço também é uma janela. Nenhuma letra é copiada; `best` passa a apontar para o trecho de `text` onde está a palavra.

A função percorre uma posição além do fim do texto, e trata esse fim como se fosse um espaço, para não esquecer a última palavra.

Para testar, mostre a maior palavra de cada linha. Dentro do laço da `main`, depois da chamada a `tally`, acrescente:

```c
        io.println("  maior palavra: {}", longest_word(line));
```

```console
quem conta um conto
  maior palavra: conta
aumenta um ponto
  maior palavra: aumenta
```

## A maior palavra de todas

O próximo passo parece pequeno: em vez da maior palavra de cada linha, guardar a maior de todas e mostrá-la no final. A tentativa natural é uma variável `best`, atualizada a cada linha:

**Não compila**

```c
void main() {
    u8[256] buffer = {};
    usize lines = 0;
    usize words = 0;
    str best = "";

    io.println("Digite o texto. Uma linha vazia termina.");
    while (true) {
        str line = io.read_line(&buffer);
        if (line.len() == 0) {
            break;
        }
        tally(&lines, &words, line);
        str word = longest_word(line);
        if (word.len() > best.len()) {
            best = word;
        }
    }

    io.println("{} linhas, {} palavras", lines, words);
    io.println("Maior palavra: {}", best);
}
```

```console
$ grizzly run word-count.grz
error[E0501]: `buffer` is changed while a reference to it is still in use
 --> word-count.grz:44:33
   |
44 |         str line = io.read_line(&buffer);
   |                                 ^^^^^^^ `buffer` is changed here
  note: `best` has been a reference to `buffer` since line 51
  note: `best` is used again on line 50
```

O compilador recusou o programa, e a mensagem conta a história em três partes. Siga o caminho da palavra:

1. `line` é uma janela para o `buffer`.
2. `word` é um pedaço de `line`, e portanto também é uma janela para o `buffer`.
3. Na linha 51, `best = word` faz `best` apontar para esse mesmo lugar.
4. Na volta seguinte do laço, a linha 44 manda `io.read_line` escrever uma linha nova no `buffer`, por cima da antiga.
5. Logo depois, na linha 50, o programa usa `best` para comparar os tamanhos. E no final, na linha 56, usa de novo para mostrar a resposta.

Nesse momento `best` estaria apontando para um trecho do `buffer` que já foi sobrescrito. A "maior palavra" seria um pedaço qualquer da última linha digitada.

Em C esse programa compila sem um aviso, roda e mostra uma resposta errada. É um dos defeitos mais comuns da linguagem, e um dos mais traiçoeiros, porque funciona nos testes com uma linha só. Em Grizzly o compilador acompanha para onde cada janela aponta e não deixa o conteúdo mudar enquanto alguém ainda vai olhar por ela.

Repare no que ele **não** proibiu. A janela `line` também aponta para o `buffer`, e o `buffer` é reescrito a cada volta. Mas `line` não é usada depois disso: a cada volta ela é criada de novo. O problema é só `best`, que atravessa as voltas.

## Guardando uma cópia

A solução é o programa ter um lugar próprio para a maior palavra e copiar as letras para lá. Acrescente esta função:

```c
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

```c
void main() {
    u8[256] buffer = {};
    u8[32] best = {};
    usize best_len = 0;
    usize lines = 0;
    usize words = 0;

    io.println("Digite o texto. Uma linha vazia termina.");
    while (true) {
        str line = io.read_line(&buffer);
        if (line.len() == 0) {
            break;
        }
        tally(&lines, &words, line);
        str word = longest_word(line);
        if (word.len() > best_len) {
            best_len = keep(&best, word);
        }
    }

    io.println("{} linhas, {} palavras", lines, words);
    io.println("Maior palavra: {}", best[0..best_len]);
}
```

```console
$ grizzly run word-count.grz
Digite o texto. Uma linha vazia termina.
quem conta um conto
aumenta um ponto

2 linhas, 7 palavras
Maior palavra: aumenta
```

Agora existem dois lugares na memória, cada um com a sua função. O `buffer` guarda a linha da vez e é reescrito sem cerimônia. O `best` guarda as letras da maior palavra, e ninguém escreve nele a não ser a função `keep`. A janela `word` só vive dentro de uma volta do laço, e o compilador não tem do que reclamar.

A cópia custou um array a mais e uma função. Em troca, o programa diz com clareza onde cada dado mora.

## Para experimentar

- Digite uma palavra com mais de 32 letras. O que aparece como maior palavra? Por quê?
- Na versão que não compila, a mensagem aponta a linha 50, que só consulta `best.len()`. Por que consultar o tamanho também conta como usar a janela?
- Ponha um `&` em `count_words(line)`, onde ele não deveria estar, e leia o que o compilador diz.
- Faça o programa contar também o total de letras, sem contar os espaços.

## O que você fez

Neste capítulo você:

- criou um array para guardar texto e deixou uma função escrever nele, com `&` na chamada e `ref` no parâmetro;
- passou texto para funções que só leem, com `str`;
- usou `str` e pedaços de texto como janelas para dados que estão em outro lugar;
- viu o compilador recusar um programa em que uma janela sobreviveria ao conteúdo para o qual apontava;
- resolveu o problema dando ao dado um lugar próprio.

Ficaram palavras usadas sem definição: "responsável", "emprestada", "janela". O Capítulo 6 dá a cada uma o seu nome verdadeiro e mostra a regra única por trás de todas elas, que é a ideia central de Grizzly.
