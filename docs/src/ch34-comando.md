# O comando `grizzly`

> **Onde estamos** · [Parte V: Até o metal](parte-5.md) · Capítulo 34 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 33](ch33-biblioteca.md) você criou, testou e publicou uma biblioteca, e rodou as três peças do projeto, sempre com o comando `grizzly`.
>
> **Você precisa de:** os pacotes e o arquivo de projeto do [Capítulo 14](ch14-modulos.md), e os alvos do [Capítulo 31](ch31-heartbeat.md).
>
> **Neste capítulo.** Todos os subcomandos, as opções de cada um e o arquivo de projeto, campo a campo. É um capítulo para consultar, e não para ler de uma vez.
>
> **Depois.** O [Capítulo 35](ch35-encerramento.md) encerra o livro.
>
> **Termos.** Uma *placa* de desenvolvimento é um chip pequeno já montado com a entrada do cabo, pronto para ser programado. Uma *porta serial* é a ligação por onde a placa e o computador trocam um byte de cada vez. Um *emulador* é um programa que imita a placa no computador. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte V](parte-5.md).

Ao longo do livro, um único comando compilou, rodou, testou, formatou, documentou e publicou os seus programas. Este capítulo o reúne num lugar só. É um capítulo para consultar, e não para ler de uma vez.

Duas ideias valem para o comando inteiro.

**Um comando, e nenhuma outra ferramenta para instalar.** Formatador, testes, documentação e dependências fazem parte dele, na mesma versão do compilador. Um projeto de Grizzly se constrói do mesmo jeito em qualquer máquina.

**O silêncio quer dizer que deu certo.** Um comando que não tem nada a dizer não escreve nada, e termina com o código 0. Qualquer erro termina com um código diferente de 0, e é isso que a integração contínua confere. A saída pode ser cortada por outro programa, como em `grizzly emit-c probe.grz | head`: o comando para ali, em silêncio, com o código 141.

## Sobre o que o comando age

Quase todo subcomando aceita um alvo de trabalho, que pode ter três formas:

| Forma | Exemplo | O que é |
| --- | --- | --- |
| Nada | `grizzly test` | O pacote da pasta em que você está, ou da primeira pasta acima dela que tem um `grizzly.toml` |
| Uma pasta | `grizzly test wire` | O pacote daquela pasta |
| Um arquivo | `grizzly run hello-world.grz` | Um programa de um arquivo só, sem arquivo de projeto |

## Os subcomandos

| Subcomando | O que faz | Capítulo |
| --- | --- | --- |
| `new` | Cria um pacote | 14 |
| `check` | Confere o programa, sem gerar nada | 2 |
| `build` | Compila | 1 |
| `run` | Compila e roda | 1 |
| `test` | Roda os testes | 19 e 20 |
| `bench` | Roda as medições de tempo | 20 |
| `fmt` | Arruma a formatação | 2 |
| `fix` | Aplica as correções que o compilador sabe fazer | |
| `doc` | Gera a documentação | 33 |
| `add`, `remove`, `update`, `vendor` | Cuidam das dependências | 14 |
| `publish` | Publica uma versão de uma biblioteca | 33 |
| `emit-c` | Mostra o C gerado | 1 |
| `clean` | Apaga o que a compilação gerou | |
| `toolchain` | Baixa o compilador C do Grizzly, se ele não estiver instalado, ou o que falta para compilar para um chip | 2 |
| `lsp` | Serve ao editor: erros ao digitar, completar, ir à definição | 2 |
| `help` | Explica um subcomando ou um código de erro | |

### Opções comuns

Estas opções valem para `check`, `build`, `run` e `test`:

| Opção | O que faz |
| --- | --- |
| `--target nome` | Escolhe o alvo, no lugar do primeiro da lista do arquivo de projeto: `host`, que é o computador, `esp32s3` ou `atmega328p`, o chip do Arduino Uno. `test` roda sempre no computador |
| `--release` | Compila com otimização. As conferências continuam ligadas |
| `--option nome=valor` | Dá valor a uma opção do pacote. Pode aparecer várias vezes |
| `--cpu nome` | Compila para um processador mais novo do que o mais antigo da família, como `x86-64-v3`, ou para o deste computador, com `native`. Vale para `build`, `run` e `test`, e só no computador. O programa confere o processador ao começar |

### `grizzly new`

```console
$ grizzly new ranger
```

| Opção | O que faz |
| --- | --- |
| `--lib` | Cria uma biblioteca, com `src/lib.grz` |
| `--container` | Acrescenta a pasta `.devcontainer`, com um ambiente Linux pronto |

### `grizzly check`

Confere o programa e para. É o comando mais rápido, porque não chama o compilador C, e o que você mais vai rodar. Só um programa com `import c` precisa dele aqui, para ler cada cabeçalho uma vez.

| Opção | O que faz |
| --- | --- |
| `--all-targets` | Confere uma vez para cada alvo do arquivo de projeto |
| `--all-options` | Confere com os valores padrão, e depois com cada opção booleana do pacote trocada, uma de cada vez |
| `--traps` | Lista os lugares em que o programa ainda pode parar com um trap; numa pasta, avisa dos arquivos que o programa não importa e que por isso ficaram de fora |
| `--unsafe` | Lista cada `unsafe` do programa e das dependências, e cada linha dos arquivos `.bind.toml` |
| `--docs` | Aponta os itens públicos sem documentação |
| `--deny-warnings` | Termina com erro se houver algum aviso, como os de `--docs` |

### `grizzly build`

Compila o pacote. O resultado vai para a pasta `build`, na raiz do pacote, que o `.gitignore` criado por `grizzly new` já ignora. Para um programa de um arquivo só, o executável fica ao lado do arquivo.

| Opção | O que faz |
| --- | --- |
| `--stacks` | Mostra a pilha calculada para cada tarefa e para a `main` |
| `--lib` | Gera uma biblioteca e um cabeçalho C com as funções marcadas com `@export`, para um pacote com `src/lib.grz`. A biblioteca sai em duas formas: a que se junta a um programa em C, e a que outras linguagens abrem enquanto rodam. Sem nenhum `@export`, é um erro |

O compilador C vem junto com o comando. O de cada chip é baixado na primeira vez que ele é o alvo. A variável de ambiente `CC` escolhe outro para o computador. A seção `grizzly toolchain` diz o que acontece quando ele falta.

Para um chip, `build` escreve dois arquivos na pasta `build/` e o nome do alvo, como `build/esp32s3/`: o programa, `.elf`, que um depurador lê, e o que vai para a placa, `.bin` no ESP32-S3 e `.hex` no Uno. E diz quanta memória o programa ocupa:

```console
$ grizzly build uart-driver
program memory: 799 of 4128768 bytes
working memory: 4 of 386048 bytes, and up to 480 for the stack
```

Um programa que não cabe na memória do chip é um erro, e uma pilha da `main` que não cabe no que sobra também.

A compilação de desenvolvimento não otimiza o C, e por isso é rápida. Com `--release`, o C é otimizado, e a compilação demora mais. As conferências são as mesmas nas duas.

O compilador guarda um resumo da interface pública de cada módulo. Uma mudança dentro de uma função recompila só o módulo dela, e os módulos são compilados ao mesmo tempo, um por núcleo do processador.

### `grizzly run`

Compila e roda. Os argumentos do programa vêm depois do arquivo ou da pasta:

```console
$ grizzly run hex-dump.grz sample.txt
```

Uma opção que começa com `-` é do comando `grizzly`, em qualquer lugar da linha. O que vier depois de `--` é entregue ao programa sem ser olhado, opções também:

```console
$ grizzly run counter-server -- --port 8080
```

Dentro da pasta do pacote, `grizzly run -- a b` roda o pacote com `a` e `b`: sem o `--`, o primeiro nome seria o da pasta.

Com um alvo que não é o computador, `run` abre um emulador, mostra o que sai pela porta serial e entrega a ela o que você digita. Um trap termina o comando com o código 101, como num computador.

Com `--port nome`, `run` grava o programa na placa que está naquela porta, como `COM3` ou `/dev/ttyUSB0`, e conversa com ela. A gravação é feita pelo programa do fabricante, que precisa estar no `PATH`: `esptool` para o ESP32-S3, `avrdude` para o Uno.

Com `--watch`, o comando fica rodando, e compila e roda de novo a cada vez que um arquivo do pacote, ou de uma dependência que está numa pasta, é gravado. Só o que mudou é refeito. A opção vale também em `check` e em `test`.

### `grizzly test`

```console
$ grizzly test wire wraps
```

Um texto depois do pacote escolhe os testes cujo nome o contém.

| Opção | O que faz |
| --- | --- |
| `--list` | Mostra os nomes dos testes, sem rodar |
| `--schedules n` | Roda cada teste com as tarefas em `n` ordens diferentes |
| `--seed n` | Repete a ordem de tarefas que fez um teste falhar. Não se combina com `--schedules`, `--list` nem `--fuzz` |
| `--fuzz nome` | Procura entradas que derrubam um teste que recebe bytes |
| `--seconds n` | Limita o tempo de `--fuzz` |
| `--max-len n` | Limita o tamanho das entradas que `--fuzz` gera, 4096 bytes se não for dado |
| `--checked` | Acompanha cada ponteiro cru e acusa o uso errado |
| `--watch` | Roda de novo a cada vez que um arquivo é gravado |

Os exemplos da documentação rodam junto com os testes. O C gerado é compilado com os detectores de erro de memória do compilador C.

### `grizzly bench`

```console
$ grizzly bench stock finds
```

Roda as funções `@bench` do pacote, compiladas como em `--release`. Um texto depois do pacote escolhe as medições cujo nome o contém. `--save` guarda os resultados em `build/`, e as execuções seguintes mostram a diferença para eles.

### `grizzly fmt`

Reescreve os arquivos no estilo único da linguagem, que não tem opções. Com `--check`, ele não altera nada e termina com erro se algum arquivo está fora do estilo, o que serve à integração contínua.

### `grizzly fix`

Muitas mensagens do compilador terminam com um `help:` que diz exatamente o que escrever. `grizzly fix` aplica essas correções ao código:

```console
$ grizzly fix stock
stock/src/main.grz:14  E0603  removed a `case` that is never reached
stock/src/items.grz:31  E0505  `const ref` became `ref`
2 fixes applied, 1 error left
```

Só entram as correções que não mudam o que o programa faz e que têm uma única forma certa:

| Código | A correção |
| --- | --- |
| `E0002` | Acrescenta o `;` que falta no fim da instrução |
| `E0205` | Troca o nome de parâmetro escrito errado pelo nome que existe |
| `E0210` | Entrega a `_` o resultado que não é usado |
| `E0302` | Marca `pub` a função de outro módulo do pacote |
| `E0505` | Troca `const ref` por `ref` no parâmetro que é alterado |
| `E0603` | Remove o `case` que nunca é alcançado, com o seu corpo |

Depois de cada rodada de correções, o comando confere o programa de novo, porque uma correção pode revelar outra, e para quando não há mais nada a corrigir. Uma correção que deixaria o arquivo sem compilar não é aplicada. As outras correções continuam com você: os erros que ficam aparecem depois da contagem, como em `check`. `--dry-run` mostra o que seria alterado, sem alterar. No editor, as mesmas correções aparecem ao lado de cada erro.

### `grizzly doc`

Gera as páginas de documentação do pacote na pasta `build/doc`, a partir dos comentários `///`: um `index.html` com os módulos e o resumo de cada um, e uma página por módulo, com cada item público, a sua assinatura e o seu texto. As páginas não precisam de servidor nem de JavaScript. As primeiras linhas de um arquivo que começam com `//!` são a documentação do próprio módulo.

| Opção | O que faz |
| --- | --- |
| `--list` | Escreve a interface pública no terminal, sem gerar páginas |
| `--open` | Abre o resultado no navegador |

### `grizzly add`, `remove`, `update` e `vendor`

```console
$ grizzly add queue --git https://example.com/voce/queue.git
$ grizzly add ansi --path ../ansi
$ grizzly remove ansi
$ grizzly update
```

`add` e `remove` editam a seção `[dependencies]` do arquivo de projeto e mudam só a linha da dependência: os comentários e a ordem do resto do arquivo ficam como você escreveu. Se a dependência nova não pode ser usada, o arquivo volta a ser o que era. Sem `--version`, `add --git` escolhe a tag mais nova e grava no arquivo de projeto os dois primeiros números dela. `update` procura versões mais novas dentro do que o arquivo de projeto aceita, e regrava o `grizzly.lock`; com nomes, só para essas dependências. Sem `update`, as versões nunca mudam sozinhas. `vendor` copia as dependências do Git para a pasta `vendor` do projeto, e a compilação passa a não depender da rede nem do `git`.

As dependências do Git são baixadas com o `git` instalado na máquina, para a pasta `cache` dentro de `GRIZZLY_HOME`, que é `~/.grizzly` quando a variável não está definida.

### `grizzly publish`

Roda todas as conferências, compara a interface pública com a da versão anterior, e marca a versão no repositório Git. Com `--dry-run`, faz tudo menos publicar.

### `grizzly emit-c`

Mostra o C que o compilador gera. O C é legível de propósito: as funções saem como `modulo_funcao`, e as variáveis mantêm o nome.

### `grizzly toolchain`

```console
$ grizzly toolchain
$ grizzly toolchain esp32s3
```

Sem mais nada, baixa o Clang desta versão do Grizzly para a pasta `toolchain` da instalação. O arquivo é conferido por um hash antes de ser aberto, e o Clang novo só toma o lugar do antigo depois de rodar. Se algo falha no caminho, a instalação fica como estava. Se o Clang certo já está lá, o comando diz isso e termina. O download usa o `curl` ou o `wget` do sistema.

O comando procura um compilador C nesta ordem:

| Ordem | Onde | Suportado |
| --- | --- | --- |
| 1 | A variável de ambiente `CC` | Não |
| 2 | O Clang da instalação | Sim |
| 3 | `clang` no `PATH` | Só para quem compilou o Grizzly do código-fonte |
| 4 | `gcc` e depois `cc` no `PATH` | Não |

Com um compilador que não é suportado, cada compilação avisa qual está em uso. O `--fuzz` de `grizzly test` só funciona com o Clang. Se `CC` indica um programa que não roda, isso é um erro, e nenhum outro é tentado no lugar.

Sem nenhum compilador, `build`, `run` e `test` mostram os lugares em que procuraram. Num terminal, eles dizem o tamanho do download e perguntam se podem fazê-lo, e depois seguem com a compilação. Fora de um terminal, como na integração contínua, nada é perguntado, e o erro termina com o comando a rodar.

A pasta `toolchain` só é baixada para um Grizzly instalado, nos sistemas em que ele traz o próprio Clang: Linux e Windows em x86_64, e macOS em arm64. Nos outros casos, a mensagem diz qual compilador instalar.

Com o nome de um chip, baixa o que falta para compilar para ele, com os mesmos cuidados: um Clang que conhece o chip, quando o da instalação não o conhece, e o emulador do ESP32-S3. O emulador do Uno é o QEMU comum, que vem do instalador de programas do seu sistema, e a mensagem diz como obtê-lo. `grizzly build` e `grizzly run` também oferecem o download, quando há alguém no terminal para responder.

### `grizzly help`

```console
$ grizzly help test
$ grizzly help E0501
```

Com o nome de um subcomando, mostra as opções dele. Com um código de erro, mostra uma explicação mais longa do que a mensagem, com um exemplo do erro e do conserto.

## O arquivo de projeto

O `grizzly.toml` fica na raiz do pacote. Um nome de campo que o comando não conhece é um erro, e não é ignorado. Os erros do arquivo de projeto e do `grizzly.lock` têm o código `E0306` e apontam a linha em que estão. Quando o campo `grizzly` pede outra versão, só esse erro aparece, porque os outros campos podem ser dela.

### `[package]`

| Campo | Para que serve | Obrigatório |
| --- | --- | --- |
| `name` | O nome do pacote, pelo qual ele é importado | Sim |
| `version` | A versão, com três partes | Sim |
| `grizzly` | A versão do Grizzly de que o pacote precisa, em dois ou três números. `"0.7"` aceita qualquer `0.7.x`. Outra versão é o erro `E0310`. Sem o campo, qualquer versão serve | Não |
| `description` | Uma linha sobre o que o pacote é | Para publicar |
| `license` | A licença | Para publicar |
| `repository` | O endereço do repositório | Para publicar |
| `unsafe` | `true` se o pacote contém `unsafe`. O padrão é `false` | Não |
| `forbid` | O que o pacote proíbe a si mesmo: `recursion`, `allocator`, `float`, `panic`, `trap` | Não |

### `[build]`

| Campo | Para que serve |
| --- | --- |
| `target` | O alvo do pacote, quando é um só |
| `targets` | A lista de alvos. O primeiro é o padrão |
| `c_sources` | Arquivos C compilados junto com o pacote |
| `c_include` | Pastas onde os cabeçalhos de `import c` são procurados |
| `c_flags` | Opções do compilador C para os arquivos e cabeçalhos do pacote: `-D`, `-U`, `-W`, `-O`, `-std=`, `-m` e as de `-f` que mudam só o código gerado. Outra é um erro |
| `libraries` | Bibliotecas do sistema com que o programa é ligado, pelo nome |
| `const_steps` | O limite de passos para calcular cada constante. O padrão é 10 milhões |

Sem `target` nem `targets`, o alvo é `host`, o computador em que o comando roda. Um alvo que não vem com o Grizzly é o nome de uma dependência que tem a seção `[target]`, como no Capítulo 30. Os dois juntos, uma lista vazia ou um alvo repetido são erros. `--target` aceita só um alvo do pacote.

### `[dependencies]`

```toml
[dependencies]
ansi = { path = "../ansi" }
wire = { git = "https://example.com/voce/wire.git", version = "1.2", options = { stats = true } }
```

| Campo | Para que serve |
| --- | --- |
| `path` | Uma pasta no seu computador |
| `git` | O endereço de um repositório |
| `version` | A versão aceita. `"1.2"` aceita qualquer `1.x` a partir da `1.2` |
| `options` | Valores para as opções da dependência |

### `[mirror]`

O campo `url` dá um segundo lugar de onde baixar as dependências: a dependência `crc` fica em `url/crc.git`. O conteúdo é conferido contra o `grizzly.lock`, e o espelho só serve as versões que ele já grava.

### `[options]`

As opções do próprio pacote, cada uma com o valor padrão, que também define o tipo. Os tipos aceitos são `bool`, inteiro e texto. Dois valores diferentes para a mesma dependência são um erro, a não ser que o próprio programa dê o seu.

### Os outros arquivos

| Arquivo | Quem escreve | Guardar no repositório |
| --- | --- | --- |
| `grizzly.toml` | Você | Sim |
| `grizzly.lock` | O comando | Sim |
| `nome.bind.toml` | Você, ao lado de um cabeçalho C | Sim |
| `build/` | O comando | Não |

## Depurando

O executável aponta para o código Grizzly, e não para o C gerado. Use o depurador que você já usa, como o GDB ou o LLDB:

- os pontos de parada são marcados por arquivo `.grz` e linha;
- as variáveis têm o nome que você deu a elas;
- slices, opcionais, enums e handles aparecem como no código, e não como as structs C que os representam: um `u8` é um número, um `str` é um texto entre aspas, um slice é `[1, 2, 3]`, um opcional vazio é `none`, um erro é `error(Err.Bad)` e um enum é `Shape.Circle(3)`.

Quem mostra os valores assim são dois scripts que vêm com o Grizzly, na pasta `share/grizzly/debug` da instalação. O GDB acha o seu sozinho, porque a compilação de desenvolvimento o leva dentro do executável; ele só pede, uma vez, que a pasta do programa seja de confiança, com `add-auto-load-safe-path` no arquivo `~/.gdbinit`. O LLDB carrega o seu com `command script import`, numa linha do `~/.lldbinit`. No VS Code, a extensão de Grizzly faz isso nas configurações de depuração do CodeLLDB e da extensão de C/C++. A compilação com `--release` não leva nada disso.

Uma mensagem do compilador C nunca deveria aparecer. Todo erro do seu programa é encontrado antes de o C ser gerado, e uma reclamação do compilador C é um defeito do compilador Grizzly, a ser relatado.

## Na integração contínua

Quatro linhas conferem um projeto inteiro:

```console
$ grizzly fmt --check
$ grizzly check --all-targets --all-options --docs
$ grizzly test --schedules 100
$ grizzly publish --dry-run
```

A última só se aplica a bibliotecas, e avisa de uma mudança que quebra antes do dia de publicar.

## Resumo

- Um comando faz tudo, com um arquivo de projeto e um arquivo de versões exatas.
- `check` confere, `build` compila, `run` roda, `test` testa, `fmt` formata, `doc` documenta e `publish` publica.
- `--target`, `--release` e `--option` valem para os quatro primeiros.
- Nenhuma opção desliga conferências.
- `grizzly help` explica qualquer subcomando e qualquer código de erro.

O Capítulo 35 encerra o livro, com um mapa do caminho percorrido e sugestões de por onde seguir.
