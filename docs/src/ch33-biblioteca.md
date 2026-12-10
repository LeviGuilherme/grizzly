# Publicando uma biblioteca

No Capítulo 17 você começou o `wire` com uma fila genérica, e nos Capítulos 19 e 20 a cobriu de testes. O instrumento e o condutor dependem dela, e cada um vive no seu pacote. Ela está pronta para um passo que muda a natureza do código: ser usada por outras pessoas, em programas que você nunca vai ver.

Uma biblioteca é uma promessa. Quem a usa confia que ela faz o que diz, e que a próxima versão não vai quebrar o programa que funcionava ontem. Nesta última prática você vai transformar a fila num pacote publicado, e conhecer as ferramentas que ajudam a cumprir essa promessa.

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

```c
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
test lib.Queue (doc) ... ok
...
8 passed, 0 failed
```

Documentação desatualizada é pior do que nenhuma, e exemplos são a primeira parte a ficar para trás. Um exemplo que deixa de compilar ou de valer faz os testes falharem, e você fica sabendo no mesmo dia.

Um item público sem documentação é apontado por `grizzly check --docs`.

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

```c
import options;
```

```c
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

O comando comparou a interface pública com a da versão anterior. Tirar uma função quebra quem a chama, e isso pede uma versão principal nova. A comparação olha tudo o que faz parte da promessa: nomes, tipos, exigências dos moldes, e também as anotações do Capítulo 26. Uma função que não esperava e passou a esperar é uma mudança que quebra, mesmo com a assinatura igual, porque um tratador de interrupção que a chamava deixa de compilar.

Há uma saída melhor do que quebrar. Mantenha a função antiga, avisando que ela vai sair:

```c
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

## Para experimentar

- Tire o `where N > 0` da struct e tente publicar. Afrouxar uma exigência quebra alguém? E apertar?
- Acrescente uma variante `Closed` ao enum `Error`. Por que isso é uma mudança que quebra? Pense no `switch` de quem usa.
- Escreva um exemplo de documentação errado de propósito, e rode os testes.
- Use `std.io` dentro de `push` e rode `grizzly check --all-targets`.
- Crie um segundo pacote que dependa da fila por `path`, e escreva nele um teste. Depois troque para a dependência por `git`.

## O que você fez

Neste capítulo você:

- publicou o `wire`, a peça que o instrumento e o condutor têm em comum;
- criou uma biblioteca, com `lib.grz` no lugar da `main`;
- listou a interface pública e a tratou como uma promessa;
- escreveu documentação com exemplos que rodam como testes;
- descreveu a biblioteca, os alvos e uma opção no arquivo de projeto;
- publicou uma versão, e viu o comando conferir tudo antes;
- viu uma mudança que quebra ser recusada, e a trocou por uma função marcada com `@deprecated`.

O Capítulo 34 reúne o comando `grizzly` inteiro num lugar só: todos os subcomandos, as opções de cada um, e o arquivo de projeto campo a campo.
