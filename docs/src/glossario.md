# Glossário

Os termos do livro, em ordem alfabética. Cada um aponta para a página que o apresenta e para o capítulo que o explica. As palavras da linguagem, como `struct` e `defer`, estão no [Apêndice A: palavras e tipos](ap-a-palavras.md).

## O livro {#livro}

<div class="glossary">

| Termo | O que quer dizer | Onde é explicado |
| --- | --- | --- |
| **conceito** | Um capítulo de número par. Ele explica com calma o que apareceu na prática anterior. | [Introdução](introducao.md) |
| **estudo** | Uma prática cujo programa resolve em pequeno um problema do projeto, e cujo código não segue adiante. | [O projeto do livro](projeto.md#caminho) |
| **parte** | Cada uma das cinco divisões do livro. Uma parte abre com uma página que diz o que ela ensina e em que fase o projeto está. | [Introdução](introducao.md) |
| **prática** | Um capítulo de número ímpar. Nele você digita, compila e roda um programa, guiado passo a passo. | [Introdução](introducao.md) |

</div>

## O projeto {#projeto}

As palavras do sistema que as práticas constroem. A página [O projeto do livro](projeto.md) mostra o sistema inteiro.

<div class="glossary">

| Termo | O que quer dizer | Onde é explicado |
| --- | --- | --- |
| **agente de IA** | Um modelo de linguagem que decide os passos, junto com o programa que os executa. No projeto, esse programa é o condutor. | [O projeto do livro](projeto.md#sistema) e [Capítulo 27](ch27-counter-server.md) |
| **aparelho** | O aparelho de medida que o livro constrói: o programa `probe`, que recebe comandos de texto, lê e escreve pinos e responde. | [O projeto do livro](projeto.md#pecas) e [Capítulo 5](ch05-palavras.md) |
| **bancada** | A mesa em que se monta e se testa um circuito. Um teste de bancada é feito ali, com aparelhos de medida. | [O projeto do livro](projeto.md#sistema) |
| **comando** | Uma linha de texto que o aparelho recebe e executa, como `write 4 1`. | [O projeto do livro](projeto.md#comandos) |
| **condutor** | O programa `ranger`, que fica entre um modelo de linguagem e o aparelho. Ele recebe o pedido do modelo, confere se é permitido e manda o comando. Roda no computador. | [O projeto do livro](projeto.md#pecas) e [Capítulo 27](ch27-counter-server.md) |
| **ferramenta** | Uma ação que o modelo pode pedir ao condutor, como ler um pino. O condutor só executa as que estão na lista dele. | [Capítulo 15](ch15-registry.md) e [Capítulo 27](ch27-counter-server.md) |
| **harness** | O nome em inglês de um programa como o condutor: a estrutura que conduz um agente de IA. | [Capítulo 27](ch27-counter-server.md) |
| **microcontrolador** | Um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. | [Capítulo 29](ch29-uart-driver.md) |
| **modelo de linguagem** | Um programa que recebe um texto e escreve a continuação dele. No projeto, é ele que decide o próximo comando. | [O projeto do livro](projeto.md#sistema) e [Capítulo 27](ch27-counter-server.md) |
| **peça** | Cada um dos três programas do projeto do livro: o aparelho, o protocolo e o condutor. | [O projeto do livro](projeto.md#pecas) |
| **pino** | Um contato de metal da placa, onde se liga um fio do circuito. Em nível alto ele vale `1`, e em nível baixo, `0`. | [O projeto do livro](projeto.md#sistema) e [Capítulo 33](ch33-biblioteca.md) |
| **placa** | A placa de desenvolvimento em que o aparelho roda: um microcontrolador, os pinos dele e a entrada do cabo. O livro usa um ESP32-S3. | [O projeto do livro](projeto.md#sistema) e [Capítulo 29](ch29-uart-driver.md) |
| **porta serial** | A ligação por onde a placa e o computador trocam um byte de cada vez. O periférico do chip que cuida dela é a UART. | [Capítulo 29](ch29-uart-driver.md) |
| **protocolo** | A biblioteca `wire`, com o código que o aparelho e o condutor têm em comum: a fila em que bytes e comandos esperam a vez. | [O projeto do livro](projeto.md#pecas) e [Capítulo 17](ch17-generic-queue.md) |
| **saída de sinal** | Um pino que pulsa numa proporção que você escolhe, de 0 a 100%. É a primeira coisa que o aparelho aprende a controlar. | [Capítulo 9](ch09-command-parser.md) |
| **sinal de vida** | A linha que o aparelho escreve a cada segundo, com o tempo que está ligado. É por ela que o condutor sabe que o aparelho continua do outro lado do fio. | [Capítulo 31](ch31-heartbeat.md) |

</div>

## A linguagem {#linguagem}

Três nomes ainda mudam de um capítulo para outro. Nos Capítulos [5](ch05-palavras.md), [6](ch06-dono-unico.md) e [22](ch22-closures-iteradores.md), uma *janela* é um slice, e no [Capítulo 8](ch08-structs.md) uma *fatia* também é. No [Capítulo 23](ch23-task-graph.md), uma *tarefa* é um passo do plano de um teste, e não um trecho do programa que roda ao mesmo tempo que os outros.

<div class="glossary">

| Termo | O que quer dizer | Onde é explicado |
| --- | --- | --- |
| **alocador** | Um valor que administra um bloco de memória e entrega pedaços dele a quem pede. Ele é sempre entregue como argumento. | [Parte III](parte-3.md), [Capítulo 16](ch16-colecoes.md) |
| **alvo** | A máquina para a qual o programa é compilado. `host` é o computador em que você está, e os outros alvos são escolhidos com `--target`. | [Parte V](parte-5.md), [Capítulo 31](ch31-heartbeat.md) |
| **arena** | O alocador mais simples. Ela entrega os pedaços um depois do outro e devolve tudo de uma vez. | [Parte III](parte-3.md), [Capítulo 16](ch16-colecoes.md) |
| **array** | Uma sequência de valores do mesmo tipo, de tamanho fixo. O tamanho faz parte do tipo. | [Parte I](parte-1.md), [Capítulo 4](ch04-conceitos-comuns.md) |
| **assinatura** | A primeira linha de uma função: o tipo do valor devolvido, o nome e os parâmetros. | [Parte I](parte-1.md), [Capítulo 4](ch04-conceitos-comuns.md) |
| **atômico** | Um número feito para ser alterado por várias tarefas, do tipo `Atomic<T>`. | [Parte IV](parte-4.md), [Capítulo 26](ch26-concorrencia.md) |
| **atributo** | Uma anotação que começa com `@` e diz ao compilador algo sobre o que vem a seguir. | [Parte V](parte-5.md), [Capítulo 29](ch29-uart-driver.md) e [Apêndice D](ap-d-atributos.md) |
| **biblioteca** | Um pacote que existe para ser usado por outros pacotes. Ele tem um `lib.grz` no lugar do `main.grz`. | [Parte III](parte-3.md), [Capítulo 14](ch14-modulos.md) e [Capítulo 33](ch33-biblioteca.md) |
| **biblioteca padrão** | O conjunto de módulos que vem com a linguagem. O nome de cada um começa com `std`. | [Parte I](parte-1.md), [Capítulo 2](ch02-primeiros-passos.md) |
| **campo** | Cada parte de uma struct, com o seu tipo e o seu nome. | [Parte II](parte-2.md), [Capítulo 8](ch08-structs.md) |
| **canal** | Uma fila em que uma tarefa põe valores e outra os retira. Quem retira espera quando ela está vazia, e quem põe espera quando ela está cheia. | [Parte IV](parte-4.md), [Capítulo 26](ch26-concorrencia.md) |
| **cão de guarda** | Um temporizador do chip que o programa precisa alimentar de tempos em tempos. Se o programa travar, o temporizador chega ao fim e o chip reinicia. | [Parte V](parte-5.md), [Capítulo 30](ch30-baixo-nivel.md) |
| **capacidade** | O número máximo de valores que uma coleção guarda. Ela é escrita no tipo, como em `List<u32, 32>`, ou depende da memória de um alocador. | [Parte III](parte-3.md), [Capítulo 16](ch16-colecoes.md) |
| **capturar** | Usar, dentro de uma closure, uma variável da função em que ela foi escrita. | [Parte III](parte-3.md), [Capítulo 22](ch22-closures-iteradores.md) |
| **closure** | Uma função sem nome, escrita no lugar em que é usada. | [Parte III](parte-3.md), [Capítulo 22](ch22-closures-iteradores.md) |
| **coleção** | Um tipo que guarda uma quantidade variável de valores. As mais usadas são `List`, `Text` e `Map`. | [Parte III](parte-3.md), [Capítulo 16](ch16-colecoes.md) |
| **compilar** | Traduzir o texto de um programa para um arquivo que o computador sabe executar. | [Parte I](parte-1.md), [Capítulo 1](ch01-hello-world.md) |
| **congelada** | Diz-se da origem de uma referência de leitura que ainda vai ser usada: ela pode ser lida, mas não alterada. | [Parte II](parte-2.md), [Capítulo 6](ch06-dono-unico.md) |
| **constante** | Um valor com nome que não muda depois de criado, declarado com `const`. | [Parte I](parte-1.md), [Capítulo 4](ch04-conceitos-comuns.md) e [Capítulo 32](ch32-compilacao.md) |
| **contrato** | Uma regra escrita na assinatura de uma função, com `where`, que diz o que a função exige de quem a chama. | [Parte II](parte-2.md), [Capítulo 12](ch12-erros.md) |
| **corrida de dados** | O defeito em que duas tarefas mexem no mesmo dado ao mesmo tempo, e o resultado muda de uma execução para outra. Em Grizzly, o programa que teria uma não compila. | [Parte IV](parte-4.md), [Capítulo 25](ch25-sensor-pipeline.md) e [Capítulo 26](ch26-concorrencia.md) |
| **dado simples** | Um valor que é só o conjunto dos seus bytes, como um número. Atribuir um dado simples faz uma cópia. | [Parte II](parte-2.md), [Capítulo 6](ch06-dono-unico.md) |
| **deadlock** | O defeito em que tarefas esperam umas pelas outras para sempre. Em Grizzly, ele é um trap. | [Parte IV](parte-4.md), [Capítulo 26](ch26-concorrencia.md) |
| **defeito** | Uma falha causada por quem escreveu o programa, como uma posição fora do array. Um defeito termina num trap. | [Parte II](parte-2.md), [Capítulo 12](ch12-erros.md) |
| **dependência** | Um pacote que outro pacote usa. | [Parte III](parte-3.md), [Capítulo 14](ch14-modulos.md) |
| **dono** | A variável que guarda um valor. Todo valor tem um único dono, e deixa de existir quando o dono chega ao fim do escopo. | [Parte II](parte-2.md), [Capítulo 6](ch06-dono-unico.md) |
| **driver** | O código que controla um periférico. | [Parte V](parte-5.md), [Capítulo 29](ch29-uart-driver.md) |
| **empréstimo** | O acesso que uma função recebe a um valor sem virar dona dele. Vários podem ler ao mesmo tempo, ou um só pode escrever. | [Parte II](parte-2.md), [Capítulo 6](ch06-dono-unico.md) |
| **erro** | O valor que uma função devolve no lugar do resultado quando acontece uma falha esperada. O tipo `T!E` é um `T`, quando deu certo, ou um erro `E`. | [Parte II](parte-2.md), [Capítulo 12](ch12-erros.md) |
| **escopo** | O trecho em que uma variável existe: da linha em que é declarada até o fim do bloco. | [Parte I](parte-1.md), [Capítulo 4](ch04-conceitos-comuns.md) |
| **executável** | O arquivo que a compilação produz. Ele roda sozinho, mesmo num computador em que Grizzly não está instalado. | [Parte I](parte-1.md), [Capítulo 1](ch01-hello-world.md) |
| **faixa** | Uma sequência de números escrita como `a..b`. Ela começa em `a` e termina antes de `b`. | [Parte I](parte-1.md), [Capítulo 4](ch04-conceitos-comuns.md) |
| **falha esperada** | Uma falha causada pelo mundo de fora, como um texto digitado errado. O programa a recebe como um erro, e a trata. | [Parte II](parte-2.md), [Capítulo 12](ch12-erros.md) |
| **fila circular** | Uma fila que guarda um número fixo de valores e os devolve na ordem em que chegaram. Quando chega ao fim do seu array, ela volta a usar o começo. | [Parte II](parte-2.md), [Capítulo 7](ch07-ring-buffer.md) |
| **função** | Um trecho de programa com nome, que recebe valores e pode devolver um. | [Parte I](parte-1.md), [Capítulo 4](ch04-conceitos-comuns.md) |
| **generic** | Uma struct ou uma função escrita uma vez para muitos tipos, com parâmetros entre `<` e `>`. Ela funciona como um molde: o compilador gera uma versão para cada uso. | [Parte III](parte-3.md), [Capítulo 18](ch18-generics.md) |
| **grupo** | O valor que cria as tarefas. Toda tarefa pertence a um grupo, e o grupo precisa chegar ao `join`, que espera todas elas. | [Parte IV](parte-4.md), [Capítulo 26](ch26-concorrencia.md) |
| **handle** | O que um pool entrega quando guarda um valor. É a única forma de chegar ao valor. | [Parte III](parte-3.md), [Capítulo 24](ch24-pools.md) |
| **hex dump** | Uma listagem que mostra cada byte de um arquivo como um número, dezesseis por linha. | [Parte III](parte-3.md), [Capítulo 21](ch21-hex-dump.md) |
| **instrução** | Cada passo que o programa executa. Uma instrução termina com ponto e vírgula. | [Parte I](parte-1.md), [Capítulo 2](ch02-primeiros-passos.md) |
| **interface** | Uma lista de funções que um tipo precisa ter. Num generic, `T: Interface` só aceita os tipos que a têm. A palavra também nomeia o conjunto do que um módulo torna público. | [Parte III](parte-3.md), [Capítulo 18](ch18-generics.md) |
| **interrupção** | O aviso com que o chip para o que o programa está fazendo, chama uma função dele e depois devolve o controle. | [Parte V](parte-5.md), [Capítulo 30](ch30-baixo-nivel.md) |
| **iterador** | Um valor que entrega outros valores, um de cada vez. O `for` sabe percorrê-lo. | [Parte III](parte-3.md), [Capítulo 22](ch22-closures-iteradores.md) |
| **literal** | Um número escrito no próprio programa, como `6`. Ele assume o tipo que o lugar pede. | [Parte I](parte-1.md), [Capítulo 4](ch04-conceitos-comuns.md) |
| **método** | Uma função escrita dentro de um tipo, como uma struct, que recebe um valor desse tipo como primeiro parâmetro. Ela é chamada com um ponto depois do valor. | [Parte II](parte-2.md), [Capítulo 8](ch08-structs.md) |
| **módulo** | Um conjunto de funções e tipos com um nome. Cada arquivo `.grz` é um módulo. | [Parte I](parte-1.md), [Capítulo 2](ch02-primeiros-passos.md) e [Capítulo 14](ch14-modulos.md) |
| **molde** | A imagem que o livro usa para um generic. `Queue<T>` é o molde, e `Queue<u8>` é um tipo feito com ele. | [Parte III](parte-3.md), [Capítulo 17](ch17-generic-queue.md) e [Capítulo 18](ch18-generics.md) |
| **mover** | Passar um recurso para outro dono. A variável antiga deixa de valer. | [Parte II](parte-2.md), [Capítulo 6](ch06-dono-unico.md) |
| **opcional** | O tipo `T?`, que contém um valor de `T` ou é `none`. | [Parte II](parte-2.md), [Capítulo 10](ch10-enums.md) |
| **origem** | O lugar de onde uma referência veio. Uma referência nunca vive mais que a origem. | [Parte II](parte-2.md), [Capítulo 6](ch06-dono-unico.md) |
| **overflow** | Uma conta cujo resultado não cabe no tipo. Em Grizzly, um overflow é um trap. | [Parte I](parte-1.md), [Capítulo 4](ch04-conceitos-comuns.md) |
| **pacote** | Uma pasta de módulos que forma um programa, com um `main.grz`, ou uma biblioteca, com um `lib.grz`. | [Parte III](parte-3.md), [Capítulo 14](ch14-modulos.md) |
| **pacote de alvo** | O pacote que conhece um chip: o código de partida, a tabela de interrupções e a forma de carregar o programa. Os do ESP32-S3 e do Arduino Uno vêm com Grizzly. | [Parte V](parte-5.md), [Capítulo 29](ch29-uart-driver.md) e [Capítulo 30](ch30-baixo-nivel.md) |
| **padrão** | O que vem depois de `case`: a descrição de um formato de valor, que pode ter nomes, valores fixos e `_`. | [Parte II](parte-2.md), [Capítulo 10](ch10-enums.md) |
| **parâmetro** | Cada valor que uma função recebe, declarado na assinatura com o seu tipo e o seu nome. A função recebe uma cópia do valor entregue na chamada. O [Capítulo 6](ch06-dono-unico.md) explica os dois casos em que não há cópia: o valor que é um recurso, que passa a ser da função, e o parâmetro `ref` ou `const ref`. | [Parte I](parte-1.md), [Capítulo 4](ch04-conceitos-comuns.md) |
| **parâmetro de tipo** | Um nome entre `<` e `>`, como `T`, que fica no lugar de um tipo que só é escolhido no uso. | [Parte III](parte-3.md), [Capítulo 18](ch18-generics.md) |
| **periférico** | Uma parte do chip que faz um trabalho, como enviar bytes pela porta serial. O programa a controla por registradores. | [Parte V](parte-5.md), [Capítulo 29](ch29-uart-driver.md) |
| **pilha** | A memória em que as funções de uma tarefa guardam as suas variáveis. O compilador calcula quanta pilha cada tarefa pode chegar a usar. | [Parte IV](parte-4.md), [Capítulo 26](ch26-concorrencia.md) |
| **ponteiro cru** | Um endereço com um tipo, sem as garantias de uma referência. É o tipo `Ptr<T>`, da biblioteca padrão. | [Parte V](parte-5.md), [Capítulo 30](ch30-baixo-nivel.md) |
| **pool** | Um conjunto de valores do mesmo tipo, em que cada valor tem um lugar que não muda. | [Parte III](parte-3.md), [Capítulo 24](ch24-pools.md) |
| **privado** | O que só o próprio módulo enxerga. Tudo o que um módulo declara é privado, a menos que seja marcado com `pub`. | [Parte III](parte-3.md), [Capítulo 14](ch14-modulos.md) |
| **processo** | Um programa em execução. Com o módulo `std.process`, um programa inicia outros, conversa com eles e os encerra. | [Parte IV](parte-4.md), [Capítulo 26](ch26-concorrencia.md) |
| **público** | O que um módulo oferece aos outros, marcado com `pub`. O conjunto do que é público forma a interface do módulo. | [Parte III](parte-3.md), [Capítulo 14](ch14-modulos.md) |
| **recurso** | Um valor que representa algo de fora do programa, como um arquivo aberto, e que precisa ser encerrado exatamente uma vez. Um recurso não é copiado. | [Parte II](parte-2.md), [Capítulo 6](ch06-dono-unico.md) e [Capítulo 24](ch24-pools.md) |
| **referência** | O nome comum de tudo o que dá acesso a um dado sem ser dono dele, como um slice ou um parâmetro `ref`. | [Parte II](parte-2.md), [Capítulo 6](ch06-dono-unico.md) |
| **registrador** | Uma posição de memória num endereço fixo, que não guarda dados do programa. Escrever nela é dar uma ordem ao chip, e ler é perguntar algo a ele. | [Parte V](parte-5.md), [Capítulo 29](ch29-uart-driver.md) |
| **slice** | Um pedaço de um array que tem outro dono. Ele guarda só onde o pedaço começa e quantos elementos tem. O tipo `str` é um slice de texto. | [Parte II](parte-2.md), [Capítulo 6](ch06-dono-unico.md) |
| **tarefa** | Um trecho do programa que roda ao mesmo tempo que os outros: uma função com a sua própria pilha. | [Parte IV](parte-4.md), [Capítulo 26](ch26-concorrencia.md) |
| **teste** | Uma função marcada com `@test`, que usa o código e afirma com `assert` o que deve ser verdade. | [Parte III](parte-3.md), [Capítulo 20](ch20-testes.md) |
| **tipo** | O que diz quanto espaço um valor ocupa e o que se pode fazer com ele. O compilador conhece o tipo de tudo antes de o programa rodar. | [Parte I](parte-1.md), [Capítulo 4](ch04-conceitos-comuns.md) |
| **trap** | A parada do programa no ponto em que ele detectou um defeito. A mensagem diz o tipo do defeito, o arquivo e a linha. | [Parte I](parte-1.md), [Capítulo 3](ch03-hailstone.md) e [Capítulo 12](ch12-erros.md) |
| **trava** | O tipo `Mutex<T>`, que protege um valor de qualquer tipo. O valor só é alcançado dentro de `lock`. | [Parte IV](parte-4.md), [Capítulo 26](ch26-concorrencia.md) |
| **travada** | Diz-se da origem de uma referência de escrita que ainda vai ser usada: ninguém mais toca nela. | [Parte II](parte-2.md), [Capítulo 6](ch06-dono-unico.md) |
| **UART** | O periférico da porta serial. Ele envia e recebe bytes por dois fios. | [Parte V](parte-5.md), [Capítulo 29](ch29-uart-driver.md) |
| **`unsafe`** | A palavra que você escreve antes de uma expressão para assinar um fato que o compilador não pode conferir. Ela não desliga nenhuma conferência. | [Parte V](parte-5.md), [Capítulo 30](ch30-baixo-nivel.md) |
| **variante** | Cada uma das possibilidades de um `enum`. Uma variante pode carregar dados, que só existem quando o valor é aquela variante. | [Parte II](parte-2.md), [Capítulo 10](ch10-enums.md) |
| **variável** | Um lugar com nome onde o programa guarda um valor. | [Parte I](parte-1.md), [Capítulo 4](ch04-conceitos-comuns.md) |

</div>

## Palavras de computação {#computacao}

As palavras que um livro de programação costuma dar por sabidas. Elas aparecem em muitos capítulos, e a terceira coluna aponta para um em que a palavra é usada de perto.

<div class="glossary">

| Termo | O que quer dizer | Onde aparece |
| --- | --- | --- |
| **bit** | A menor unidade de informação: vale 0 ou 1. | [Capítulo 4](ch04-conceitos-comuns.md) |
| **bloco** | As linhas entre `{` e `}`. Uma variável existe até o fim do bloco em que foi declarada. Um bloco de memória, ou de um arquivo, é outra coisa: um pedaço de bytes seguidos. | [Capítulo 2](ch02-primeiros-passos.md) e [Capítulo 4](ch04-conceitos-comuns.md) |
| **buffer** | Um lugar da memória em que os bytes esperam enquanto são lidos ou escritos. Nos programas do livro ele costuma ser um array de `u8`. | [Capítulo 6](ch06-dono-unico.md) e [Capítulo 21](ch21-hex-dump.md) |
| **byte** | Um grupo de 8 bits, que guarda um número de 0 a 255. É a unidade em que se mede a memória. | [Capítulo 4](ch04-conceitos-comuns.md) |
| **chip** | O circuito fechado numa peça só que executa o programa. Quando o livro diz o chip, ele fala do microcontrolador da placa. | [Capítulo 29](ch29-uart-driver.md) |
| **emulador** | Um programa que imita a placa no computador. Com ele, os programas para a placa rodam sem ela. | [Capítulo 29](ch29-uart-driver.md) |
| **endereço** | O número que diz em que lugar da memória está um valor. | [Capítulo 4](ch04-conceitos-comuns.md) e [Capítulo 6](ch06-dono-unico.md) |
| **escalonador** | A parte que decide qual tarefa roda em cada momento. Num microcontrolador, é um pedaço pequeno da biblioteca. | [Capítulo 26](ch26-concorrencia.md) |
| **hash** | Um resumo de tamanho fixo calculado a partir do conteúdo de um arquivo. Se o conteúdo muda, o resumo também muda. | [Capítulo 14](ch14-modulos.md) |
| **hexadecimal** | A escrita dos números em base 16, com os algarismos de `0` a `9` e as letras de `a` a `f`. Dois algarismos bastam para um byte. | [Capítulo 21](ch21-hex-dump.md) |
| **JSON** | Um formato de texto para trocar dados entre programas, com nomes e valores entre chaves. | [Capítulo 24](ch24-pools.md) e [Capítulo 27](ch27-counter-server.md) |
| **memória** | O lugar em que os valores ficam enquanto o programa roda. Ela é medida em bytes, e cada byte tem um endereço. | [Capítulo 6](ch06-dono-unico.md) |
| **núcleo** | Cada uma das partes de um processador que executam instruções ao mesmo tempo que as outras. | [Capítulo 26](ch26-concorrencia.md) |
| **ponteiro** | Um valor que guarda um endereço de memória. É a forma de um programa em C chegar a um dado que está em outro lugar. | [Capítulo 6](ch06-dono-unico.md) |
| **processador** | A parte do computador ou do chip que executa as instruções de um programa. | [Capítulo 2](ch02-primeiros-passos.md) |
| **servidor** | Um programa que fica à espera de pedidos e responde a cada um. | [Capítulo 26](ch26-concorrencia.md) e [Capítulo 27](ch27-counter-server.md) |
| **sistema operacional** | O programa que administra o computador, como o Linux, o macOS e o Windows. Ele cuida do teclado, da tela, dos arquivos e dos outros programas. Um microcontrolador não tem um. | [Capítulo 29](ch29-uart-driver.md) |
| **terminal** | A tela de texto em que você digita comandos e lê as respostas. | [Capítulo 1](ch01-hello-world.md) |
| **thread** | A linha de execução que o sistema operacional oferece a um programa. Num computador, as tarefas de Grizzly são distribuídas entre threads. | [Capítulo 26](ch26-concorrencia.md) |
| **UTF-8** | A forma de guardar texto em bytes que Grizzly usa. Uma letra sem acento ocupa um byte, e uma letra com acento, dois. | [Capítulo 2](ch02-primeiros-passos.md) e [Capítulo 21](ch21-hex-dump.md) |

</div>
