<p align="center"><img src="images/grizzly-lockup.svg" alt="Grizzly Programming Language" width="280"></p>

# Introdução

Boas-vindas a _A Linguagem Grizzly_, um livro introdutório sobre Grizzly. Grizzly é uma linguagem de sistemas com a cara do C, tão rápida e leve quanto C e tão segura e robusta quanto Rust. Quem programa nesse nível costuma ter que escolher: ou fica com o controle total e a simplicidade do C e aceita os defeitos de memória que vêm junto, ou fica com as garantias do Rust e aceita uma linguagem maior e mais difícil de aprender. Grizzly recusa essa escolha. O código tem a aparência e o custo do C, e o compilador prova, antes de o programa rodar, que ele não acessa memória liberada, não sai dos limites de um array e não tem corrida de dados.

O nome vem do urso-pardo das Montanhas Rochosas, que é o símbolo da linguagem.

## Para quem é o Grizzly

Grizzly serve a muita gente, por motivos diferentes. Vamos ver os grupos mais importantes.

### Quem vem do C e de linguagens parecidas

Quem já escreve C, C++, C#, Java, Go ou JavaScript lê Grizzly no primeiro dia. Declarações, operadores, `if`, `while`, `for`, structs e funções se escrevem como em C, e não há macros nem headers para decorar. As regras novas são poucas e cabem em poucos capítulos: o dono único, as referências e os pools. O que muda de verdade é o que o compilador recusa, e cada recusa vem com o arquivo, a linha e a explicação.

Quem tem um projeto em C não precisa reescrevê-lo de uma vez. Um módulo em Grizzly chama o código C que já existe e é chamado por ele, sem camada de adaptação e sem custo em execução, e o compilador gera C11 legível, compilado pelo mesmo compilador C do projeto. A migração é feita um módulo por vez, com o resto intacto, e cada módulo migrado já ganha as verificações.

### Equipes de desenvolvedores

Código de baixo nível é terreno fértil para defeitos sutis. Na maioria das linguagens, eles só são encontrados com muito teste e com a revisão cuidadosa de quem tem anos de experiência. Em Grizzly, o compilador faz o papel de porteiro: ele se recusa a compilar código com esses defeitos, inclusive os de concorrência. Uma equipe com níveis variados de experiência pode então gastar o tempo de revisão na lógica do programa, e não na caça a um ponteiro solto.

O que não pode ser provado fica à vista. O código que precisa contornar as regras vai dentro de blocos `unsafe`, pequenos e fáceis de localizar, e é neles que a revisão se concentra.

Grizzly também traz ferramentas atuais para a programação de sistemas, todas no mesmo comando:

- `grizzly build` compila o projeto e resolve as dependências, sem Makefile e sem headers.
- `grizzly fmt` formata o código num estilo único, o que encerra as discussões de estilo.
- `grizzly test` roda os testes escritos ao lado do código.
- `grizzly emit-c` mostra o C que o compilador gera, para quem quer conferir o custo de cada construção.

### Estudantes

Grizzly é para estudantes e para quem quer aprender como um computador funciona por baixo: memória, ponteiros, interrupções, sistemas operacionais. A linguagem é pequena o bastante para caber na cabeça de uma pessoa, e as mensagens do compilador explicam o que está errado antes que o erro vire uma falha difícil de reproduzir. Este livro existe para tornar esses assuntos acessíveis a mais gente.

### Empresas

Grizzly foi feito para programas limitados por CPU e por memória: firmware, drivers, núcleos de sistema operacional, bancos de dados, núcleos numéricos e bibliotecas de baixo nível. O compilador gera C11, e isso tem duas consequências práticas para quem mantém um produto. A primeira é que Grizzly roda em qualquer lugar onde exista um compilador C, do menor microcontrolador ao servidor. A segunda é que a adoção pode ser gradual: um módulo em Grizzly chama e é chamado por código C já existente, sem camada de adaptação e sem custo em execução.

### Quem quer ler o código e participar

Grizzly é para quem quer ver por dentro a linguagem que usa. O código-fonte do compilador, das ferramentas e deste livro é público: você pode ler, usar, estudar e modificar tudo. A licença só não permite oferecer o Grizzly num produto ou serviço comercial que concorra com ele, e cada versão passa a valer sob a licença Apache 2.0 dois anos depois de publicada. Por isso dizemos que o Grizzly tem o código-fonte disponível, e não que é código aberto. Os programas que você compila com ele são seus, sem nenhuma obrigação com o projeto.

A participação abre em duas fases. Enquanto a linguagem está sendo definida, até a versão 1.2.0, o que mais ajuda é evidência: o relato de um defeito, um programa que compila e quebra uma garantia, um caso para a suíte de testes ou um programa para a suíte de desempenho. A partir da versão 1.2.0, mudanças no compilador, nas ferramentas e na própria linguagem são bem-vindas, cada uma revisada antes de entrar. Nas duas fases, os princípios da linguagem ficam com o autor dela. O arquivo `CONTRIBUTING.md`, no repositório, diz como participar em cada fase.

### Pessoas que valorizam velocidade e estabilidade

Grizzly é para quem quer velocidade e estabilidade numa linguagem. Velocidade tem aqui dois sentidos: a rapidez com que o programa roda e a rapidez com que se escreve um programa correto. As garantias são provadas na compilação e não custam nada em execução. Não há coletor de lixo nem runtime, o heap é opcional e todo alocador é passado explicitamente. Uma checagem em execução só existe onde a prova não é possível, e sempre pode ser vista e evitada.

A estabilidade vem das mesmas verificações. Elas continuam valendo quando o código cresce e é reorganizado, e por isso mudar um programa em Grizzly não dá o medo que dá mexer em código antigo escrito numa linguagem sem essas checagens.

Grizzly espera servir a muitas outras pessoas; os grupos acima são só os mais visíveis. A ambição da linguagem é acabar com uma troca que programadores aceitam há décadas: ter segurança _e_ simplicidade, controle _e_ garantias. Experimente Grizzly e veja se as escolhas dele funcionam para você.

## Para quem é este livro

Este livro supõe que você já programou em alguma linguagem, mas não supõe qual. Quem conhece C vai reconhecer a sintaxe desde a primeira página, e quem conhece Rust vai reconhecer as garantias, mas nenhuma das duas é pré-requisito. Não gastamos tempo explicando o que é programar. Se você nunca programou, vai aproveitar melhor um livro que seja uma introdução à programação.

## Como usar este livro

O livro foi escrito para ser lido em ordem, do começo ao fim, e os capítulos andam em pares. O capítulo ímpar é uma **prática**: você digita, compila e roda um programa pequeno, guiado passo a passo. O capítulo par que vem logo depois é o **conceito**: ele explica com calma tudo o que apareceu naquele programa.

A ordem é de propósito. Primeiro você vê o programa funcionando, e só depois lê a explicação, já com um exemplo concreto na cabeça. Cada prática usa apenas o que os capítulos anteriores já explicaram e o que o capítulo seguinte vai explicar. Por isso, numa prática, é normal encontrar uma linha que você ainda não entende por completo. Siga em frente: a explicação está a poucas páginas dali.

Os programas das práticas têm nome, e alguns voltam mais de uma vez ao longo do livro para crescer com os conceitos novos.

Do [Capítulo 5](ch05-palavras.md) em diante, esses programas formam um sistema só. A página [O projeto do livro](projeto.md) mostra esse sistema pronto, as peças dele e o que cada prática acrescenta.

Os capítulos estão reunidos em cinco partes. Cada parte abre com uma página que diz o que você já sabe ao chegar ali, o que cada capítulo traz, como fica o projeto no fim dela e os termos que ela apresenta.

### Parte I: O começo

A [Parte I](parte-1.md) vem antes do projeto. São dois programas soltos, para você instalar Grizzly e conhecer a base da linguagem.

No **Capítulo 1** você escreve, compila e roda o `hello-world`. O **Capítulo 2** explica o que acabou de acontecer: como instalar Grizzly, as partes de um programa, o comando `grizzly` e os arquivos `.grz`.

No **Capítulo 3** você escreve o `hailstone`, que parte de um número digitado por você e calcula a sequência de Collatz: se o número é par, divide por 2; se é ímpar, multiplica por 3 e soma 1, até chegar em 1. O **Capítulo 4** cobre os conceitos que Grizzly tem em comum com outras linguagens: variáveis, tipos, funções, comentários e controle de fluxo, além do que acontece quando uma conta estoura o tipo.

### Parte II: Memória e tipos

Na [Parte II](parte-2.md) começa o projeto do livro, com as primeiras peças, cada uma no seu arquivo.

No **Capítulo 5** você começa o `probe`, um aparelho de medida que obedece a comandos de texto, e passa texto de uma função para outra. O **Capítulo 6** explica a regra do dono único, que é o centro da linguagem: o move, os empréstimos com `ref` e `const ref`, os slices e as referências.

No **Capítulo 7** você constrói a fila circular em que os bytes de um comando esperam, o `ring-buffer`. O **Capítulo 8** trata de structs e métodos.

No **Capítulo 9** o aparelho passa a entender comandos, com o `command-parser`. O **Capítulo 10** cobre enums, o `switch` exaustivo, os tipos opcionais `T?` e os padrões.

No **Capítulo 11** você escreve o leitor de configuração do condutor, o `config-reader`, que precisa lidar com arquivos malformados. O **Capítulo 12** explora o tratamento de erros: as falhas irrecuperáveis, que param o programa com um trap, e as recuperáveis, que aparecem no tipo como `T!E`.

### Parte III: Programas maiores

Na [Parte III](parte-3.md) os arquivos soltos viram pacotes, e começa o `wire`, a biblioteca que os dois lados do sistema têm em comum.

No **Capítulo 13** você junta os arquivos do aparelho numa pasta, a `probe`, e a divide em módulos. O **Capítulo 14** apresenta pacotes e módulos, e as regras de visibilidade que organizam o código e a sua interface pública.

No **Capítulo 15** você monta o registro de ferramentas do condutor, o `registry`. O **Capítulo 16** apresenta as coleções mais usadas (listas, texto e tabelas de chave e valor), que podem ter a capacidade fixada no tipo, como um array, ou tirar memória de um alocador, que em Grizzly é sempre passado explicitamente.

No **Capítulo 17** você escreve uma fila que serve para qualquer tipo, o primeiro módulo do `wire`. O **Capítulo 18** entra em generics, interfaces e na origem das referências, que permitem escrever código válido para vários tipos.

No **Capítulo 19** você escreve os testes dessa fila. O **Capítulo 20** é todo sobre testes, que continuam necessários mesmo com as garantias da linguagem, porque o compilador não sabe se a lógica do seu programa está certa.

No **Capítulo 21** você constrói o `hex-dump`, uma ferramenta de linha de comando que mostra o conteúdo de um arquivo em hexadecimal. O **Capítulo 22** explora closures e iteradores, recursos que vêm das linguagens funcionais, e mostra que eles custam o mesmo que um laço escrito à mão.

No **Capítulo 23** você guarda o plano de um teste de bancada, uma lista de tarefas com dependências entre elas, o `task-graph`. O **Capítulo 24** trata de pools e handles, que são a forma de Grizzly construir estruturas de dados ligadas, e da liberação de recursos com `Drop` e `Linear`.

### Parte IV: Concorrência

Na [Parte IV](parte-4.md) os programas passam a fazer várias coisas ao mesmo tempo, e o `ranger` opera pela primeira vez um servidor de comandos, o `counter-server`.

No **Capítulo 25** o aparelho passa a medir em vários pontos ao mesmo tempo, cada um na sua tarefa, no `sensor-pipeline`. O **Capítulo 26** explica as tarefas, os canais e os dados divididos, e mostra a parte da biblioteca que fala com a rede e com outros programas.

No **Capítulo 27** você escreve o servidor de comandos do aparelho, o `counter-server`, e a primeira versão do condutor, o `ranger`, que opera o aparelho a pedido de um modelo de linguagem. O **Capítulo 28** transforma as escolhas feitas até ali em orientações de desenho.

### Parte V: Até o metal

Na [Parte V](parte-5.md) o `probe` vai para a placa, e as três peças do projeto trabalham juntas.

No **Capítulo 29** o aparelho vai para a placa: você escreve o driver da porta serial de um ESP32-S3. O **Capítulo 30** cobre o baixo nível: `unsafe`, registradores de hardware, layout de dados e interrupções.

No **Capítulo 31** você escreve o sinal de vida do aparelho, o `heartbeat`, um programa só que roda no computador e na placa. O **Capítulo 32** explica o que o compilador faz antes de o programa rodar.

No **Capítulo 33** você publica o `wire` como biblioteca. O **Capítulo 34** olha o comando `grizzly` mais de perto e fala das boas práticas para compartilhar código.

O **Capítulo 35** encerra o livro: diz quando escolher Grizzly e por onde seguir.

### Apêndices

Por fim, os apêndices trazem informação em formato de referência. O **Apêndice A** lista as palavras da linguagem e os tipos básicos, o **Apêndice B** os operadores e símbolos, o **Apêndice C** os códigos de erro e os traps, o **Apêndice D** os atributos e o **Apêndice E** a gramática. O **Apêndice F** é um guia para quem vem do C e quer trazer um projeto que já existe.

Para quem vem de outra linguagem, o [Apêndice G](ap-g-outras-linguagens.md) tem uma parte para C++, outra para C#, para Java, para Go e para JavaScript. Ele diz o que muda e quais capítulos ler depressa.

Depois dos apêndices, o [Glossário](glossario.md) reúne os termos do livro em ordem alfabética.

Não existe jeito errado de ler este livro. Se quiser pular adiante, pule. Talvez você precise voltar a um capítulo anterior quando algo não fizer sentido, e tudo bem.

Uma parte importante de aprender Grizzly é aprender a ler as mensagens de erro do compilador, porque são elas que levam você ao código que funciona. Por isso o livro traz muitos exemplos que não compilam, acompanhados da mensagem que o compilador mostra em cada caso. Se você copiar e rodar um exemplo qualquer, ele pode não compilar. Leia o texto em volta para saber se aquele exemplo deveria mesmo dar erro. Uma marca acima do código ajuda a reconhecer os exemplos que não foram feitos para funcionar:

| Marca | Significado |
| --- | --- |
| **Não compila** | O compilador recusa este código. |
| **Gera trap** | Este código compila, mas para com um trap ao rodar. |
| **Comportamento indesejado** | Este código compila e roda, mas não faz o que se queria. |

Na maioria dos casos, o texto leva você à versão correta do código que não compila.

## Código-fonte

Os arquivos a partir dos quais este livro é gerado estão no [GitHub](https://github.com/LeviGuilherme/grizzly/tree/main/docs/src).
