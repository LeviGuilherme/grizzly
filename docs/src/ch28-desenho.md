# Desenhando um programa

> **Onde estamos** · [Parte IV: Concorrência](parte-4.md) · Capítulo 28 de 35 · conceito
>
> **Explica a prática.** No [Capítulo 27](ch27-counter-server.md) você escreveu o servidor de comandos e o condutor, e escolheu quem era o dono de cada dado.
>
> **Você precisa de:** os erros do [Capítulo 12](ch12-erros.md), os módulos do [Capítulo 14](ch14-modulos.md), os pools do [Capítulo 24](ch24-pools.md) e as tarefas do [Capítulo 26](ch26-concorrencia.md).
>
> **Neste capítulo.** Nenhum recurso novo da linguagem. As escolhas feitas até aqui viram orientações: quem é dono de cada dado, onde tratar cada erro e o que deixar público.
>
> **Depois.** O [Capítulo 29](ch29-uart-driver.md) leva o aparelho para a placa, com o primeiro `unsafe` do livro.
>
> **Termos.** O *aparelho* é o aparelho de medida que o livro constrói, o programa `probe`: ele recebe comandos de texto e responde. O *condutor* é o programa `ranger`, que manda comandos ao aparelho a pedido de um *modelo de linguagem*, um programa que lê um texto e escreve a continuação dele. A *placa* é a placa de desenvolvimento em que o aparelho vai rodar. Um *driver* é o código que controla um *periférico*, que é uma parte do chip com um trabalho próprio. Um *registrador* é um endereço fixo por onde o programa dá ordens ao chip. Os outros termos estão em [O projeto do livro](projeto.md) e na abertura da [Parte IV](parte-4.md).

O compilador de Grizzly recusa muita coisa, e nos capítulos anteriores você viu cada recusa de perto. Com o tempo aparece um padrão: um programa bem desenhado quase não esbarra nessas recusas, e um programa mal desenhado esbarra em todas. As regras da linguagem empurram para certos desenhos, e conhecê-los de antemão poupa a briga.

Este capítulo não traz recurso novo. Ele reúne as escolhas que você fez no `counter-server` e nos programas anteriores, e as transforma em orientações.

## Comece pelos dados

Antes de pensar em funções, liste os dados do programa e responda, para cada um: **quem é o dono?**

Um dado tem um dono só. Os outros o alcançam por empréstimo, por um tempo curto, ou recebem uma cópia. Num programa bem desenhado isso forma uma árvore: a `main` é dona das peças grandes, cada peça é dona das suas partes, e os empréstimos descem pela árvore junto com as chamadas de função.

```text
main
├── store      (os contadores)
├── commands   (o canal)
└── workers    (o grupo)
    └── reader (o buffer da linha, uma ponta de envio)
```

Esse é o desenho do Capítulo 27. Cada dado aparece uma vez. Nenhum precisa ser alcançado por dois caminhos ao mesmo tempo.

Quando um dado parece precisar de dois donos, quase sempre vale uma destas saídas:

| A situação | A saída |
| --- | --- |
| Duas partes leem, nenhuma altera | Empréstimos para leitura, quantos forem |
| Uma parte usa por pouco tempo | Um empréstimo por `ref`, que dura a chamada |
| O dado passa de uma parte a outra | Entrega: o dono muda |
| Valores que citam uns aos outros | Um `pool`, e handles no lugar das referências |
| Duas tarefas precisam do mesmo dado | Uma tarefa é a dona, e a outra pede por um canal |
| Um número lido e alterado por várias tarefas | `Atomic` |
| Nenhuma das anteriores serve | `Mutex` |

A tabela está em ordem de preferência. Quanto mais para baixo, mais o programa depende de conferências feitas ao rodar, e mais difícil fica entender quem altera o quê. Um programa com muitos `Mutex` costuma ser um programa em que ninguém decidiu quem é o dono.

## Faça o tipo dizer a verdade

O compilador confere tipos. Tudo o que você conseguir dizer com um tipo passa a ser conferido de graça, em todos os lugares, para sempre.

### Estados que não existem não devem caber no tipo

Uma porta que pode estar aberta, fechada ou trancada, escrita com dois campos:

```c,grizzly
struct Door {
    bool open;
    bool locked;
}
```

Dois `bool` dão quatro combinações, e a porta só tem três estados. A quarta, aberta e trancada, é um valor que o tipo aceita e o programa não sabe tratar. Cada função que recebe uma `Door` precisa decidir o que fazer com ela, e alguma vai esquecer.

```c,grizzly
enum Door {
    Open,
    Closed,
    Locked,
}
```

Com o enum, o estado impossível não pode ser escrito, e o `switch` exige os três casos.

### Unidades e papéis são tipos

Dois números com significados diferentes podem ser trocados por engano, e o compilador não vê diferença entre um `u32` e outro. Uma struct de um campo resolve:

**Não compila**

```c,grizzly
void main() {
    Seconds pause = { .value = 2 };
    wait(pause);
}

struct Seconds {
    u32 value;
}

void wait(Millis time) {
}

struct Millis {
    u32 value;
}
```

```console
error[E0205]: `wait` expects a `Millis`, and this is a `Seconds`
 --> exemplo.grz:3:10
  |
3 |     wait(pause);
  |          ^^^^^ a `Seconds`
```

`Millis` e `Seconds` custam o mesmo que um `u32` no programa pronto, e uma espera mil vezes mais curta que a pretendida deixou de ser possível. O handle de um pool é o mesmo princípio aplicado pela linguagem: um `Tasks.Id` não é um número qualquer.

### Confira na entrada, e guarde a prova no tipo

No `counter-server`, o nome de um contador é conferido uma vez, em `to_name`, e dali em diante é um `Text<16>`. Nenhuma outra função pergunta se o nome é curto o bastante, porque o tipo já responde.

Compare com conferir e seguir adiante com o `str` original. A conferência valeria naquele ponto, e todo código posterior teria que confiar que alguém a fez. O desenho robusto transforma o dado bruto num tipo mais restrito logo na entrada do programa, e trabalha só com o tipo restrito.

| Dado bruto | Depois de conferido |
| --- | --- |
| `str` digitado | `Command` |
| `str` de qualquer tamanho | `Text<16>` |
| `u32` lido de um arquivo | `Baud`, um enum com as velocidades aceitas |
| Uma posição `usize` | Um handle |

## Fronteiras pequenas

Um módulo é uma promessa: o que é `pub` não muda sem aviso, e o resto pode mudar à vontade. Quanto menos é público, mais liberdade sobra para consertar e melhorar.

- **Comece com tudo privado.** Torne público o que outro módulo de fato usa, quando ele usar.
- **Campos privados, métodos públicos.** Um campo público é uma promessa sobre como o tipo é feito por dentro. Um método é uma promessa sobre o que ele faz. A `Store` pôde trocar o `Map` por qualquer outra coleção sem que a `main` soubesse.
- **Declare `Zero` só quando o valor zerado é válido.** Se o tipo precisa de algo para funcionar, ofereça uma função que o entrega pronto, e o compilador impede que alguém o crie pela metade.
- **Os imports contam uma história.** Um módulo que importa todos os outros é um sinal de que faz coisas demais. Um módulo que é importado por todos deve ser pequeno e estável.

## Onde tratar cada erro

O Capítulo 12 separou três tipos de falha. A escolha entre eles é uma decisão de desenho:

| A falha | A ferramenta |
| --- | --- |
| A ausência é normal: procurar e não achar | Opcional |
| Algo de fora deu errado: arquivo, rede, entrada digitada | Erro |
| O programa está errado: uma conta que nunca deveria estourar | Trap |

Sobre essa base, quatro orientações:

**Quem detecta raramente é quem decide.** `to_number` sabe que o texto não é um número, e não sabe o que fazer a respeito. Quem sabe é o leitor, que conhece o usuário. A função de baixo devolve o erro com `try`, e a decisão acontece num lugar só, perto de quem pode agir.

**Nenhuma entrada de fora gera trap.** Um trap significa defeito no programa. Um texto digitado, um arquivo corrompido ou um pacote de rede malformado não são defeitos do programa, e precisam virar erros. Na prática: contas com dados de fora passam por `checked`, e posições vindas de fora são conferidas antes de usadas.

**Traduza os erros na fronteira do módulo.** Quem usa o seu módulo não deveria ver `map.Error` se nem sabe que há um `Map` lá dentro. A `Store` traduziu o mapa cheio em `Reply.Full`, e continua livre para trocar a coleção.

**Um erro ignorado precisa aparecer no código.** O compilador exige que todo erro seja tratado. Quando a decisão for ignorar, o `_ =` deixa isso escrito, e quem ler depois sabe que foi uma escolha.

## Separe a decisão do efeito

`Store.apply` decide o que acontece com um comando e devolve uma `Reply`. Quem escreve na tela é `show`, na `main`. Essa separação aparece em todo programa fácil de testar:

| Parte | Faz | Testa-se |
| --- | --- | --- |
| Decisão | Recebe valores, devolve valores | Com `assert`, sem preparar nada |
| Efeito | Lê, escreve, espera, envia | Com poucos testes do programa inteiro |

Empurre o máximo de código para a primeira linha. O que sobra na segunda fica fino: ler uma linha, chamar a decisão, escrever a resposta.

O mesmo vale para o tempo e para a memória. Uma função que recebe o instante atual como argumento é testável com qualquer instante. Uma que recebe o alocador pode ser testada com um alocador que falha, como no Capítulo 20.

## A memória como parte do desenho

Em Grizzly a memória de um programa pode ser lida nas declarações, e vale a pena mantê-la assim.

| A necessidade | A escolha |
| --- | --- |
| Há um limite razoável e conhecido | Capacidade no tipo: `List<T, N>`, `Text<N>`, `Map<K, V, N>` |
| Muitos valores usados juntos e descartados juntos | Uma arena, esvaziada a cada volta do trabalho |
| Valores que entram e saem enquanto outros os citam | Um `pool` |
| Dados entre tarefas | Um canal com capacidade |

Todo limite precisa de uma resposta para o dia em que for atingido. A lista cheia devolve um erro, o canal cheio faz o produtor esperar, o pool cheio recusa. Decida o que o programa faz em cada caso enquanto desenha, e não quando acontecer.

## Uma forma para cada necessidade

Algumas necessidades têm mais de uma forma em Grizzly, e cada forma existe por um motivo. Estas tabelas reúnem as escolhas num lugar só. Na dúvida, fique com a primeira linha que serve.

**Entregar um comportamento**

| A necessidade | A forma | Capítulo |
| --- | --- | --- |
| Chamar algo que já tem nome | A própria função | 4 |
| Entregar um trecho a uma função que o usa e retorna | Uma closure, `x => x + 1` | 22 |
| Guardar um trecho para chamar mais tarde | Uma closure com colchetes, num `Closure<F, N>` | 22 |
| Um comportamento com dados e mais de uma operação | Uma struct com métodos | 8 |
| O mesmo código para vários tipos, sem custo ao rodar | Um molde com interface, `<S: Sensor>` | 18 |
| Valores de tipos diferentes na mesma coleção | `ref dyn Sensor` | 18 |

**Dizer que algo não deu certo**

| A necessidade | A forma | Capítulo |
| --- | --- | --- |
| Pode não haver valor, e não há o que explicar | `T?` | 10 |
| Uma falha esperada, com motivo | `T!E` | 12 |
| Uma exigência sobre quem chama | Um contrato, com `where` | 12 |
| Um valor que só existe dentro de limites | Um tipo com faixa | 12 |
| Uma situação que nunca deveria acontecer | `assert` ou `panic` | 12 |

**Guardar valores que se citam uns aos outros**

| A necessidade | A forma | Capítulo |
| --- | --- | --- |
| Um conjunto só no programa, com limite conhecido | Um pool de módulo, `pool Tasks : Task[16];` | 24 |
| Um conjunto só, sem limite razoável | Um pool que cresce, `pool Nodes : Node[] in mem.heap;` | 24 |
| Um conjunto por documento, por conexão ou por tarefa | Um pool dentro de uma struct | 24 |

**Dividir dados entre tarefas**

| A necessidade | A forma | Capítulo |
| --- | --- | --- |
| Várias tarefas leem, e nenhuma altera | Emprestar, com `spawn` | 26 |
| O dado passa de uma tarefa para outra | Entregar, com `start` ou por um canal | 26 |
| Um número que várias tarefas alteram | `Atomic<T>` | 26 |
| Um dado maior que várias tarefas alteram | `Mutex<T>` | 26 |

## Sinais de que o desenho vai dar trabalho

| O sinal | O que costuma significar |
| --- | --- |
| O mesmo erro `E0501` aparece em toda parte | Um dado tem dois donos. Volte à primeira seção |
| Um `ref` atravessa cinco funções sem ser usado | O dado mora longe demais de quem o usa |
| Uma função recebe três `bool` | Faltam enums, e as chamadas ficaram ilegíveis |
| Posições `usize` guardadas para apontar para outra lista | Deveria ser um pool com handles |
| Vários `Mutex` pegos em sequência | Falta uma tarefa dona dos dados |
| Uma struct com campos que só valem em certos estados | Deveria ser um enum com dados em cada variante |
| Um teste precisa de dez linhas de preparação | A decisão e o efeito estão misturados |
| `try ... else panic` em dados de fora | Um erro está sendo tratado como defeito |

Nenhum desses sinais é proibido pela linguagem. Todos compilam. Eles custam depois, quando o programa cresce.

## Um roteiro

Para um programa novo, esta ordem costuma funcionar:

1. Escreva os tipos dos dados, com enums para os estados e structs para as unidades.
2. Desenhe a árvore de donos. Se houver tarefas, decida qual é dona de quê.
3. Defina as entradas, e o tipo em que cada uma se transforma depois de conferida.
4. Escreva as decisões como funções que recebem e devolvem valores, com os testes ao lado.
5. Escreva os efeitos por último, em volta das decisões.
6. Para cada limite, decida o que acontece quando ele é atingido.

## Resumo

- Todo dado tem um dono, e os donos formam uma árvore. Dois donos para o mesmo dado são a origem da maior parte das dificuldades.
- Prefira, nesta ordem: empréstimo, entrega, pool, tarefa dona com canal, `Atomic`, `Mutex`.
- Um estado impossível não deve caber no tipo. Unidades e papéis diferentes são tipos diferentes.
- Confira os dados na entrada e transforme-os num tipo mais restrito.
- Comece com tudo privado. Campos privados, métodos públicos.
- Nenhuma entrada de fora gera trap. Erros são decididos perto de quem pode agir, e traduzidos na fronteira do módulo.
- Separe a decisão do efeito, e teste a decisão.
- Todo limite de memória tem uma resposta escrita no programa.

Até aqui, tudo o que você escreveu foi conferido pelo compilador. O Capítulo 29 desce ao hardware: você vai escrever um driver para um periférico, com registradores em endereços fixos, e encontrar o primeiro `unsafe` do livro.
