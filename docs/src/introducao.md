# Introdução

Boas-vindas a _A Linguagem Grizzly_, um livro introdutório sobre Grizzly. Grizzly é uma linguagem de sistemas e embarcados que se escreve como C e é verificada como Rust. Quem programa nesse nível costuma ter que escolher: ou fica com o controle total e a simplicidade do C e aceita os defeitos de memória que vêm junto, ou fica com as garantias do Rust e aceita uma linguagem maior e mais difícil de aprender. Grizzly recusa essa escolha. O código tem a aparência e o custo do C, e o compilador prova, antes de o programa rodar, que ele não acessa memória liberada, não sai dos limites de um array e não tem corrida de dados.

O nome vem do urso-pardo das Montanhas Rochosas, que é o símbolo da linguagem.

## Para quem é o Grizzly

Grizzly serve a muita gente, por motivos diferentes. Vamos ver os grupos mais importantes.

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

### Desenvolvedores de código aberto

Grizzly é para quem quer construir a própria linguagem, suas ferramentas, suas bibliotecas e sua comunidade. O compilador, a especificação e este livro são abertos, e contribuições são bem-vindas.

### Pessoas que valorizam velocidade e estabilidade

Grizzly é para quem quer velocidade e estabilidade numa linguagem. Velocidade tem aqui dois sentidos: a rapidez com que o programa roda e a rapidez com que se escreve um programa correto. As garantias são provadas na compilação e não custam nada em execução. Não há coletor de lixo nem runtime, o heap é opcional e todo alocador é passado explicitamente. Uma checagem em execução só existe onde a prova não é possível, e sempre pode ser vista e evitada.

A estabilidade vem das mesmas verificações. Elas continuam valendo quando o código cresce e é reorganizado, e por isso mudar um programa em Grizzly não dá o medo que dá mexer em código antigo escrito numa linguagem sem essas checagens.

Grizzly espera servir a muitas outras pessoas; os grupos acima são só os mais visíveis. A ambição da linguagem é acabar com uma troca que programadores aceitam há décadas: ter segurança _e_ simplicidade, controle _e_ garantias. Experimente Grizzly e veja se as escolhas dele funcionam para você.

## Para quem é este livro

Este livro supõe que você já programou em alguma linguagem, mas não supõe qual. Quem conhece C vai reconhecer a sintaxe desde a primeira página, e quem conhece Rust vai reconhecer as garantias, mas nenhuma das duas é pré-requisito. Não gastamos tempo explicando o que é programar. Se você nunca programou, vai aproveitar melhor um livro que seja uma introdução à programação.

## Como usar este livro

O livro foi escrito para ser lido em ordem, do começo ao fim. Os capítulos finais se apoiam em conceitos dos primeiros, e os primeiros às vezes deixam um assunto pela metade para retomá-lo mais adiante.

Há dois tipos de capítulo: os de conceito e os de projeto. Num capítulo de conceito você aprende um aspecto da linguagem. Num capítulo de projeto construímos juntos um programa pequeno, aplicando o que foi visto até ali. Os capítulos 2, 12 e 21 são de projeto, e os demais são de conceito.

O **Capítulo 1** explica como instalar Grizzly, como escrever um programa "Olá, mundo!" e como usar o comando `grizzly` para criar e compilar um projeto. O **Capítulo 2** é uma introdução prática: nele você escreve um jogo de adivinhação de números. Os conceitos aparecem ali em alto nível, e os capítulos seguintes dão os detalhes. Se você quer pôr a mão na massa logo, comece por ele. Se prefere conhecer cada detalhe antes de avançar, pule para o **Capítulo 3**, que cobre o que Grizzly tem em comum com outras linguagens, e volte ao Capítulo 2 quando quiser aplicar o que aprendeu num projeto.

No **Capítulo 4** você aprende a regra do dono único, que é o centro da linguagem. O **Capítulo 5** trata de structs e métodos. O **Capítulo 6** cobre enums, o `switch` exaustivo e os tipos opcionais. Com structs e enums você cria os seus próprios tipos.

No **Capítulo 7** você conhece o sistema de módulos e as regras de visibilidade que organizam o código e a sua interface pública. O **Capítulo 8** apresenta as coleções mais usadas: listas, texto e tabelas de chave e valor. O **Capítulo 9** explora a filosofia e as técnicas de tratamento de erros.

O **Capítulo 10** entra em generics, interfaces e na origem das views, que permitem escrever código válido para vários tipos. O **Capítulo 11** é todo sobre testes, que continuam necessários mesmo com as garantias da linguagem, porque o compilador não sabe se a lógica do seu programa está certa. No **Capítulo 12** construímos uma versão reduzida da ferramenta de linha de comando `grep`, que procura texto em arquivos, usando muito do que foi visto nos capítulos anteriores.

O **Capítulo 13** explora closures e iteradores, recursos que vêm das linguagens funcionais. No **Capítulo 14** olhamos o comando `grizzly` mais de perto e falamos das boas práticas para compartilhar bibliotecas. O **Capítulo 15** trata de pools, handles e alocadores, que são a forma de Grizzly construir estruturas de dados ligadas sem contagem de referências.

No **Capítulo 16** percorremos os modelos de programação concorrente e vemos como Grizzly permite usar várias threads sem medo. O **Capítulo 17** continua o assunto com corrotinas e funções `async`, o modelo leve de concorrência que serve tanto a um servidor quanto a um microcontrolador.

O **Capítulo 18** compara o jeito de programar em Grizzly com os princípios da orientação a objetos. O **Capítulo 19** é uma referência sobre padrões, que aparecem em toda parte num programa Grizzly. O **Capítulo 20** reúne assuntos avançados: `unsafe`, acesso a hardware, `comptime` e mais sobre tipos, interfaces, funções e closures.

No **Capítulo 21** completamos um projeto que vai até o metal: o firmware de um console serial.

Por fim, os apêndices trazem informação em formato de referência. O **Apêndice A** lista as palavras-chave, o **Apêndice B** os operadores e símbolos, o **Apêndice C** compara Grizzly com C e com Rust, o **Apêndice D** apresenta ferramentas úteis de desenvolvimento, o **Apêndice E** explica como a linguagem e o compilador são verificados, o **Apêndice F** lista as traduções do livro e o **Apêndice G** conta como Grizzly é feito.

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
