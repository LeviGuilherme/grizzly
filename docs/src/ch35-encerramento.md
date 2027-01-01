# Por onde seguir

> **Onde estamos** · [Parte V: Até o metal](parte-5.md) · Capítulo 35 de 35 · fechamento
>
> **Neste capítulo.** O livro termina aqui, com o sistema pronto: o aparelho na placa, o condutor no computador e o protocolo publicado ([Capítulo 33](ch33-biblioteca.md)). Este capítulo mostra o caminho percorrido, quando escolher Grizzly e por onde seguir.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. A *placa* é a placa de desenvolvimento em que ele roda. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. O *protocolo* é a biblioteca `wire`, com o código que o aparelho e o condutor têm em comum. Um *agente de IA* é um modelo de linguagem que decide os passos, junto com o programa que os executa. Uma *bancada* é a mesa em que se monta e se testa um circuito. Uma *porta serial* é a ligação por onde a placa e o computador trocam um byte de cada vez. Um *microcontrolador* é um computador inteiro num chip só, sem tela, sem teclado e sem sistema operacional. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte V](parte-5.md).

Você chegou ao fim. O primeiro programa deste livro escrevia uma linha na tela. Os últimos dividiam trabalho entre tarefas, falavam com os registradores de um microcontrolador e eram publicados para outras pessoas usarem. Este capítulo olha para trás, para o caminho percorrido, e para a frente.

## O caminho

| Capítulos | O que você aprendeu | A garantia que veio junto |
| --- | --- | --- |
| 1 a 4 | Variáveis, tipos, contas, funções e laços | Nenhuma variável sem valor, nenhuma conta que estoura em silêncio |
| 5 a 8 | Referências, o dono único, structs e métodos | Nenhuma referência para algo que deixou de existir |
| 9 a 12 | Enums, `switch`, opcionais e erros | Nenhum caso esquecido, nenhum erro ignorado |
| 13 a 16 | Módulos, pacotes, coleções e alocadores | Fronteiras claras, memória com tamanho conhecido |
| 17 a 20 | Moldes, interfaces e testes | Código genérico conferido antes de ser usado |
| 21 a 24 | Closures, iteradores, pools e recursos | Nenhum handle velho usado por engano, nenhum recurso esquecido |
| 25 a 28 | Tarefas, canais, travas e desenho | Nenhuma disputa por dados, ordem de travas conferida |
| 29 a 32 | Hardware, C, vários alvos e a compilação | O perigo fica marcado, contado e em poucos lugares |
| 33 e 34 | Bibliotecas e o comando `grizzly` | Promessas entre versões conferidas pelo comando |

## A ideia por trás de tudo

Se uma frase resume a linguagem, é esta: **o código não quebra**. Cada regra que pareceu rígida no caminho existe para trocar um defeito que apareceria com o programa em uso por uma mensagem que aparece enquanto você escreve.

Três escolhas sustentam isso, e vale levá-las para os seus programas.

**O que pode ser conferido na compilação, é.** Tipos, donos, referências, casos de um `switch`, ordem de travas, pilha das tarefas, interface de uma biblioteca.

**O que não pode, é conferido ao rodar, sempre.** Um trap para o programa no ponto do defeito, em todos os modos de compilação. Não existe uma versão do programa sem as conferências.

**O que nem assim pode ser conferido, é marcado.** `unsafe` é uma palavra que se procura, se conta e se revisa.

E uma quarta, sobre o tamanho da linguagem: o que uma biblioteca pode fazer não vira palavra da linguagem. Canais, travas, listas, registradores e ponteiros são tipos da biblioteca padrão, escritos com as mesmas regras que valem para o seu código.

## Quando escolher Grizzly

A pergunta de quem acaba de conhecer uma linguagem é simples: por que eu aprenderia isto, e onde eu usaria? A resposta curta é que Grizzly serve a programas que falam com hardware ou que ficam muito tempo no ar, escritos por quem quer a clareza do C sem os defeitos que vêm com ele.

| Você quer | O que Grizzly dá | Capítulo |
| --- | --- | --- |
| Programar uma placa por gosto, como um ESP32 ou um Arduino | Um comando só para compilar e gravar, a lógica testada no computador antes de ir para a placa, e uma mensagem com arquivo e linha no lugar de uma placa que reinicia sem explicar | 29 e 31 |
| Firmware de um produto | Memória com tamanho conhecido, pilha de cada tarefa conferida, e nenhuma disputa por dados entre tarefas e interrupções | 26 e 30 |
| Dividir o trabalho em tarefas sem medo | O compilador recusa o dado dividido sem proteção e confere a ordem das travas | 26 |
| Um serviço que fica meses no ar | Nenhuma pausa de coletor de memória, e nenhum defeito de memória que só aparece depois de semanas | 16 e 24 |
| Um programa que coordena ferramentas e serviços de rede, como o que conduz um agente de IA | Tarefas com limite de tempo e cancelamento, processos que não ficam para trás, respostas lidas aos poucos e memória com teto por pedido | 24 e 26 |
| Uma ferramenta de linha de comando | Um executável só, pequeno, que começa na hora | 21 |
| Melhorar um projeto C que já existe | Trocar um módulo de cada vez, com o resto intocado | 30 e Apêndice F |
| Aprender como um computador funciona | Uma linguagem pequena, com mensagens de erro que ensinam | 4 e 6 |
| Código que precisa de certificação | O C gerado é legível e passa pelo compilador C que já está certificado | 30 |

O que essas linhas têm em comum é o que a linguagem promete, e que nenhuma das três vizinhas entrega junto:

- **Do C,** a sintaxe, o controle sobre cada byte e a presença em todo chip que tenha um compilador C.
- **Do Rust,** as garantias de memória e de concorrência, conferidas antes de o programa rodar.
- **Do Go,** as tarefas e os canais como forma natural de dividir o trabalho, e um comando só para tudo.
- **E de nenhuma delas,** as conferências que nunca são desligadas, a pilha de cada tarefa calculada, e a memória sempre com um tamanho que você escolheu.

### Por onde começar

Comece pequeno, e por algo que seja seu. Um projeto de placa feito por gosto é um bom primeiro passo: um sensor, um LED, uma porta serial. O programa cabe na cabeça, o resultado se vê na bancada, e em poucas horas você passa por quase tudo o que diferencia a linguagem: os tipos com tamanho, as referências, os registradores, uma interrupção tratada como tarefa. Um segundo bom começo é uma ferramenta de linha de comando que você já escreveu em outra linguagem.

Depois disso, você sabe do que a linguagem é capaz, e pode julgar se ela serve ao seu trabalho. Se já existe um projeto em C, o Apêndice F mostra como trazê-lo, um módulo de cada vez.

## Quando escolher outra linguagem

Nenhuma linguagem serve a tudo, e um livro que dissesse o contrário não mereceria confiança. Grizzly foi feito para programas que não podem parar e que têm uma forma conhecida: o firmware de um equipamento, um serviço que fica meses no ar, uma ferramenta de sistema. Fora desse centro, há casos em que outra escolha é melhor.

| O projeto | A escolha | Por quê |
| --- | --- | --- |
| O núcleo de um sistema operacional, um alocador, código que seria quase todo `unsafe` | C | As garantias de Grizzly ficam de fora justamente onde está o trabalho |
| Um chip sem um compilador C completo, como alguns de 8 bits mais antigos | C, com o compilador do fabricante | Grizzly gera C11, e depende de um compilador que o aceite |
| Estruturas de dados muito livres, como as de um navegador ou de um motor de jogos | Rust | As anotações de tempo de vida expressam ligações que os pools não expressam |
| Contas em que cada ciclo do processador conta | Rust ou C | Elas permitem desligar as conferências num trecho medido |
| Código gerado em grande quantidade durante a compilação | Rust | Grizzly não tem macros, de propósito |
| Um serviço comum, mantido por uma equipe grande e que muda sempre | Go | O coletor de memória tira esse assunto da cabeça de todos, e a linguagem é menor |
| Um protótipo que muda toda semana | Go | Há menos decisões a tomar em cada linha |

O que essas linhas têm em comum é o preço. Grizzly pede que você decida cedo quem é dono de cada dado, quanta memória há e o que acontece quando ela acaba. Num programa que precisa durar, essas decisões se pagam. Num que ainda está descobrindo o que é, elas podem vir cedo demais.

As linguagens também convivem. Um projeto em C pode ganhar um módulo em Grizzly, como você viu no Capítulo 30, e esse costuma ser um começo melhor do que reescrever tudo.

## O que praticar

Um livro ensina a ler. Escrever se aprende escrevendo. Algumas sugestões, em ordem de tamanho:

- **Refaça um programa seu.** Pegue algo pequeno que você já escreveu em C ou em Rust, e escreva de novo. É o jeito mais rápido de sentir as diferenças.
- **Uma ferramenta de linha de comando.** Um contador de linhas por tipo de arquivo, um conversor de formatos, um buscador de texto. Usa arquivos, erros, coleções e testes.
- **Uma biblioteca pequena e bem acabada.** Um analisador de um formato simples, com documentação, exemplos que rodam e uma versão publicada.
- **Um serviço com tarefas.** Um servidor que responde a vários clientes, com um grupo de tarefas, canais e um limite de tempo para cada pedido.
- **Um programa para uma placa.** Um sensor lido por uma interrupção, com os dados enviados pela porta serial. Teste a lógica no computador, como no Capítulo 31.
- **Um pedaço de um projeto C que já existe.** Troque um módulo por Grizzly, com `@export`, e mantenha o resto. É o caminho real de adoção, e o Apêndice F o descreve passo a passo.

## Quando o compilador disser não

Vai acontecer muitas vezes, principalmente no começo. Algumas atitudes ajudam.

- **Leia a mensagem até o fim.** As linhas `note` e `help` costumam dizer o conserto. `grizzly help` com o código do erro traz uma explicação mais longa.
- **Desconfie do desenho antes de desconfiar da regra.** Uma briga longa com as regras de referência costuma indicar dados com dois donos. O Capítulo 28 tem as saídas habituais: um dono, um handle, um canal.
- **Não fuja para o `unsafe`.** Ele não desliga as regras, e quase nunca é o conserto para um erro de referência.

## Os apêndices

Os apêndices a seguir são para consulta rápida:

- **A:** as palavras da linguagem e os tipos básicos.
- **B:** os operadores e os símbolos.
- **C:** os códigos de erro e os traps.
- **D:** os atributos.
- **E:** a gramática.
- **F:** um guia para quem vem do C, com a tradução de cada construção.

Bons programas.
