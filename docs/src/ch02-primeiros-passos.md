# Primeiros passos

> **Onde estamos** · [Parte I: O começo](parte-1.md) · Capítulo 2 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 1](ch01-hello-world.md) você instalou Grizzly e rodou o `hello-world`, sem parar para entender cada parte.
>
> **Você precisa de:** nada além do [Capítulo 1](ch01-hello-world.md).
>
> **Neste capítulo.** O que a instalação pôs no computador, cada linha do programa, o caminho do texto ao executável e o comando `grizzly`.
>
> **Depois.** O [Capítulo 3](ch03-hailstone.md) escreve um programa que faz contas, e o [Capítulo 14](ch14-modulos.md) volta aos módulos e apresenta os pacotes.
>
> **Termos.** Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. O *UTF-8* é a forma de guardar texto em bytes que Grizzly usa. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte I](parte-1.md).

No Capítulo 1 você instalou Grizzly e rodou o `hello-world` sem parar para entender cada parte. Este capítulo volta ao mesmo caminho, agora devagar. Ele explica o que a instalação pôs no seu computador, o que significa cada linha do programa, o que acontece entre o texto que você digita e o programa que roda, e o que o comando `grizzly` sabe fazer.

Ao final ficaram quatro perguntas. Vamos a elas, e a algumas outras.

## A instalação

O comando de instalação do Capítulo 1 baixa um script e o executa. O script faz quatro coisas:

1. Cria a pasta `.grizzly` dentro da sua pasta de usuário.
2. Coloca nela, em `.grizzly/bin`, o programa `grizzly`, que é o compilador e todas as ferramentas num só comando.
3. Coloca em `.grizzly/toolchain` o compilador C do Grizzly, que a próxima seção explica.
4. Acrescenta `.grizzly/bin` ao `PATH`, que é a lista de pastas onde o terminal procura os comandos.

O `PATH` novo só vale para os terminais abertos depois da instalação. Um terminal que já estava aberto continua com o antigo e precisa ser fechado e aberto de novo.

Junto com `grizzly` é instalado o comando `grz`. Os dois são o mesmo programa, e `grz` existe só para digitar menos. Este livro escreve sempre `grizzly`.

### O compilador C

Você viu no Capítulo 1 que o seu programa é traduzido para C, e que é um compilador C que gera o executável. Esse compilador C é o Clang, e ele vem junto com o Grizzly, na mesma versão em todos os sistemas. É o único que o Grizzly suporta, e o comando `grizzly --version` mostra, na segunda linha, qual compilador C ele está usando.

O Clang usa algumas peças do próprio sistema. No Linux, são os arquivos de desenvolvimento da biblioteca C. No macOS, são as ferramentas de linha de comando da Apple. Se faltar alguma delas, o script de instalação pergunta se pode instalá-la. No Windows, o instalador traz tudo.

É também o que permite compilar para outros alvos. O mesmo comando que gera um programa para o seu computador gera um para outro sistema ou para um microcontrolador, como você verá no Capítulo 31.

Se o Clang do Grizzly não estiver lá, porque o download falhou na instalação, por exemplo, a primeira compilação oferece baixá-lo. Você também pode pedir isso a qualquer momento:

```console
$ grizzly toolchain
```

Se você precisar usar outro compilador C, ponha o nome dele na variável de ambiente `CC`. O Grizzly vai usá-lo, mas avisa que ele não é suportado. Ele avisa o mesmo quando não encontra nenhum Clang e usa o `gcc` ou o `cc` do sistema.

### Quando algo dá errado

Se o terminal responde que não conhece o comando `grizzly`, quase sempre o problema é o `PATH`. Feche todos os terminais, abra um novo e tente de novo. Se continuar, confira se a pasta `.grizzly/bin` existe na sua pasta de usuário e se ela aparece no `PATH`:

```console
$ echo $PATH
```

No PowerShell, o comando é `echo $env:Path`.

### Atualizar e remover

Para atualizar, rode de novo o comando de instalação: ele troca a versão antiga pela mais recente. Para remover Grizzly, apague a pasta `.grizzly`. Nada mais é instalado em outro lugar do sistema.

## Anatomia de um programa

Aqui está o `hello-world` outra vez:

```c,grizzly
import std.io;

void main() {
    io.println("Olá, mundo!");
}
```

São quatro linhas com conteúdo, e cada uma apresenta uma ideia que vai acompanhar você pelo livro inteiro.

### `import std.io;`

Um programa Grizzly é feito de **módulos**. Um módulo é um conjunto de funções e tipos com um nome, e cada arquivo `.grz` é um módulo. Para usar o que está em outro módulo, você o importa.

Esta linha importa o módulo `io`, que cuida de entrada e saída: escrever na tela, ler do teclado. Ele fica dentro de `std`, a **biblioteca padrão**, que é o conjunto de módulos que vem com a linguagem.

Depois do `import`, o módulo fica disponível pelo último nome do caminho. Você importou `std.io` e passa a escrever `io`.

Se você conhece C, repare no que não existe aqui. Não há `#include`, não há arquivos de cabeçalho e não há pré-processador. O compilador lê diretamente o módulo importado e sabe o que ele oferece.

### `void main()`

Esta linha declara uma **função**, que é um trecho de programa com um nome. A declaração tem três partes, nesta ordem:

- `void` é o tipo do valor que a função devolve. `void` quer dizer que ela não devolve nada.
- `main` é o nome da função.
- `()` é a lista de parâmetros, que são os valores que a função recebe. Ela está vazia.

A função `main` é especial: é por ela que o programa começa. Todo programa Grizzly tem exatamente uma `main`, e quando ela termina o programa termina.

O tipo vem antes do nome, como em C. Essa é a regra em toda a linguagem, e você vai vê-la de novo nas variáveis do Capítulo 4.

### As chaves

O corpo da função, isto é, o que ela faz, fica entre `{` e `}`. Em Grizzly as chaves são obrigatórias em todo bloco, mesmo quando ele tem uma linha só.

As linhas de dentro são recuadas com quatro espaços. O compilador não exige o recuo, mas quem lê agradece. Você não precisa cuidar disso à mão, como vamos ver adiante com `grizzly fmt`.

### `io.println("Olá, mundo!");`

Esta é a única linha que faz alguma coisa visível. Ela tem quatro detalhes.

O primeiro é `io.println`. O ponto diz "a função `println` que está no módulo `io`". É por isso que você não escreve só `println`: o nome do módulo vai junto, e quem lê o programa sabe de onde cada função vem sem precisar procurar.

O segundo são os parênteses, que **chamam** a função, entregando a ela o que está dentro deles.

O terceiro é `"Olá, mundo!"`, um texto entre aspas. Em Grizzly um texto tem o tipo `str` e é guardado em UTF-8, e por isso o `á` funciona sem nenhum cuidado especial. A função `println` escreve o texto e depois pula para a linha seguinte. Existe também `io.print`, que escreve e fica na mesma linha.

O quarto é o ponto e vírgula. Ele encerra a **instrução**, que é cada passo que o programa executa. Você já sabe o que acontece quando ele falta.

## Do texto ao executável

Grizzly é uma linguagem **compilada**. O seu programa passa por uma tradução completa antes de rodar, e o que roda é o resultado dessa tradução. O caminho tem duas etapas:

1. O compilador do Grizzly lê o arquivo `.grz`, verifica o programa e o traduz para C.
2. O compilador C transforma esse C num executável, que são instruções do processador do seu computador.

A primeira etapa é onde a linguagem trabalha por você. É nela que o compilador confere a pontuação, os tipos e, como você vai ver a partir do Capítulo 6, o uso correto da memória. Se alguma verificação falha, a tradução para e nada é gerado. Um erro de Grizzly nunca aparece como erro do compilador C: quando o C é gerado, ele já está certo.

A segunda etapa é o motivo de Grizzly rodar em tantos lugares. Existe compilador C para praticamente todo processador, do menor microcontrolador ao maior servidor, e eles sabem gerar código muito rápido.

Esse desenho tem uma consequência prática, que você viu no Capítulo 1: o executável não depende de nada. Quem recebe o seu programa não precisa ter Grizzly instalado.

O arquivo C intermediário não fica na sua pasta. Ele é criado num lugar temporário e descartado, e você só o vê quando pede, com `grizzly emit-c`.

## O comando `grizzly`

Tudo o que você faz com a linguagem passa por um único comando. Estes são os subcomandos que você já pode usar:

| Comando | O que faz |
| --- | --- |
| `grizzly run arquivo.grz` | Compila e roda o programa |
| `grizzly build arquivo.grz` | Compila e deixa o executável ao lado do arquivo |
| `grizzly check arquivo.grz` | Verifica o programa sem gerar nada |
| `grizzly emit-c arquivo.grz` | Mostra o C que o compilador gera |
| `grizzly fmt arquivo.grz` | Arruma a formatação do arquivo |
| `grizzly help` | Lista todos os subcomandos |
| `grizzly --version` | Mostra a versão instalada |

Três deles apareceram no Capítulo 1. Vale conhecer os outros dois.

### `grizzly check`

O `check` faz só a primeira etapa da compilação, e só a parte de verificação: ele diz se o programa está certo e para por aí.

```console
$ grizzly check hello-world.grz
```

Como no `build`, o silêncio quer dizer que está tudo bem. O `check` é bem mais rápido que o `build`, porque não chama o compilador C. Enquanto você escreve, é comum rodar `check` muitas vezes e `run` só quando quer ver o resultado.

### `grizzly fmt`

O `fmt` reescreve o arquivo no estilo padrão da linguagem: recuo, espaços, quebras de linha. Experimente bagunçar o `hello-world.grz`:

```c,grizzly
import std.io;
void main(){
io.println("Olá, mundo!");}
```

Esse programa compila e roda, porque o compilador não liga para espaços. Agora rode:

```console
$ grizzly fmt hello-world.grz
```

Abra o arquivo de novo e ele estará como no começo do capítulo. Existe um único estilo, e ele não tem opções. Todo código Grizzly que você encontrar vai ter a mesma aparência, e ninguém precisa discutir onde vai a chave.

### No editor

O comando também conversa com o seu editor. `grizzly lsp` é um servidor de linguagem, o protocolo que os editores atuais usam para entender um programa. Você não o roda à mão: a extensão de Grizzly do editor o inicia.

Com ele, o editor mostra os erros enquanto você digita, com as mesmas mensagens da compilação, completa nomes, leva à definição de uma função, mostra o tipo de uma variável, renomeia um item em todos os arquivos e aplica com um clique a correção que uma mensagem sugere. Como o servidor é o próprio compilador, o editor e a compilação nunca discordam. Ele também escreve as estruturas da linguagem: digite `if` e aperte Tab, e o `if` aparece inteiro, com o cursor na condição; outro Tab leva ao corpo. Num `switch` sobre uma enum, `case` e Tab escrevem um `case` para cada variante que falta. Depois do Enter, o cursor já está na coluna em que o `grizzly fmt` colocaria a linha.

No VS Code, a extensão procura o `grizzly` no `PATH`, ou onde a opção `grizzly.path` disser. Se ela não consegue iniciar o servidor, avisa uma vez e continua colorindo o código.

## Os arquivos `.grz`

Para terminar, três regras sobre os arquivos em que você escreve.

**O nome.** O arquivo termina em `.grz`. O nome usa letras minúsculas e números, e as palavras são separadas por hífen: `hello-world.grz`, `ring-buffer.grz`.

**O módulo.** Cada arquivo é um módulo, e o nome do módulo é o nome do arquivo com sublinhado no lugar do hífen. O arquivo `hello-world.grz` é o módulo `hello_world`. A troca existe porque, dentro do programa, o hífen é o sinal de menos. Você viu esse nome no Capítulo 1: no C gerado, a sua função `main` aparecia como `hello_world_main`. Os nomes de módulo vão importar a partir do Capítulo 13, quando os programas passarem a ter mais de um arquivo.

**A ordem.** Dentro do arquivo, as declarações podem vir em qualquer ordem. Uma função pode chamar outra que está escrita mais abaixo:

```c,grizzly
import std.io;

void main() {
    greet();
}

void greet() {
    io.println("Olá, mundo!");
}
```

Quem vem de C esperaria um erro aqui, porque `greet` é usada antes de ser declarada. Em Grizzly o compilador lê o arquivo inteiro antes de verificar qualquer função, e por isso não existem protótipos nem declarações antecipadas.

A liberdade vem com uma convenção, que todos os programas deste livro seguem: o arquivo se lê de cima para baixo, do geral para o detalhe.

1. Os `import`.
2. As constantes que configuram o programa, como um tamanho máximo.
3. A `main`.
4. O resto, na ordem em que aparece pela primeira vez: as funções que a `main` chama, as que essas funções chamam, e os tipos com os seus métodos.

Quem abre o arquivo lê primeiro o que o programa faz, e só desce aos detalhes se precisar, como numa notícia de jornal. Num módulo sem `main`, como os que você vai escrever a partir do Capítulo 13, vale a mesma ideia: primeiro o que outros módulos usam, depois os detalhes internos. O `grizzly fmt` cuida dos espaços, mas não muda a ordem das declarações: ela é parte do que você escreve.

## Resumo

Você agora sabe:

- o que a instalação colocou no computador, e por que Grizzly traz um compilador C;
- que um programa é feito de módulos, que `import` traz um módulo e que `main` é onde tudo começa;
- que o programa é verificado e traduzido para C antes de virar um executável independente;
- usar `run`, `build`, `check`, `emit-c` e `fmt`;
- como dar nome a um arquivo e como esse nome vira o nome do módulo.

Até aqui o programa só sabe dizer olá. No Capítulo 3 ele vai fazer contas: você vai escrever o `hailstone`, que recebe um número e calcula uma sequência curiosa, e nele vão aparecer variáveis, tipos, decisões e repetições.
